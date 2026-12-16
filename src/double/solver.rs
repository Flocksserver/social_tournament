//! Local search solver for the social golfer like problem of a double tournament.
//!
//! Every round the players are split into groups of four. A group is either a full double
//! match, or a special group that contains dummy players (ids >= `number_of_players`) when the
//! number of players is not divisible by 4. The solver uses simulated annealing on the whole
//! schedule: one move swaps two players of the same round. The cost function counts every
//! repeated encounter (partner or opponent) and penalizes an unfair distribution of byes,
//! single matches and solo roles. If encounters still repeat, a large neighborhood search
//! rebuilds three rounds at a time with an exact backtracking search, which removes the last
//! repetitions the annealing gets stuck with. Afterwards the partners inside each full group
//! are chosen so that partners repeat as rarely as possible.
//!
//! Before the local search, the rotational construction (see `rotational`) tries to build the
//! schedule from one base round. A provably optimal construction is taken directly, otherwise
//! the better of both schedules wins.
//!
//! The solver is deterministic (fixed seed) and does not depend on a clock, so it runs on
//! `wasm32-unknown-unknown` as well.

use crate::double::{insert, known, rotational, solved};
use crate::double::DrawOption;
use crate::Match::DoubleMatch;
use crate::{Match, Round};

const SEED: u64 = 0x9E37_79B9_7F4A_7C15;
const MAX_ITERATIONS: usize = 3_000_000;
const START_TEMPERATURE: f64 = 0.5;
const END_TEMPERATURE: f64 = 0.02;
/// Attempts to find a player that is part of a repeated encounter before a random one is taken.
const FOCUS_ATTEMPTS: usize = 8;
/// Total number of search steps of the large neighborhood search (no clock in wasm).
const LNS_NODE_BUDGET: usize = 2_000_000;
const LNS_NODES_PER_ATTEMPT: usize = 150_000;
/// Number of rounds that are rebuilt together.
const LNS_ROUNDS: usize = 3;
/// Weight of the fairness penalty for special roles (bye, single match, solo in a double).
const ROLE_WEIGHT: i64 = 2;
/// Weight of a repeated partnership compared to a repeated opponent.
const PARTNER_WEIGHT: i64 = 3;
/// Iterations of the balancing after the search, see `balance`.
const BALANCE_ITERATIONS: usize = 1_000_000;
/// Weight of the cost against the fairness penalty while balancing.
const BALANCE_WEIGHT: i64 = 8;

/// How the four slots of a group are used.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum GroupKind {
    /// Four real players, two doubles.
    Full,
    /// Three real players in slots 0..3, dummy in slot 3.
    /// Slots 0 and 1 are partners, slot 2 plays alone against them.
    ThreeDouble,
    /// Two real players in slots 0 and 1 play a single match, dummies in slots 2 and 3.
    Single,
    /// The real players in this group have a bye. The group is not part of the result.
    Bye { real_players: usize },
}

impl GroupKind {
    pub(super) fn real_slots(self) -> usize {
        match self {
            GroupKind::Full => 4,
            GroupKind::ThreeDouble => 3,
            GroupKind::Single => 2,
            GroupKind::Bye { real_players } => real_players,
        }
    }

    fn counts_encounters(self) -> bool {
        !matches!(self, GroupKind::Bye { .. })
    }

    /// Special role a real player gets in the given slot.
    pub(super) fn role(self, slot: usize) -> Option<Role> {
        match self {
            GroupKind::Full => None,
            GroupKind::ThreeDouble => if slot == 2 { Some(Role::Solo) } else { None },
            GroupKind::Single => Some(Role::Single),
            GroupKind::Bye { .. } => Some(Role::Bye),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Role {
    Bye = 0,
    Single = 1,
    Solo = 2,
}

const ROLES: usize = 3;

/// Layout of the groups of one round. The full groups come first.
pub(super) fn group_layout(number_of_players: usize, option: &Option<DrawOption>) -> Vec<GroupKind> {
    let number_of_groups = number_of_players.div_ceil(4);
    let dummies = number_of_groups * 4 - number_of_players;
    let special: Vec<GroupKind> = match (dummies, option.clone().unwrap_or(DrawOption::AllInAction)) {
        (0, _) => vec![],
        (1, DrawOption::AllInAction) => vec![GroupKind::ThreeDouble],
        (2, DrawOption::AllInAction) | (2, DrawOption::ValidCompositionsOnly) => vec![GroupKind::Single],
        (3, DrawOption::AllInAction) if number_of_groups >= 2 => vec![GroupKind::Single, GroupKind::ThreeDouble],
        (d, _) => vec![GroupKind::Bye { real_players: 4 - d }],
    };
    let mut layout = vec![GroupKind::Full; number_of_groups - special.len()];
    layout.extend(special);
    layout
}

#[cfg(test)]
pub(super) fn group_layout_for_tests(number_of_players: usize) -> Vec<GroupKind> {
    group_layout(number_of_players, &Some(DrawOption::AllInAction))
}

/// Small xorshift generator, good enough for a local search and free of dependencies.
pub(super) struct Rng(pub(super) u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    pub(super) fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Symmetric matrix that counts how often two real players met.
struct PairCounter {
    size: usize,
    counts: Vec<i64>,
}

impl PairCounter {
    fn new(size: usize) -> Self {
        PairCounter { size, counts: vec![0; size * size] }
    }

    fn get(&self, a: usize, b: usize) -> i64 {
        self.counts[a * self.size + b]
    }

    fn add(&mut self, a: usize, b: usize, value: i64) {
        self.counts[a * self.size + b] += value;
        self.counts[b * self.size + a] += value;
    }

    /// Sum over all pairs of `count * (count - 1) / 2`, the number of repeated encounters.
    fn repetitions(&self) -> i64 {
        let mut sum = 0;
        for a in 0..self.size {
            for b in (a + 1)..self.size {
                let c = self.get(a, b);
                sum += c * (c - 1) / 2;
            }
        }
        sum
    }
}

fn movable_slots(layout: &[GroupKind]) -> Vec<usize> {
    let mut movable = Vec::new();
    for (g, kind) in layout.iter().enumerate() {
        for p in 0..kind.real_slots() {
            movable.push(g * 4 + p);
        }
    }
    movable
}

struct Schedule {
    number_of_players: usize,
    layout: Vec<GroupKind>,
    /// `slots[round][group * 4 + position]` contains a player id.
    slots: Vec<Vec<usize>>,
    /// Slot indices that hold real players. Dummies never move.
    movable: Vec<usize>,
    encounters: PairCounter,
    /// `repeats[player]`: sum over the other players of `meetings - 1`, kept up to date by
    /// the annealing (see `recompute_repeats`).
    repeats: Vec<i64>,
    /// Repeated encounters every player needs on average, not penalized
    fair_repeats: i64,
    /// `roles[player * ROLES + role]` counts how often a player had a special role.
    roles: Vec<i64>,
}

impl Schedule {
    fn random(number_of_players: usize, number_of_rounds: usize, layout: Vec<GroupKind>, rng: &mut Rng) -> Self {
        let movable = movable_slots(&layout);
        let slot_count = layout.len() * 4;
        let mut is_movable = vec![false; slot_count];
        movable.iter().for_each(|&s| is_movable[s] = true);
        let mut slots = Vec::with_capacity(number_of_rounds);
        for _ in 0..number_of_rounds {
            let mut players: Vec<usize> = (0..number_of_players).collect();
            for i in (1..players.len()).rev() {
                players.swap(i, rng.below(i + 1));
            }
            let mut real = players.into_iter();
            let mut dummy = number_of_players;
            let round = (0..slot_count).map(|s| {
                if is_movable[s] {
                    real.next().expect("layout matches the number of players")
                } else {
                    dummy += 1;
                    dummy - 1
                }
            }).collect();
            slots.push(round);
        }
        Schedule::from_slots(number_of_players, layout, slots)
    }

    fn from_slots(number_of_players: usize, layout: Vec<GroupKind>, slots: Vec<Vec<usize>>) -> Self {
        let mut schedule = Schedule {
            number_of_players,
            movable: movable_slots(&layout),
            layout,
            slots,
            encounters: PairCounter::new(number_of_players),
            repeats: vec![0; number_of_players],
            fair_repeats: 0,
            roles: vec![0; number_of_players * ROLES],
        };
        for r in 0..schedule.slots.len() {
            for g in 0..schedule.layout.len() {
                let kind = schedule.layout[g];
                for i in 0..kind.real_slots() {
                    let a = schedule.slots[r][g * 4 + i];
                    if let Some(role) = kind.role(i) {
                        schedule.roles[a * ROLES + role as usize] += 1;
                    }
                    if kind.counts_encounters() {
                        for j in (i + 1)..kind.real_slots() {
                            schedule.encounters.add(a, schedule.slots[r][g * 4 + j], 1);
                        }
                    }
                }
            }
        }
        schedule.recompute_repeats();
        schedule
    }

    fn cost(&self) -> i64 {
        self.encounters.repetitions() + self.role_penalty()
    }

    /// Repeated encounters per player, computed from the encounters.
    fn player_repeats(&self) -> Vec<i64> {
        (0..self.number_of_players)
            .map(|a| (0..self.number_of_players).filter(|&b| b != a).map(|b| (self.encounters.get(a, b) - 1).max(0)).sum())
            .collect()
    }

    fn excess(&self, repeats: i64) -> i64 {
        let e = (repeats - self.fair_repeats).max(0);
        e * e
    }

    /// Sum over all players of the square of their repeated encounters beyond the unavoidable
    /// average: 0 if the repetitions are spread as evenly as possible.
    fn fairness_penalty(&self) -> i64 {
        self.player_repeats().iter().map(|&r| self.excess(r)).sum::<i64>()
    }

    fn recompute_repeats(&mut self) {
        let meetings: usize = self.layout.iter().filter(|k| k.counts_encounters()).map(|k| k.real_slots() * (k.real_slots() - 1)).sum::<usize>() * self.slots.len();
        let n = self.number_of_players.max(1);
        self.fair_repeats = (meetings.div_ceil(n) as i64 - (n as i64 - 1)).max(0);
        self.repeats = self.player_repeats();
    }

    fn role_penalty(&self) -> i64 {
        self.roles.iter().map(|c| c * c).sum::<i64>() * ROLE_WEIGHT
    }

    /// How often each special role is assigned over the whole tournament.
    fn role_totals(&self) -> [i64; ROLES] {
        let mut totals = [0i64; ROLES];
        for kind in &self.layout {
            for slot in 0..kind.real_slots() {
                if let Some(role) = kind.role(slot) {
                    totals[role as usize] += self.slots.len() as i64;
                }
            }
        }
        totals
    }

    /// Smallest possible role penalty: every role is spread as evenly as possible.
    fn minimal_role_penalty(&self) -> i64 {
        let n = self.number_of_players as i64;
        if n == 0 {
            return 0;
        }
        self.role_totals().iter().map(|&t| {
            let (q, rem) = (t / n, t % n);
            rem * (q + 1) * (q + 1) + (n - rem) * q * q
        }).sum::<i64>() * ROLE_WEIGHT
    }

    fn has_repeated_encounter(&self, round: usize, slot: usize) -> bool {
        let g = slot / 4;
        let kind = self.layout[g];
        if !kind.counts_encounters() {
            return false;
        }
        let a = self.slots[round][slot];
        (0..kind.real_slots()).any(|i| {
            let x = self.slots[round][g * 4 + i];
            x != a && self.encounters.get(a, x) > 1
        })
    }

    /// Cost change of moving player `from` out of `slot` and player `to` into it. The changes
    /// of the players' repeated encounters are added to `changes`.
    fn replace_delta(&self, round: usize, slot: usize, from: usize, to: usize, mut changes: Option<&mut Vec<(usize, i64)>>) -> i64 {
        let g = slot / 4;
        let kind = self.layout[g];
        if !kind.counts_encounters() {
            return 0;
        }
        let mut delta = 0;
        for i in 0..kind.real_slots() {
            let x = self.slots[round][g * 4 + i];
            if x == from || x == to {
                continue;
            }
            let (leaving, entering) = (self.encounters.get(from, x), self.encounters.get(to, x));
            delta -= leaving - 1;
            delta += entering;
            if let Some(changes) = changes.as_deref_mut() {
                if leaving >= 2 {
                    changes.extend([(from, -1), (x, -1)]);
                }
                if entering >= 1 {
                    changes.extend([(to, 1), (x, 1)]);
                }
            }
        }
        delta
    }

    /// Change of the fairness penalty for the given changes of repeated encounters.
    fn fairness_delta(&self, changes: &mut [(usize, i64)]) -> i64 {
        changes.sort_unstable();
        let mut delta = 0;
        let mut i = 0;
        while i < changes.len() {
            let player = changes[i].0;
            let mut d = 0;
            while i < changes.len() && changes[i].0 == player {
                d += changes[i].1;
                i += 1;
            }
            let r = self.repeats[player];
            delta += self.excess(r + d) - self.excess(r);
        }
        delta
    }

    fn apply_replace(&mut self, round: usize, slot: usize, from: usize, to: usize) {
        let g = slot / 4;
        let kind = self.layout[g];
        if !kind.counts_encounters() {
            return;
        }
        for i in 0..kind.real_slots() {
            let x = self.slots[round][g * 4 + i];
            if x == from || x == to {
                continue;
            }
            if self.encounters.get(from, x) >= 2 {
                self.repeats[from] -= 1;
                self.repeats[x] -= 1;
            }
            if self.encounters.get(to, x) >= 1 {
                self.repeats[to] += 1;
                self.repeats[x] += 1;
            }
            self.encounters.add(from, x, -1);
            self.encounters.add(to, x, 1);
        }
    }

    fn role_delta(&self, player: usize, leaving: Option<Role>, entering: Option<Role>) -> i64 {
        let mut delta = 0;
        if leaving == entering {
            return 0;
        }
        if let Some(role) = leaving {
            delta -= 2 * self.roles[player * ROLES + role as usize] - 1;
        }
        if let Some(role) = entering {
            delta += 2 * self.roles[player * ROLES + role as usize] + 1;
        }
        delta * ROLE_WEIGHT
    }

    fn swap_delta(&self, round: usize, s1: usize, s2: usize) -> i64 {
        let a = self.slots[round][s1];
        let b = self.slots[round][s2];
        let (k1, k2) = (self.layout[s1 / 4], self.layout[s2 / 4]);
        let (r1, r2) = (k1.role(s1 % 4), k2.role(s2 % 4));
        let mut delta = self.role_delta(a, r1, r2) + self.role_delta(b, r2, r1);
        if s1 / 4 != s2 / 4 {
            delta += self.replace_delta(round, s1, a, b, None) + self.replace_delta(round, s2, b, a, None);
        }
        delta
    }

    /// Changes of the cost and of the fairness penalty if two slots of a round swap players.
    fn swap_deltas(&self, round: usize, s1: usize, s2: usize, changes: &mut Vec<(usize, i64)>) -> (i64, i64) {
        let (a, b) = (self.slots[round][s1], self.slots[round][s2]);
        let (k1, k2) = (self.layout[s1 / 4], self.layout[s2 / 4]);
        let (r1, r2) = (k1.role(s1 % 4), k2.role(s2 % 4));
        let mut delta = self.role_delta(a, r1, r2) + self.role_delta(b, r2, r1);
        changes.clear();
        if s1 / 4 != s2 / 4 {
            delta += self.replace_delta(round, s1, a, b, Some(changes)) + self.replace_delta(round, s2, b, a, Some(changes));
        }
        (delta, self.fairness_delta(changes))
    }

    fn apply_swap(&mut self, round: usize, s1: usize, s2: usize) {
        let a = self.slots[round][s1];
        let b = self.slots[round][s2];
        let (r1, r2) = (self.layout[s1 / 4].role(s1 % 4), self.layout[s2 / 4].role(s2 % 4));
        if r1 != r2 {
            for (player, leaving, entering) in [(a, r1, r2), (b, r2, r1)] {
                if let Some(role) = leaving {
                    self.roles[player * ROLES + role as usize] -= 1;
                }
                if let Some(role) = entering {
                    self.roles[player * ROLES + role as usize] += 1;
                }
            }
        }
        if s1 / 4 != s2 / 4 {
            self.apply_replace(round, s1, a, b);
            self.apply_replace(round, s2, b, a);
        }
        self.slots[round].swap(s1, s2);
    }
}

/// Simulated annealing over the whole schedule. Returns the best schedule found.
fn anneal(schedule: &mut Schedule, target: i64, rng: &mut Rng) -> (Vec<Vec<usize>>, i64) {
    schedule.recompute_repeats();
    let number_of_rounds = schedule.slots.len();
    let mut cost = schedule.cost();
    let mut best_cost = cost;
    let mut best = schedule.slots.clone();
    if schedule.movable.len() < 2 || number_of_rounds == 0 {
        return (best, best_cost);
    }

    for iteration in 0..MAX_ITERATIONS {
        if best_cost <= target {
            break;
        }
        let progress = iteration as f64 / MAX_ITERATIONS as f64;
        let temperature = START_TEMPERATURE * (END_TEMPERATURE / START_TEMPERATURE).powf(progress);

        let mut round = rng.below(number_of_rounds);
        let mut s1 = schedule.movable[rng.below(schedule.movable.len())];
        for _ in 0..FOCUS_ATTEMPTS {
            if schedule.has_repeated_encounter(round, s1) {
                break;
            }
            round = rng.below(number_of_rounds);
            s1 = schedule.movable[rng.below(schedule.movable.len())];
        }
        let s2 = schedule.movable[rng.below(schedule.movable.len())];
        if s1 == s2 {
            continue;
        }

        let delta = schedule.swap_delta(round, s1, s2);
        if delta <= 0 || rng.unit() < (-(delta as f64) / temperature).exp() {
            schedule.apply_swap(round, s1, s2);
            cost += delta;
            if cost < best_cost {
                best_cost = cost;
                best = schedule.slots.clone();
            }
        }
    }
    (best, best_cost)
}

/// Spreads unavoidable repeated encounters evenly over the players: annealing of the cost
/// (weighted `BALANCE_WEIGHT` times) plus the fairness penalty, starting from the finished
/// schedule; the players with more repeated encounters than the average are moved first, to a
/// slot with the same role. Returns the best schedule by (cost, fairness penalty), never one
/// with a higher cost than the start.
fn balance(schedule: &mut Schedule, rng: &mut Rng) -> Vec<Vec<usize>> {
    schedule.recompute_repeats();
    let number_of_rounds = schedule.slots.len();
    let mut best = schedule.slots.clone();
    let (mut cost, mut fairness) = (schedule.cost(), schedule.fairness_penalty());
    let mut best_score = (cost, fairness);
    if schedule.movable.len() < 2 || number_of_rounds == 0 || fairness == 0 {
        return best;
    }
    let mut position = vec![vec![0; schedule.number_of_players]; number_of_rounds];
    for (r, round) in schedule.slots.iter().enumerate() {
        for &s in &schedule.movable {
            position[r][round[s]] = s;
        }
    }
    let role_of = |schedule: &Schedule, s: usize| schedule.layout[s / 4].role(s % 4);
    let mut changes = Vec::new();
    for iteration in 0..BALANCE_ITERATIONS {
        let progress = iteration as f64 / BALANCE_ITERATIONS as f64;
        let temperature = 2.0 * (0.05f64 / 2.0).powf(progress);
        let mut player = rng.below(schedule.number_of_players);
        for _ in 0..FOCUS_ATTEMPTS {
            if schedule.repeats[player] > schedule.fair_repeats {
                break;
            }
            player = rng.below(schedule.number_of_players);
        }
        let round = rng.below(number_of_rounds);
        let s1 = position[round][player];
        let mut s2 = schedule.movable[rng.below(schedule.movable.len())];
        for _ in 0..FOCUS_ATTEMPTS {
            if role_of(schedule, s2) == role_of(schedule, s1) {
                break;
            }
            s2 = schedule.movable[rng.below(schedule.movable.len())];
        }
        if s1 / 4 == s2 / 4 {
            continue;
        }
        let (delta, fairness_delta) = schedule.swap_deltas(round, s1, s2, &mut changes);
        let combined = BALANCE_WEIGHT * delta + fairness_delta;
        if combined <= 0 || rng.unit() < (-(combined as f64) / temperature).exp() {
            let other = schedule.slots[round][s2];
            schedule.apply_swap(round, s1, s2);
            position[round][player] = s2;
            position[round][other] = s1;
            cost += delta;
            fairness += fairness_delta;
            if (cost, fairness) < best_score {
                best_score = (cost, fairness);
                best = schedule.slots.clone();
                if fairness == 0 {
                    break;
                }
            }
        }
    }
    best
}

/// Adds (`value = 1`) or removes (`value = -1`) the encounters of the full groups of a round.
fn count_full_groups(schedule: &mut Schedule, round: usize, value: i64) {
    for g in 0..schedule.layout.len() {
        if schedule.layout[g] != GroupKind::Full {
            continue;
        }
        for i in 0..4 {
            for j in (i + 1)..4 {
                let (a, b) = (schedule.slots[round][g * 4 + i], schedule.slots[round][g * 4 + j]);
                schedule.encounters.add(a, b, value);
            }
        }
    }
}

/// Bit set of players, used by the exact search.
type Bits = Vec<u64>;

fn has_bit(bits: &[u64], i: usize) -> bool {
    bits[i / 64] & (1 << (i % 64)) != 0
}

fn ones(bits: &[u64]) -> impl Iterator<Item = usize> + '_ {
    bits.iter().enumerate().flat_map(|(w, &word)| {
        (0..64).filter(move |b| word & (1 << b) != 0).map(move |b| w * 64 + b)
    })
}

/// Searches partitions of the `free` players into groups of four players that are pairwise
/// `compatible`. Calls `found` for every partition until it returns true. Gives up after
/// `limit` steps. Returns true if `found` accepted a partition.
fn search_groups(compatible: &[Bits], free: &mut Bits, groups: &mut Vec<[usize; 4]>, nodes: &mut usize, limit: usize, found: &mut dyn FnMut(&[[usize; 4]], &mut usize) -> bool) -> bool {
    // most constrained player first
    let degree = |p: usize, free: &Bits| -> u32 { compatible[p].iter().zip(free).map(|(c, f)| (c & f).count_ones()).sum() };
    let p = match ones(free).min_by_key(|&p| degree(p, free)) {
        None => return found(groups, nodes),
        Some(p) => p,
    };
    free[p / 64] &= !(1 << (p % 64));
    let candidates: Vec<usize> = ones(free).filter(|&q| has_bit(&compatible[p], q)).collect();
    if candidates.len() >= 3 {
        for (i, &a) in candidates.iter().enumerate() {
            for (j, &b) in candidates.iter().enumerate().skip(i + 1) {
                if !has_bit(&compatible[a], b) {
                    continue;
                }
                for &c in candidates.iter().skip(j + 1) {
                    if !has_bit(&compatible[a], c) || !has_bit(&compatible[b], c) {
                        continue;
                    }
                    *nodes += 1;
                    if *nodes > limit {
                        free[p / 64] |= 1 << (p % 64);
                        return false;
                    }
                    for q in [a, b, c] {
                        free[q / 64] &= !(1 << (q % 64));
                    }
                    groups.push([p, a, b, c]);
                    if search_groups(compatible, free, groups, nodes, limit, found) {
                        return true;
                    }
                    groups.pop();
                    for q in [a, b, c] {
                        free[q / 64] |= 1 << (q % 64);
                    }
                }
            }
        }
    }
    free[p / 64] |= 1 << (p % 64);
    false
}

/// Finds `count` partitions into groups that share no pair with each other.
fn search_rounds(compatible: &[Bits], count: usize, nodes: &mut usize, limit: usize, result: &mut Vec<Vec<[usize; 4]>>) -> bool {
    if count == 0 {
        return true;
    }
    let m = compatible.len();
    let mut free = vec![0u64; m.div_ceil(64)];
    (0..m).for_each(|i| free[i / 64] |= 1 << (i % 64));
    let mut groups = Vec::with_capacity(m / 4);
    search_groups(compatible, &mut free, &mut groups, nodes, limit, &mut |found, nodes| {
        let mut rest = compatible.to_vec();
        for g in found {
            for &a in g {
                for &b in g {
                    rest[a][b / 64] &= !(1 << (b % 64));
                }
            }
        }
        result.push(found.to_vec());
        if search_rounds(&rest, count - 1, nodes, limit, result) {
            return true;
        }
        result.pop();
        false
    })
}

/// Tries to rebuild the full groups of the given rounds (one or two) so that nobody in them
/// meets someone again, given all other rounds. This is an exact backtracking search limited
/// to `node_limit` steps. On success the rounds are replaced, otherwise they stay as they were.
fn rebuild(schedule: &mut Schedule, rounds: &[usize], rng: &mut Rng, node_limit: usize) -> (bool, usize) {
    let full_groups: Vec<usize> = (0..schedule.layout.len()).filter(|&g| schedule.layout[g] == GroupKind::Full).collect();
    if full_groups.is_empty() {
        return (false, 0);
    }
    let players_of = |schedule: &Schedule, r: usize| -> Vec<usize> {
        let mut p: Vec<usize> = full_groups.iter().flat_map(|g| schedule.slots[r][g * 4..g * 4 + 4].to_vec()).collect();
        p.sort_unstable();
        p
    };
    let mut players = players_of(schedule, rounds[0]);
    // with byes or single matches the rounds may contain different players
    if rounds.iter().any(|&r| players_of(schedule, r) != players) {
        return (false, 0);
    }
    for i in (1..players.len()).rev() {
        players.swap(i, rng.below(i + 1));
    }
    rounds.iter().for_each(|&r| count_full_groups(schedule, r, -1));
    let words = players.len().div_ceil(64);
    let compatible: Vec<Bits> = players.iter().map(|&a| {
        let mut bits = vec![0u64; words];
        for (j, &b) in players.iter().enumerate() {
            if a != b && schedule.encounters.get(a, b) == 0 {
                bits[j / 64] |= 1 << (j % 64);
            }
        }
        bits
    }).collect();

    let mut result: Vec<Vec<[usize; 4]>> = Vec::new();
    let mut nodes = 0;
    let success = search_rounds(&compatible, rounds.len(), &mut nodes, node_limit, &mut result);
    if success {
        for (&r, groups) in rounds.iter().zip(&result) {
            for (g, group) in full_groups.iter().zip(groups) {
                for (k, &idx) in group.iter().enumerate() {
                    schedule.slots[r][g * 4 + k] = players[idx];
                }
            }
        }
    }
    rounds.iter().for_each(|&r| count_full_groups(schedule, r, 1));
    (success, nodes)
}

/// Large neighborhood search after the annealing: some rounds that contain repeated
/// encounters are rebuilt together with random other rounds by an exact search. Rebuilding a
/// single round is not enough in hard cases, the other rounds lock its structure.
fn rebuild_rounds(schedule: &mut Schedule, target: i64, rng: &mut Rng) -> (Vec<Vec<usize>>, i64) {
    let rounds = schedule.slots.len();
    let mut best_cost = schedule.cost();
    let mut best = schedule.slots.clone();
    let mut spent = 0;
    while spent < LNS_NODE_BUDGET && best_cost > target && rounds > 0 {
        let mut chosen: Vec<usize> = (0..rounds)
            .filter(|&r| schedule.movable.iter().any(|&s| schedule.has_repeated_encounter(r, s)))
            .collect();
        for i in (1..chosen.len()).rev() {
            chosen.swap(i, rng.below(i + 1));
        }
        chosen.truncate(LNS_ROUNDS);
        while chosen.len() < LNS_ROUNDS.min(rounds) {
            let r = rng.below(rounds);
            if !chosen.contains(&r) {
                chosen.push(r);
            }
        }
        let (ok, nodes) = rebuild(schedule, &chosen, rng, LNS_NODES_PER_ATTEMPT);
        spent += nodes.max(1);
        if ok {
            let cost = schedule.cost();
            if cost < best_cost {
                best_cost = cost;
                best = schedule.slots.clone();
            }
        }
    }
    (best, best_cost)
}

/// The three ways to split a group of four into two doubles.
const SPLITS: [[usize; 4]; 3] = [[0, 1, 2, 3], [0, 2, 1, 3], [0, 3, 1, 2]];

/// Chooses the partners inside every full group, so that partners repeat as rarely as possible.
/// Returns the chosen split index per round and group.
fn choose_partners(number_of_players: usize, layout: &[GroupKind], slots: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut partners = PairCounter::new(number_of_players);
    let mut opponents = PairCounter::new(number_of_players);
    let mut choice = vec![vec![0usize; layout.len()]; slots.len()];

    let apply = |partners: &mut PairCounter, opponents: &mut PairCounter, g: &[usize], split: &[usize; 4], value: i64| {
        let p = [g[split[0]], g[split[1]], g[split[2]], g[split[3]]];
        partners.add(p[0], p[1], value);
        partners.add(p[2], p[3], value);
        for &x in &p[0..2] {
            for &y in &p[2..4] {
                opponents.add(x, y, value);
            }
        }
    };

    // Encounters of the special groups are fixed.
    for round in slots {
        for (gi, kind) in layout.iter().enumerate() {
            let g = &round[gi * 4..gi * 4 + 4];
            match kind {
                GroupKind::ThreeDouble => {
                    partners.add(g[0], g[1], 1);
                    opponents.add(g[0], g[2], 1);
                    opponents.add(g[1], g[2], 1);
                }
                GroupKind::Single => opponents.add(g[0], g[1], 1),
                _ => {}
            }
        }
    }
    for (r, round) in slots.iter().enumerate() {
        for (gi, kind) in layout.iter().enumerate() {
            if *kind == GroupKind::Full {
                apply(&mut partners, &mut opponents, &round[gi * 4..gi * 4 + 4], &SPLITS[choice[r][gi]], 1);
            }
        }
    }

    // Greedy improvement until no group can be improved any more.
    let cost = |partners: &PairCounter, opponents: &PairCounter, g: &[usize], split: &[usize; 4]| -> i64 {
        let p = [g[split[0]], g[split[1]], g[split[2]], g[split[3]]];
        let mut c = (partners.get(p[0], p[1]) + partners.get(p[2], p[3])) * PARTNER_WEIGHT;
        for &x in &p[0..2] {
            for &y in &p[2..4] {
                c += opponents.get(x, y);
            }
        }
        c
    };
    for _pass in 0..20 {
        let mut improved = false;
        for (r, round) in slots.iter().enumerate() {
            for (gi, kind) in layout.iter().enumerate() {
                if *kind != GroupKind::Full {
                    continue;
                }
                let g = &round[gi * 4..gi * 4 + 4];
                let current = choice[r][gi];
                apply(&mut partners, &mut opponents, g, &SPLITS[current], -1);
                let best = (0..SPLITS.len())
                    .min_by_key(|&s| (cost(&partners, &opponents, g, &SPLITS[s]), s != current))
                    .unwrap();
                apply(&mut partners, &mut opponents, g, &SPLITS[best], 1);
                if best != current {
                    choice[r][gi] = best;
                    improved = true;
                }
            }
        }
        if !improved {
            break;
        }
    }
    choice
}

/// Smallest possible number of repeated encounters: the encounters of all rounds spread as
/// evenly as possible over all pairs of players.
fn repetition_lower_bound(number_of_players: usize, number_of_rounds: usize, layout: &[GroupKind]) -> i64 {
    let pairs = (number_of_players * number_of_players.saturating_sub(1) / 2) as i64;
    if pairs == 0 {
        return 0;
    }
    let per_round: usize = layout.iter().filter(|k| k.counts_encounters()).map(|k| k.real_slots() * (k.real_slots() - 1) / 2).sum();
    let total = (per_round * number_of_rounds) as i64;
    let (q, rem) = (total / pairs, total % pairs);
    let repeated = |c: i64| c * (c - 1) / 2;
    rem * repeated(q + 1) + (pairs - rem) * repeated(q)
}

/// Repeated partnerships for the given partner choice.
fn partner_repetitions(number_of_players: usize, layout: &[GroupKind], slots: &[Vec<usize>], splits: &[Vec<usize>]) -> i64 {
    let mut partners = PairCounter::new(number_of_players);
    for (r, round) in slots.iter().enumerate() {
        for (gi, kind) in layout.iter().enumerate() {
            let g = &round[gi * 4..gi * 4 + 4];
            match kind {
                GroupKind::Full => {
                    let s = SPLITS[splits[r][gi]];
                    partners.add(g[s[0]], g[s[1]], 1);
                    partners.add(g[s[2]], g[s[3]], 1);
                }
                GroupKind::ThreeDouble => partners.add(g[0], g[1], 1),
                _ => {}
            }
        }
    }
    partners.repetitions()
}

/// The schedule found by the local search: annealing, then rebuilding rounds exactly.
fn local_search(number_of_players: usize, number_of_rounds: usize, layout: &[GroupKind], rng: &mut Rng) -> Vec<Vec<usize>> {
    let mut schedule = Schedule::random(number_of_players, number_of_rounds, layout.to_vec(), rng);
    let target = schedule.minimal_role_penalty();
    let (mut slots, cost) = anneal(&mut schedule, target, rng);

    // A perfect schedule needs at most n - 1 encounters per player. The exact search only
    // works if every round contains the same players, i.e. without byes and single matches.
    let perfect_possible = 3 * number_of_rounds < number_of_players;
    if cost > target && perfect_possible && layout.iter().all(|k| *k == GroupKind::Full) {
        let mut schedule = Schedule::from_slots(number_of_players, layout.to_vec(), slots);
        slots = rebuild_rounds(&mut schedule, target, rng).0;
    }
    slots
}

/// A finished schedule: (repeated partners, cost), slots and partner splits.
type Candidate = ((i64, i64), Vec<Vec<usize>>, Vec<Vec<usize>>);

/// Creates the double tournament. Dummy players have ids >= `number_of_players`.
///
/// First the rotational construction (see `rotational`) tries to build the schedule from one
/// base round. If the result is provably optimal, it is taken. Otherwise the local search runs
/// as well and the better schedule wins: fewer repeated partners first, then fewer repeated
/// encounters and fairer roles.
pub(crate) fn solve(number_of_players: usize, number_of_rounds: usize, option: &Option<DrawOption>) -> Vec<Round> {
    let layout = group_layout(number_of_players, option);
    let mut rng = Rng(SEED);
    // Partners repeat as rarely as possible first, then all encounters and the roles.
    let evaluate = |slots: &[Vec<usize>], splits: &[Vec<usize>]| -> ((i64, i64), i64) {
        let schedule = Schedule::from_slots(number_of_players, layout.clone(), slots.to_vec());
        let partners = partner_repetitions(number_of_players, &layout, slots, splits);
        ((partners, schedule.cost()), schedule.minimal_role_penalty())
    };
    let optimum = repetition_lower_bound(number_of_players, number_of_rounds, &layout);

    let mut best: Option<Candidate> = None;
    let mut construction_rng = Rng(SEED ^ 0xD1B5_4A32_D192_ED03);
    let scalar = |slots: &[Vec<usize>]| -> i64 {
        let splits = vec![vec![0; layout.len()]; slots.len()];
        let ((partners, cost), _) = evaluate(slots, &splits);
        partners * 1_000_000 + cost
    };
    let constructed = solved::construct(number_of_players, number_of_rounds, &layout)
        .or_else(|| known::construct(number_of_players, number_of_rounds, &layout))
        .or_else(|| rotational::from_table(number_of_players, number_of_rounds, &layout))
        .or_else(|| known::from_one_more(number_of_players, number_of_rounds, &layout))
        .or_else(|| insert::construct(number_of_players, number_of_rounds, &layout))
        .or_else(|| rotational::construct(number_of_players, number_of_rounds, &layout, &mut construction_rng, &scalar));
    if let Some(slots) = constructed {
        // the construction puts partners into positions 0/1 and 2/3
        let splits = vec![vec![0; layout.len()]; slots.len()];
        let (cost, role_target) = evaluate(&slots, &splits);
        if cost == (0, optimum + role_target) {
            return to_rounds(&layout, &slots, &splits);
        }
        best = Some((cost, slots, splits));
    }
    let slots = local_search(number_of_players, number_of_rounds, &layout, &mut rng);
    let splits = choose_partners(number_of_players, &layout, &slots);
    let (cost, _) = evaluate(&slots, &splits);
    if best.as_ref().is_none_or(|(b, _, _)| cost < *b) {
        best = Some((cost, slots, splits));
    }
    let (cost, slots, splits) = best.expect("local search always gives a schedule");
    let mut schedule = Schedule::from_slots(number_of_players, layout.clone(), slots.clone());
    let balanced = balance(&mut schedule, &mut rng);
    if balanced != slots {
        // the balancing does not look at partners: keep it only if they do not repeat more often
        let balanced_splits = choose_partners(number_of_players, &layout, &balanced);
        if evaluate(&balanced, &balanced_splits).0 <= cost {
            return to_rounds(&layout, &balanced, &balanced_splits);
        }
    }
    to_rounds(&layout, &slots, &splits)
}

fn to_rounds(layout: &[GroupKind], slots: &[Vec<usize>], splits: &[Vec<usize>]) -> Vec<Round> {
    slots.iter().enumerate().map(|(r, round)| {
        let matches: Vec<Match> = layout.iter().enumerate().filter_map(|(gi, kind)| {
            let g = &round[gi * 4..gi * 4 + 4];
            match kind {
                GroupKind::Full => {
                    let s = SPLITS[splits[r][gi]];
                    Some(DoubleMatch { double_a: (g[s[0]], g[s[1]]), double_b: (g[s[2]], g[s[3]]) })
                }
                GroupKind::ThreeDouble | GroupKind::Single => {
                    Some(DoubleMatch { double_a: (g[0], g[1]), double_b: (g[2], g[3]) })
                }
                GroupKind::Bye { .. } => None,
            }
        }).collect();
        Round { round_number: r, matches }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct Stats {
        repeated_encounters: usize,
        repeated_partners: usize,
        repeated_opponents: usize,
        role_spread: [usize; ROLES],
    }

    fn stats(number_of_players: usize, rounds: &[Round]) -> Stats {
        let key = |a: usize, b: usize| (a.min(b), a.max(b));
        let real = |p: usize| p < number_of_players;
        let mut encounters: HashMap<(usize, usize), usize> = HashMap::new();
        let mut partners: HashMap<(usize, usize), usize> = HashMap::new();
        let mut opponents: HashMap<(usize, usize), usize> = HashMap::new();
        for round in rounds {
            for m in &round.matches {
                if let DoubleMatch { double_a: a, double_b: b } = m {
                    let players = [a.0, a.1, b.0, b.1];
                    for i in 0..4 {
                        for j in (i + 1)..4 {
                            if real(players[i]) && real(players[j]) {
                                *encounters.entry(key(players[i], players[j])).or_default() += 1;
                            }
                        }
                    }
                    if !real(b.0) && !real(b.1) {
                        // single match: the two real players are opponents
                        *opponents.entry(key(a.0, a.1)).or_default() += 1;
                        continue;
                    }
                    for (x, y) in [*a, *b] {
                        if real(x) && real(y) {
                            *partners.entry(key(x, y)).or_default() += 1;
                        }
                    }
                    for x in [a.0, a.1] {
                        for y in [b.0, b.1] {
                            if real(x) && real(y) {
                                *opponents.entry(key(x, y)).or_default() += 1;
                            }
                        }
                    }
                }
            }
        }
        let repeated = |h: &HashMap<(usize, usize), usize>| h.values().map(|v| v - 1).sum();

        // Recompute the special roles from the result to check fairness.
        let mut roles = vec![[0usize; ROLES]; number_of_players];
        for round in rounds {
            let mut playing = vec![false; number_of_players];
            for m in &round.matches {
                if let DoubleMatch { double_a: a, double_b: b } = m {
                    [a.0, a.1, b.0, b.1].iter().filter(|p| real(**p)).for_each(|p| playing[*p] = true);
                    let dummies = [a.0, a.1, b.0, b.1].iter().filter(|p| !real(**p)).count();
                    if dummies == 2 {
                        roles[a.0][Role::Single as usize] += 1;
                        roles[a.1][Role::Single as usize] += 1;
                    } else if dummies == 1 {
                        roles[b.0.min(b.1)][Role::Solo as usize] += 1;
                    }
                }
            }
            (0..number_of_players).filter(|p| !playing[*p]).for_each(|p| roles[p][Role::Bye as usize] += 1);
        }
        let mut role_spread = [0; ROLES];
        for (r, spread) in role_spread.iter_mut().enumerate() {
            let max = roles.iter().map(|c| c[r]).max().unwrap_or(0);
            let min = roles.iter().map(|c| c[r]).min().unwrap_or(0);
            *spread = max - min;
        }
        Stats { repeated_encounters: repeated(&encounters), repeated_partners: repeated(&partners), repeated_opponents: repeated(&opponents), role_spread }
    }

    #[test]
    fn perfect_schedule_for_16_players_5_rounds() {
        // Affine plane of order 4: everybody meets everybody exactly once.
        let rounds = solve(16, 5, &None);
        let s = stats(16, &rounds);
        assert_eq!(s.repeated_encounters, 0);
    }

    #[test]
    fn no_repetitions_when_easily_possible() {
        for (n, r) in [(24, 5), (32, 7), (64, 12), (100, 10)] {
            let rounds = solve(n, r, &None);
            let s = stats(n, &rounds);
            assert_eq!(s.repeated_encounters, 0, "{} players, {} rounds", n, r);
        }
    }

    #[test]
    fn perfect_schedules_close_to_the_maximum_number_of_rounds() {
        // annealing alone gets stuck with one repetition here, the round rebuilding fixes it
        for (n, r) in [(24, 6), (44, 11)] {
            let rounds = solve(n, r, &None);
            let s = stats(n, &rounds);
            assert_eq!(s.repeated_encounters, 0, "{} players, {} rounds", n, r);
        }
    }

    #[test]
    fn neither_partners_nor_opponents_repeat_in_hard_cases() {
        // close to the theoretical maximum of rounds, a few players meet twice, but then
        // once as partner and once as opponent
        for (n, r) in [(24, 6), (28, 7), (40, 12), (48, 12)] {
            let rounds = solve(n, r, &None);
            let s = stats(n, &rounds);
            assert_eq!(s.repeated_partners, 0, "{} players, {} rounds", n, r);
            assert_eq!(s.repeated_opponents, 0, "{} players, {} rounds", n, r);
        }
    }

    #[test]
    fn partners_never_repeat_with_many_rounds() {
        let rounds = solve(24, 8, &None);
        let s = stats(24, &rounds);
        assert_eq!(s.repeated_partners, 0);
        // every player needs 24 contacts but there are only 23 others
        assert!(s.repeated_encounters >= 12);
        assert!(s.repeated_encounters <= 30, "{}", s.repeated_encounters);
    }

    #[test]
    fn special_roles_are_spread_fairly() {
        let options = [DrawOption::AllInAction, DrawOption::ForceDoubleOnly, DrawOption::ValidCompositionsOnly];
        for n in [37, 38, 39] {
            for option in options.iter() {
                let option = Some(option.clone());
                let rounds = solve(n, 10, &option);
                let s = stats(n, &rounds);
                assert!(s.role_spread.iter().all(|&d| d <= 1), "{} {:?} {:?}", n, option, s.role_spread);
                assert_eq!(s.repeated_partners, 0, "{} {:?}", n, option);
                assert_eq!(s.repeated_opponents, 0, "{} {:?}", n, option);
                assert!(s.repeated_encounters <= 3, "{} {:?}", n, option);
            }
        }
    }

    #[test]
    fn perfect_schedules_up_to_the_maximum_number_of_rounds() {
        // The rotational construction reaches the theoretical maximum (n - 1) / 3 here.
        // Local search alone, and the published heuristics, stop several rounds earlier.
        for (n, r) in [(24, 7), (28, 9), (36, 11), (40, 13), (48, 15), (52, 17)] {
            let rounds = solve(n, r, &None);
            let s = stats(n, &rounds);
            assert_eq!(s.repeated_encounters, 0, "{} players, {} rounds", n, r);
        }
    }

    #[test]
    fn perfect_schedules_from_the_known_solutions() {
        let options = [DrawOption::AllInAction, DrawOption::ForceDoubleOnly, DrawOption::ValidCompositionsOnly];
        for (players, rounds) in [(32, 10), (44, 14), (56, 18), (68, 22), (80, 26), (92, 29)] {
            let schedule = solve(players, rounds, &None);
            assert_eq!(schedule.len(), rounds);
            assert_eq!(stats(players, &schedule).repeated_encounters, 0, "{players}");
            for option in &options {
                let schedule = solve(players - 1, rounds, &Some(option.clone()));
                let s = stats(players - 1, &schedule);
                assert_eq!(s.repeated_encounters, 0, "{} {:?}", players - 1, option);
                assert!(s.role_spread.iter().all(|&d| d <= 1), "{} {:?} {:?}", players - 1, option, s.role_spread);
            }
        }
    }

    #[test]
    fn precomputed_base_rounds_are_perfect() {
        use crate::double::base_rounds::BASE_ROUNDS;
        for entry in BASE_ROUNDS {
            let n = entry.players as usize;
            let options = [None, Some(DrawOption::AllInAction), Some(DrawOption::ForceDoubleOnly), Some(DrawOption::ValidCompositionsOnly)];
            let layout = options
                .iter()
                .map(|o| group_layout(n, o))
                .find(|l| rotational::layout_code(l) == entry.layout)
                .expect("layout of the entry exists");
            let r = entry.rounds as usize;
            let slots = rotational::from_table(n, r, &layout).expect("entry covers its rounds");
            let schedule = Schedule::from_slots(n, layout.clone(), slots.clone());
            // a permutation of all slots in every round
            for round in &slots {
                let mut sorted = round.clone();
                sorted.sort_unstable();
                assert_eq!(sorted, (0..layout.len() * 4).collect::<Vec<_>>(), "{} players layout {}", n, entry.layout);
            }
            assert_eq!(schedule.encounters.repetitions(), 0, "{} players layout {}", n, entry.layout);
            assert_eq!(schedule.cost(), schedule.minimal_role_penalty(), "roles, {} players layout {}", n, entry.layout);
            // dummies stay in the special groups
            for round in &slots {
                for (g, kind) in layout.iter().enumerate() {
                    let dummies = round[g * 4..g * 4 + 4].iter().filter(|&&p| p >= n).count();
                    assert_eq!(dummies, 4 - kind.real_slots(), "{} players layout {}", n, entry.layout);
                }
            }
        }
    }

    #[test]
    fn perfect_schedule_with_a_three_player_double() {
        // 40 slots with one dummy: every round one double with 3 players, nobody meets twice
        // and nobody plays alone twice.
        let rounds = solve(39, 12, &Some(DrawOption::AllInAction));
        let s = stats(39, &rounds);
        assert_eq!(s.repeated_encounters, 0);
        assert!(s.role_spread.iter().all(|&d| d <= 1), "{:?}", s.role_spread);
    }

    #[test]
    fn partners_never_repeat_beyond_the_maximum_number_of_rounds() {
        // 12 rounds with 16 players: repeated encounters are unavoidable, partners are not
        for (n, r) in [(16, 12), (20, 12), (24, 12)] {
            let rounds = solve(n, r, &None);
            let s = stats(n, &rounds);
            assert_eq!(s.repeated_partners, 0, "{} players, {} rounds", n, r);
        }
    }

    #[test]
    fn incremental_cost_matches_the_full_cost() {
        let mut rng = Rng(7);
        for (n, option) in [(24, None), (23, Some(DrawOption::AllInAction)), (22, Some(DrawOption::ForceDoubleOnly))] {
            let layout = group_layout(n, &option);
            let mut schedule = Schedule::random(n, 12, layout, &mut rng);
            schedule.recompute_repeats();
            let mut cost = schedule.cost();
            for _ in 0..2_000 {
                let round = rng.below(12);
                let s1 = schedule.movable[rng.below(schedule.movable.len())];
                let s2 = schedule.movable[rng.below(schedule.movable.len())];
                if s1 == s2 {
                    continue;
                }
                let mut changes = Vec::new();
                let (delta, fairness_delta) = schedule.swap_deltas(round, s1, s2, &mut changes);
                assert_eq!(delta, schedule.swap_delta(round, s1, s2));
                let fairness = schedule.fairness_penalty();
                cost += delta;
                schedule.apply_swap(round, s1, s2);
                assert_eq!(cost, schedule.cost());
                assert_eq!(fairness + fairness_delta, schedule.fairness_penalty());
                assert_eq!(schedule.repeats, schedule.player_repeats());
            }
        }
    }

    /// Repeated encounters per player: (min, max).
    fn repeats_per_player(n: usize, rounds: &[Round]) -> (usize, usize) {
        let mut met = vec![vec![0usize; n]; n];
        for round in rounds {
            for m in &round.matches {
                if let DoubleMatch { double_a: a, double_b: b } = m {
                    let players: Vec<usize> = [a.0, a.1, b.0, b.1].into_iter().filter(|&p| p < n).collect();
                    for i in 0..players.len() {
                        for j in (i + 1)..players.len() {
                            met[players[i]][players[j]] += 1;
                            met[players[j]][players[i]] += 1;
                        }
                    }
                }
            }
        }
        let per: Vec<usize> = met.iter().map(|row| row.iter().map(|c| c.saturating_sub(1)).sum()).collect();
        (*per.iter().min().unwrap(), *per.iter().max().unwrap())
    }

    #[test]
    fn unavoidable_repetitions_are_spread_over_the_players() {
        // every player meets 3 * 14 = 42 times but there are only 39 others: at least 3 repeated
        // encounters each, and nobody should get many more than the others
        let rounds = solve(40, 14, &None);
        let (min, max) = repeats_per_player(40, &rounds);
        assert!(min >= 3);
        assert!(max - min <= 3, "{} .. {}", min, max);
    }

    #[test]
    fn is_deterministic() {
        let a = solve(40, 12, &Some(DrawOption::AllInAction));
        let b = solve(40, 12, &Some(DrawOption::AllInAction));
        assert_eq!(format!("{:?}", a), format!("{:?}", b));
    }

    #[test]
    fn small_and_empty_inputs() {
        assert!(solve(0, 3, &None).iter().all(|r| r.matches.is_empty()));
        assert_eq!(solve(1, 2, &Some(DrawOption::AllInAction)).len(), 2);
        assert_eq!(solve(5, 2, &Some(DrawOption::AllInAction))[0].matches.len(), 2);
        assert_eq!(solve(4, 0, &None).len(), 0);
    }
}
