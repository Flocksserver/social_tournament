//! Construction of double schedules from one base round that is rotated.
//!
//! The players are arranged as points `(level, x)` with `x` in `Z_q` plus a few fixed points.
//! Round `g` is the base round with every `x` replaced by `x + g`; fixed points stay where they
//! are. Dummy players (ids >= `number_of_players`) are always fixed points, so the special
//! groups (3-player doubles, single matches, byes) look the same in every round, while the real
//! players in them change.
//!
//! Whether two players meet more than once only depends on their *difference class*: the levels
//! and the difference of their `x`. A pair of the base round with class `c` and offset `o`
//! meets the players `o + g` of class `c` in round `g`. So instead of checking all rounds, the
//! search only has to make sure that within every class the offsets are spread far enough. This
//! is the classical difference method of design theory (resolvable designs, Z-cyclic whist
//! tournaments) with two extensions:
//!
//! * **Windowed differences**: only the requested rounds `0..r` count. With `q > r` a class may
//!   be used several times as long as the offsets are at least `r` apart. This gives more room
//!   than the classical designs, which need `q = r`.
//! * **Capacities instead of "exactly once"**: partners, all encounters and special roles have
//!   separate limits. A limit of 1 for everything gives a perfect social golfer schedule;
//!   partners at most once and opponents at most twice is a whist tournament; above the maximum
//!   number of rounds the limits spread the unavoidable repetitions evenly.
//!
//! The base round is found by a deterministic backtracking search with restarts and a node
//! budget. Optionally the search only looks for base rounds that are symmetric under rotating
//! the three levels, which cuts the search space by a factor of three and finds the hard cases
//! (40 players with 13 rounds and similar) within milliseconds.

use super::base_rounds::{BaseRound, BASE_ROUNDS};
use super::solver::{GroupKind, Rng};

/// Upper bound on search steps over all structures, keeps the construction fast in wasm.
const TOTAL_NODE_BUDGET: usize = 8_000_000;
/// Base rounds compared when repetitions are unavoidable.
const SOLUTIONS_TO_COMPARE: usize = 40;
/// Search steps per restart.
const NODES_PER_ATTEMPT: usize = 50_000;

/// One way to arrange the players: `levels * q` rotating points and `fixed` fixed points.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Structure {
    q: usize,
    levels: usize,
    fixed: usize,
    /// Rotate the three levels (and three fixed points) together, see module docs.
    symmetric: bool,
}

/// The schedule to construct.
struct Task<'a> {
    number_of_players: usize,
    rounds: usize,
    layout: &'a [GroupKind],
    caps: Caps,
}

/// What a pair of points means for the search.
enum PairClass {
    /// At least one dummy: the encounter does not count.
    Ignore,
    /// Two real fixed points would meet in every round.
    Forbidden,
    /// Difference class `key`, offset of the pair, modulus of the offsets.
    Class { key: usize, offset: usize, modulus: usize },
}

#[derive(Clone, Copy)]
enum Undo {
    Total(usize, usize),
    Partner(usize, usize),
    Role(usize, usize),
    Slot(usize, usize),
}

/// Limits of the search. A count of a pair or player within the requested rounds may not
/// exceed these values.
#[derive(Clone, Copy, Debug)]
struct Caps {
    encounters: u8,
    partners: u8,
    roles: [u8; 3],
}

struct Search<'a> {
    st: Structure,
    rounds: usize,
    number_of_players: usize,
    dummies: usize,
    layout: &'a [GroupKind],
    caps: Caps,
    /// `total[key][offset]`: how often the pair with this offset meets within the rounds.
    total: Vec<Vec<u8>>,
    partner: Vec<Vec<u8>>,
    /// `roles[role * levels + level][x]`
    roles: Vec<Vec<u8>>,
    /// Base round: `slots[group * 4 + position]`, `usize::MAX` when empty.
    slots: Vec<usize>,
    free: Vec<bool>,
    rank: Vec<usize>,
    undo: Vec<Undo>,
    nodes: usize,
    limit: usize,
    /// Groups in the order they are filled: special groups first.
    order: Vec<usize>,
}

impl Structure {
    fn points(&self) -> usize {
        self.levels * self.q + self.fixed
    }

    fn rotate(&self, p: usize, g: usize) -> usize {
        let finite = self.levels * self.q;
        if p < finite {
            (p / self.q) * self.q + (p % self.q + g) % self.q
        } else {
            p
        }
    }

    /// Level rotation used by the symmetric search.
    fn sigma(&self, p: usize) -> usize {
        let finite = self.levels * self.q;
        if p < finite {
            ((p / self.q + 1) % self.levels) * self.q + p % self.q
        } else if self.fixed == 3 {
            finite + (p - finite + 1) % 3
        } else {
            p
        }
    }

    fn keys(&self) -> usize {
        self.levels * self.levels * self.q + self.fixed * self.levels
    }
}

impl<'a> Search<'a> {
    fn is_dummy(&self, p: usize) -> bool {
        p >= self.number_of_players
    }

    fn is_fixed(&self, p: usize) -> bool {
        p >= self.st.levels * self.st.q
    }

    fn class(&self, a: usize, b: usize) -> PairClass {
        if self.is_dummy(a) || self.is_dummy(b) {
            return PairClass::Ignore;
        }
        let (q, levels) = (self.st.q, self.st.levels);
        let (a, b) = (a.min(b), a.max(b));
        if self.is_fixed(b) {
            if self.is_fixed(a) {
                return PairClass::Forbidden;
            }
            let k = b - levels * q;
            return PairClass::Class { key: levels * levels * q + k * levels + a / q, offset: a % q, modulus: q };
        }
        let (i, x, j, y) = (a / q, a % q, b / q, b % q);
        let d = (y + q - x) % q;
        if i != j {
            return PairClass::Class { key: (i * levels + j) * q + d, offset: x, modulus: q };
        }
        let key = |d: usize| (i * levels + i) * q + d;
        if 2 * d < q {
            PairClass::Class { key: key(d), offset: x, modulus: q }
        } else if 2 * d > q {
            PairClass::Class { key: key(q - d), offset: y, modulus: q }
        } else {
            // {x, x + q/2} is the same pair as {x + q/2, x}: it comes back after q/2 rounds
            PairClass::Class { key: key(d), offset: x % d, modulus: d }
        }
    }

    /// Adds one occurrence at `offset` to `counts`: the pairs `offset + g` for `g < rounds`.
    fn add_counts(counts: &mut [u8], offset: usize, modulus: usize, rounds: usize, cap: u8) -> bool {
        let mut ok = true;
        for g in 0..rounds {
            let c = &mut counts[(offset + g) % modulus];
            *c += 1;
            if *c > cap {
                ok = false;
            }
        }
        if !ok {
            Self::remove_counts(counts, offset, modulus, rounds);
        }
        ok
    }

    fn remove_counts(counts: &mut [u8], offset: usize, modulus: usize, rounds: usize) {
        for g in 0..rounds {
            counts[(offset + g) % modulus] -= 1;
        }
    }

    fn rollback(&mut self, mark: usize) {
        while self.undo.len() > mark {
            match self.undo.pop().unwrap() {
                Undo::Total(key, offset) => {
                    let modulus = self.total[key].len();
                    Self::remove_counts(&mut self.total[key], offset, modulus, self.rounds);
                }
                Undo::Partner(key, offset) => {
                    let modulus = self.partner[key].len();
                    Self::remove_counts(&mut self.partner[key], offset, modulus, self.rounds);
                }
                Undo::Role(index, offset) => {
                    let modulus = self.roles[index].len();
                    Self::remove_counts(&mut self.roles[index], offset, modulus, self.rounds);
                }
                Undo::Slot(slot, p) => {
                    self.slots[slot] = usize::MAX;
                    self.free[p] = true;
                }
            }
        }
    }

    fn relation(kind: GroupKind, p1: usize, p2: usize) -> Option<bool> {
        let (lo, hi) = (p1.min(p2), p1.max(p2));
        match kind {
            GroupKind::Full => Some((lo, hi) == (0, 1) || (lo, hi) == (2, 3)),
            GroupKind::ThreeDouble => Some((lo, hi) == (0, 1)),
            GroupKind::Single => Some(false),
            GroupKind::Bye { .. } => None,
        }
    }

    /// Puts point `p` into `slot` and checks every limit. On failure nothing changes.
    fn place(&mut self, slot: usize, p: usize) -> bool {
        let mark = self.undo.len();
        let (g, pos) = (slot / 4, slot % 4);
        let kind = self.layout[g];
        if let Some(role) = kind.role(pos) {
            if !self.is_dummy(p) {
                if self.is_fixed(p) {
                    return false;
                }
                let index = role as usize * self.st.levels + p / self.st.q;
                let modulus = self.st.q;
                if !Self::add_counts(&mut self.roles[index], p % self.st.q, modulus, self.rounds, self.caps.roles[role as usize]) {
                    return false;
                }
                self.undo.push(Undo::Role(index, p % self.st.q));
            }
        }
        for other in 0..4 {
            let o = self.slots[g * 4 + other];
            if other == pos || o == usize::MAX {
                continue;
            }
            let partner = match Self::relation(kind, pos, other) {
                None => continue,
                Some(partner) => partner,
            };
            match self.class(p, o) {
                PairClass::Ignore => {}
                PairClass::Forbidden => {
                    self.rollback(mark);
                    return false;
                }
                PairClass::Class { key, offset, modulus } => {
                    if !Self::add_counts(&mut self.total[key], offset, modulus, self.rounds, self.caps.encounters) {
                        self.rollback(mark);
                        return false;
                    }
                    self.undo.push(Undo::Total(key, offset));
                    if partner {
                        if !Self::add_counts(&mut self.partner[key], offset, modulus, self.rounds, self.caps.partners) {
                            self.rollback(mark);
                            return false;
                        }
                        self.undo.push(Undo::Partner(key, offset));
                    }
                }
            }
        }
        self.slots[slot] = p;
        self.free[p] = false;
        self.undo.push(Undo::Slot(slot, p));
        true
    }

    /// Whether `p` could be an opponent of `o` without breaking the encounter limit.
    fn compatible(&self, p: usize, o: usize) -> bool {
        match self.class(p, o) {
            PairClass::Ignore => true,
            PairClass::Forbidden => false,
            PairClass::Class { key, offset, modulus } => (0..self.rounds).all(|g| self.total[key][(offset + g) % modulus] < self.caps.encounters),
        }
    }

    /// Next empty slot in fill order.
    fn next_slot(&self) -> Option<usize> {
        for &g in &self.order {
            let real = self.layout[g].real_slots();
            for pos in 0..real {
                if self.slots[g * 4 + pos] == usize::MAX {
                    return Some(g * 4 + pos);
                }
            }
        }
        None
    }

    /// Symmetry breaking inside a group: partners are ordered, and so are the members of
    /// special groups.
    fn allowed(&self, slot: usize, p: usize) -> bool {
        let (g, pos) = (slot / 4, slot % 4);
        let before = |position: usize| self.slots[g * 4 + position];
        let after = |position: usize| self.rank[before(position)] < self.rank[p];
        match self.layout[g] {
            // Without a separate partner limit the split into doubles does not matter and the
            // members are simply ordered; with it, only the two members of the second double.
            GroupKind::Full => match pos {
                0 => true,
                1 => true,
                2 => self.caps.partners < self.caps.encounters || after(1),
                _ => after(2),
            },
            GroupKind::ThreeDouble => pos != 1 || after(0),
            GroupKind::Single => pos != 1 || after(0),
            GroupKind::Bye { .. } => pos == 0 || after(pos - 1),
        }
    }

    /// After a full group is complete, the symmetric search adds its two images.
    fn add_images(&mut self, g: usize) -> bool {
        let mut group: Vec<usize> = self.slots[g * 4..g * 4 + 4].to_vec();
        let mut sorted_group = group.clone();
        sorted_group.sort_unstable();
        for _ in 0..2 {
            group = group.iter().map(|&p| self.st.sigma(p)).collect();
            let mut sorted = group.clone();
            sorted.sort_unstable();
            if sorted == sorted_group {
                return true;
            }
            let target = match self.order.iter().copied().find(|&h| self.layout[h] == GroupKind::Full && self.slots[h * 4] == usize::MAX) {
                Some(h) => h,
                None => return false,
            };
            for (pos, &p) in group.iter().enumerate() {
                if !self.free[p] || !self.place(target * 4 + pos, p) {
                    return false;
                }
            }
        }
        true
    }

    fn dfs(&mut self) -> bool {
        if self.nodes > self.limit {
            return false;
        }
        let slot = match self.next_slot() {
            None => return true,
            Some(slot) => slot,
        };
        let (g, pos) = (slot / 4, slot % 4);
        if self.layout[g] == GroupKind::Full && pos == 0 {
            // Every point has to be in some full group, and all full groups are alike: open the
            // group with the most constrained point and do not branch.
            let candidates: Vec<usize> = (0..self.free.len()).filter(|&p| self.free[p]).collect();
            let p = candidates
                .iter()
                .copied()
                .min_by_key(|&p| (candidates.iter().filter(|&&o| o != p && self.compatible(p, o)).count(), self.rank[p]))
                .expect("free points left for the open groups");
            self.nodes += 1;
            let mark = self.undo.len();
            if self.place(slot, p) && self.dfs() {
                return true;
            }
            self.rollback(mark);
            return false;
        }
        let mut candidates: Vec<usize> = (0..self.free.len()).filter(|&p| self.free[p] && !self.is_dummy(p)).collect();
        candidates.sort_unstable_by_key(|&p| self.rank[p]);
        for p in candidates {
            if !self.allowed(slot, p) {
                continue;
            }
            self.nodes += 1;
            if self.nodes > self.limit {
                return false;
            }
            let mark = self.undo.len();
            if self.place(slot, p) {
                let complete = self.layout[g] == GroupKind::Full && pos == 3;
                if (!complete || !self.st.symmetric || self.add_images(g)) && self.dfs() {
                    return true;
                }
            }
            self.rollback(mark);
        }
        false
    }
}

/// Builds the search for one structure. Dummies and the fixed group of the symmetric search
/// are placed already. Returns `None` if the structure does not fit the layout.
fn prepare<'a>(st: Structure, number_of_players: usize, rounds: usize, layout: &'a [GroupKind], caps: Caps) -> Option<Search<'a>> {
    let slot_count = layout.len() * 4;
    if st.points() != slot_count || st.q == 0 {
        return None;
    }
    let dummies = slot_count - number_of_players;
    if dummies > st.fixed {
        return None;
    }
    let full_groups = layout.iter().filter(|k| **k == GroupKind::Full).count();
    // each real fixed point needs a full group of its own
    if st.fixed - dummies > full_groups {
        return None;
    }
    let keys = st.keys();
    let mut search = Search {
        st,
        rounds,
        number_of_players,
        dummies,
        layout,
        caps,
        total: vec![Vec::new(); keys],
        partner: vec![Vec::new(); keys],
        roles: vec![vec![0; st.q]; 3 * st.levels],
        slots: vec![usize::MAX; slot_count],
        free: vec![true; slot_count],
        rank: (0..slot_count).collect(),
        undo: Vec::new(),
        nodes: 0,
        limit: 0,
        order: Vec::new(),
    };
    // modulus per key: q, or q/2 for the pairs at distance q/2
    for key in 0..keys {
        let modulus = if key < st.levels * st.levels * st.q {
            let (block, d) = (key / st.q, key % st.q);
            let (i, j) = (block / st.levels, block % st.levels);
            if i == j && 2 * d == st.q {
                d
            } else {
                st.q
            }
        } else {
            st.q
        };
        search.total[key] = vec![0; modulus.max(1)];
        search.partner[key] = vec![0; modulus.max(1)];
    }
    search.order = (0..layout.len()).filter(|&g| layout[g] != GroupKind::Full).collect();
    search.order.extend((0..layout.len()).filter(|&g| layout[g] == GroupKind::Full));
    // dummies into the special groups, in the slots after the real players
    let mut dummy = number_of_players;
    for g in 0..layout.len() {
        for pos in layout[g].real_slots()..4 {
            if dummy >= slot_count {
                return None;
            }
            search.slots[g * 4 + pos] = dummy;
            search.free[dummy] = false;
            dummy += 1;
        }
    }
    if dummy != slot_count {
        return None;
    }
    Some(search)
}

/// Runs restarts of the search for one structure. Every base round found is passed to `found`;
/// the search stops when `found` returns true or the budget is spent.
fn search_structure(st: Structure, task: &Task, budget: usize, rng: &mut Rng, found: &mut dyn FnMut(&[usize]) -> bool) {
    let mut search = match prepare(st, task.number_of_players, task.rounds, task.layout, task.caps) {
        Some(search) => search,
        None => return,
    };
    let initial_slots = search.slots.clone();
    let initial_free = search.free.clone();
    let mut spent = 0;
    while spent < budget {
        search.slots.clone_from(&initial_slots);
        search.free.clone_from(&initial_free);
        search.undo.clear();
        search.total.iter_mut().chain(search.partner.iter_mut()).chain(search.roles.iter_mut()).for_each(|c| c.iter_mut().for_each(|v| *v = 0));
        let n = search.rank.len();
        for i in (1..n).rev() {
            search.rank.swap(i, rng.below(i + 1));
        }
        search.nodes = 0;
        search.limit = NODES_PER_ATTEMPT.min(budget - spent);
        if st.symmetric && !seed_symmetric(&mut search) {
            return;
        }
        let success = search.dfs();
        spent += search.nodes.max(1);
        if success && found(&search.slots) {
            return;
        }
    }
}

/// The symmetric search with one fixed point needs the group of the fixed point to be closed
/// under the level rotation: it is `{fixed, (0,0), (0,1), (0,2)}`.
fn seed_symmetric(search: &mut Search) -> bool {
    if search.st.fixed != 1 {
        return true;
    }
    let st = search.st;
    let fixed = st.levels * st.q;
    let triple = [0, st.q, 2 * st.q];
    let g = if search.dummies == 1 {
        // the dummy sits in the special group already
        match (0..search.layout.len()).find(|&g| search.slots[g * 4..g * 4 + 4].contains(&fixed)) {
            Some(g) => g,
            None => return false,
        }
    } else {
        match search.order.iter().copied().find(|&g| search.layout[g] == GroupKind::Full) {
            Some(g) => g,
            None => return false,
        }
    };
    let positions: Vec<usize> = (0..4).filter(|&pos| search.slots[g * 4 + pos] == usize::MAX).collect();
    let points: Vec<usize> = if search.dummies == 1 { triple.to_vec() } else { vec![fixed, 0, st.q, 2 * st.q] };
    if positions.len() != points.len() {
        return false;
    }
    positions.iter().zip(points).all(|(&pos, p)| search.place(g * 4 + pos, p))
}

/// Structures to try, most promising first.
fn structures(slot_count: usize, dummies: usize, full_groups: usize, rounds: usize) -> Vec<Structure> {
    let mut result = Vec::new();
    let mut push = |st: Structure| {
        let fits = st.q >= rounds && st.points() == slot_count && st.fixed >= dummies && st.fixed - dummies <= full_groups;
        if fits && !result.contains(&st) {
            result.push(st);
        }
    };
    let three_levels = |fixed: usize, symmetric: bool| -> Option<Structure> {
        (slot_count > fixed && (slot_count - fixed).is_multiple_of(3)).then(|| Structure { q: (slot_count - fixed) / 3, levels: 3, fixed, symmetric })
    };
    // three levels with one or three fixed points, symmetric search first
    for fixed in [1, 3] {
        if dummies == 0 || (fixed == 1 && dummies == 1) {
            three_levels(fixed, true).into_iter().for_each(&mut push);
        }
    }
    // three levels: exactly as many rotations as rounds (classical difference method), then
    // the fewest fixed points (windowed differences)
    if slot_count >= 3 * rounds {
        three_levels(slot_count - 3 * rounds, false).into_iter().for_each(&mut push);
    }
    for fixed in dummies.max(1)..dummies.max(1) + 3 {
        three_levels(fixed, false).into_iter().for_each(&mut push);
    }
    // one big cycle (Z-cyclic whist tournaments are of this kind)
    for fixed in dummies.max(1)..=dummies.max(1) + 1 {
        if slot_count > fixed {
            push(Structure { q: slot_count - fixed, levels: 1, fixed, symmetric: false });
        }
    }
    // two levels
    for fixed in dummies.max(1)..=dummies.max(1) + 2 {
        if slot_count > fixed && (slot_count - fixed).is_multiple_of(2) {
            push(Structure { q: (slot_count - fixed) / 2, levels: 2, fixed, symmetric: false });
        }
    }
    result
}

/// Identifies the special groups of a layout: 0 none, 1 three-player double, 2 single match,
/// 3 single match and three-player double, 10 + n a bye group with n real players.
pub(crate) fn layout_code(layout: &[GroupKind]) -> u8 {
    let special: Vec<GroupKind> = layout.iter().copied().filter(|k| *k != GroupKind::Full).collect();
    match special.as_slice() {
        [] => 0,
        [GroupKind::ThreeDouble] => 1,
        [GroupKind::Single] => 2,
        [GroupKind::Single, GroupKind::ThreeDouble] => 3,
        [GroupKind::Bye { real_players }] => 10 + *real_players as u8,
        _ => u8::MAX,
    }
}

/// Smallest possible limits for the given number of rounds.
fn caps(number_of_players: usize, rounds: usize, layout: &[GroupKind]) -> Caps {
    let others = number_of_players.saturating_sub(1).max(1);
    let div_ceil = |a: usize, b: usize| a.div_ceil(b.max(1)).max(1);
    let mut roles = [0usize; 3];
    for kind in layout {
        for pos in 0..kind.real_slots() {
            if let Some(role) = kind.role(pos) {
                roles[role as usize] += rounds;
            }
        }
    }
    let to_u8 = |v: usize| v.min(u8::MAX as usize - 1) as u8;
    Caps {
        encounters: to_u8(div_ceil(3 * rounds, others)),
        partners: to_u8(div_ceil(rounds, others)),
        roles: roles.map(|t| to_u8(div_ceil(t, number_of_players))),
    }
}

/// The precomputed base round for this number of players and layout, if any.
fn table_entry(number_of_players: usize, layout: &[GroupKind]) -> Option<&'static BaseRound> {
    let code = layout_code(layout);
    BASE_ROUNDS.iter().find(|e| e.players as usize == number_of_players && e.layout == code)
}

/// Slots of all rounds from the precomputed base round, if it covers the requested rounds.
pub(crate) fn from_table(number_of_players: usize, rounds: usize, layout: &[GroupKind]) -> Option<Vec<Vec<usize>>> {
    let entry = table_entry(number_of_players, layout)?;
    if rounds == 0 || rounds > entry.rounds as usize || entry.slots.len() != layout.len() * 4 {
        return None;
    }
    let st = Structure { q: entry.q as usize, levels: entry.levels as usize, fixed: entry.fixed as usize, symmetric: false };
    Some((0..rounds).map(|g| entry.slots.iter().map(|&p| st.rotate(p as usize, g)).collect()).collect())
}

/// Tries to construct the slots of all rounds (`slots[round][group * 4 + position]`, partners
/// in positions 0/1 and 2/3) for the given layout. Returns `None` if no base round was found
/// within the node budget. When a perfect schedule is impossible, several base rounds are
/// compared with `evaluate` (lower is better) and the best one is returned.
pub(crate) fn construct(number_of_players: usize, rounds: usize, layout: &[GroupKind], rng: &mut Rng, evaluate: &dyn Fn(&[Vec<usize>]) -> i64) -> Option<Vec<Vec<usize>>> {
    if rounds == 0 || number_of_players < 4 || layout.is_empty() {
        return None;
    }
    let slot_count = layout.len() * 4;
    let dummies = slot_count - number_of_players;
    let tight = caps(number_of_players, rounds, layout);
    let full_groups = layout.iter().filter(|k| **k == GroupKind::Full).count();
    let mut attempts: Vec<(Caps, Vec<Structure>)> = Vec::new();
    if tight.encounters == 1 {
        // The offline search with a much larger budget found no perfect base round for this
        // many rounds, the search here would not either.
        if table_entry(number_of_players, layout).is_some_and(|e| (e.rounds as usize) < rounds) {
            return None;
        }
        attempts.push((tight, structures(slot_count, dummies, full_groups, rounds)));
    } else {
        // More rounds than a perfect schedule allows. Partners still never repeat, which is
        // what whist tournaments do: Z-cyclic ones are one big cycle plus a fixed point. First
        // with the fewest possible encounters, then with one more.
        let cycles: Vec<Structure> = structures(slot_count, dummies, full_groups, rounds).into_iter().filter(|st| st.levels == 1).collect();
        attempts.push((tight, cycles.clone()));
        attempts.push((Caps { encounters: tight.encounters + 1, ..tight }, cycles));
    }
    let perfect = tight.encounters == 1;
    let total: usize = attempts.iter().map(|(_, s)| s.len()).sum();
    let mut remaining = TOTAL_NODE_BUDGET;
    let mut index = 0;
    let mut best: Option<(i64, Vec<Vec<usize>>)> = None;
    for (caps, candidates) in attempts {
        for st in candidates {
            index += 1;
            // the first structures get the larger share of the budget
            let budget = if index == total { remaining } else { remaining / 2 };
            remaining -= budget;
            let mut count = 0;
            let task = Task { number_of_players, rounds, layout, caps };
            search_structure(st, &task, budget, rng, &mut |base| {
                let slots: Vec<Vec<usize>> = (0..rounds).map(|g| base.iter().map(|&p| st.rotate(p, g)).collect()).collect();
                let cost = if perfect { 0 } else { evaluate(&slots) };
                if best.as_ref().is_none_or(|(c, _)| cost < *c) {
                    best = Some((cost, slots));
                }
                count += 1;
                perfect || count >= SOLUTIONS_TO_COMPARE
            });
            if best.is_some() {
                return best.map(|(_, slots)| slots);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::double::solver::group_layout_for_tests;

    /// Survey of the construction, run with `cargo test --release survey -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn survey() {
        let range: Vec<usize> = std::env::var("SURVEY").unwrap_or_else(|_| "16 80".into()).split(' ').map(|v| v.parse().unwrap()).collect();
        for n in range[0]..=range[1] {
            let layout = group_layout_for_tests(n);
            let max = (n - 1) / 3;
            let mut line = format!("{:>3} players (max {:>2}):", n, max);
            for r in (max.saturating_sub(3).max(1)..=max).rev() {
                let start = std::time::Instant::now();
                let seed: u64 = std::env::var("SEED").map(|v| v.parse().unwrap()).unwrap_or(0x9E37_79B9_7F4A_7C15);
                let found = construct(n, r, &layout, &mut Rng(seed), &|_| 0).is_some();
                line += &format!(" {}:{}({}ms)", r, if found { "ok" } else { "-" }, start.elapsed().as_millis());
                if found {
                    break;
                }
            }
            println!("{}", line);
        }
    }
}

/// Offline precomputation of base rounds, see `base_rounds.rs`. Run with
/// `PRECOMPUTE="16 100" BUDGET=40000000 cargo test --release precompute -- --ignored --nocapture`.
#[cfg(test)]
mod precompute {
    use super::*;
    use crate::double::solver::group_layout;
    use crate::double::DrawOption;
    use std::sync::{Arc, Mutex};

    /// Every structure that fits, the promising ones first.
    fn all_structures(slot_count: usize, dummies: usize, full_groups: usize, rounds: usize) -> Vec<Structure> {
        let mut result = structures(slot_count, dummies, full_groups, rounds);
        for levels in [3, 2, 4, 1, 5, 6] {
            for fixed in dummies.max(1)..=dummies + full_groups {
                if slot_count > fixed && (slot_count - fixed).is_multiple_of(levels) {
                    let st = Structure { q: (slot_count - fixed) / levels, levels, fixed, symmetric: false };
                    let fits = st.q >= rounds && st.fixed - dummies <= full_groups;
                    if fits && !result.contains(&st) {
                        result.push(st);
                    }
                }
            }
        }
        result
    }

    /// Searches a perfect base round for `rounds` rounds, trying every structure with
    /// growing budgets.
    fn find(number_of_players: usize, rounds: usize, layout: &[GroupKind], budget: usize) -> Option<(Structure, Vec<usize>)> {
        let slot_count = layout.len() * 4;
        let dummies = slot_count - number_of_players;
        let full_groups = layout.iter().filter(|k| **k == GroupKind::Full).count();
        let caps = caps(number_of_players, rounds, layout);
        if caps.encounters != 1 {
            return None;
        }
        let primary = structures(slot_count, dummies, full_groups, rounds).len();
        let candidates = all_structures(slot_count, dummies, full_groups, rounds);
        let task = Task { number_of_players, rounds, layout, caps };
        for pass in 0..3 {
            for (i, &st) in candidates.iter().enumerate() {
                let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ ((pass * 1000 + i) as u64 + 1).wrapping_mul(0xD1B5_4A32_D192_ED03));
                let mut found = None;
                // the symmetric search is the most successful one, the extra structures rarely help
                let weight = if st.symmetric { 4.0 } else if i < primary { 1.0 } else { 0.25 };
                let share = (budget as f64 * weight) as usize * (1 << pass);
                search_structure(st, &task, share, &mut rng, &mut |base| {
                    found = Some(base.to_vec());
                    true
                });
                if let Some(base) = found {
                    return Some((st, base));
                }
            }
        }
        None
    }

    #[test]
    #[ignore]
    fn precompute() {
        let range: Vec<usize> = std::env::var("PRECOMPUTE").unwrap_or_else(|_| "16 40".into()).split(' ').map(|v| v.parse().unwrap()).collect();
        let budget: usize = std::env::var("BUDGET").map(|v| v.parse().unwrap()).unwrap_or(20_000_000);
        let mut jobs: Vec<(usize, Vec<GroupKind>)> = Vec::new();
        for n in range[0]..=range[1] {
            let mut codes = Vec::new();
            for option in [DrawOption::AllInAction, DrawOption::ForceDoubleOnly, DrawOption::ValidCompositionsOnly] {
                let option = if n.is_multiple_of(4) { None } else { Some(option) };
                let layout = group_layout(n, &option);
                let code = layout_code(&layout);
                if !codes.contains(&code) {
                    codes.push(code);
                    jobs.push((n, layout));
                }
            }
        }
        jobs.reverse();
        // results of an earlier run: only better ones are searched
        let previous: Vec<(usize, u8, usize, String)> = std::env::var("PREVIOUS")
            .ok()
            .map(|path| std::fs::read_to_string(path).unwrap())
            .unwrap_or_default()
            .lines()
            .map(|line| {
                let field = |name: &str| -> usize {
                    let start = line.find(&format!("{}: ", name)).unwrap() + name.len() + 2;
                    line[start..].split(|c: char| !c.is_ascii_digit()).next().unwrap().parse().unwrap()
                };
                (field("players"), field("layout") as u8, field("rounds"), line.to_string())
            })
            .collect();
        let previous = &previous;
        let jobs = Arc::new(Mutex::new(jobs));
        let results = Arc::new(Mutex::new(Vec::new()));
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        std::thread::scope(|scope| {
            for _ in 0..threads {
                let jobs = Arc::clone(&jobs);
                let results = Arc::clone(&results);
                scope.spawn(move || loop {
                    let job = jobs.lock().unwrap().pop();
                    let (n, layout) = match job {
                        Some(job) => job,
                        None => break,
                    };
                    let max = (n - 1) / 3;
                    let known = previous.iter().find(|p| p.0 == n && p.1 == layout_code(&layout)).cloned();
                    let floor = known.as_ref().map_or(0, |p| p.2);
                    let mut return_known = true;
                    for rounds in ((floor + 1)..=max).rev() {
                        let start = std::time::Instant::now();
                        if let Some((st, base)) = find(n, rounds, &layout, budget) {
                            let line = format!(
                                "    BaseRound {{ players: {}, layout: {}, rounds: {}, q: {}, levels: {}, fixed: {}, slots: &{:?} }},",
                                n,
                                layout_code(&layout),
                                rounds,
                                st.q,
                                st.levels,
                                st.fixed,
                                base
                            );
                            eprintln!("{:>3} players layout {:>2}: {:>2} of {:>2} rounds ({} ms)", n, layout_code(&layout), rounds, max, start.elapsed().as_millis());
                            results.lock().unwrap().push((n, layout_code(&layout), line));
                            return_known = false;
                            break;
                        }
                    }
                    if return_known {
                        if let Some(p) = known {
                            results.lock().unwrap().push((p.0, p.1, p.3));
                        }
                    }
                });
            }
        });
        let mut results = results.lock().unwrap().clone();
        results.sort();
        let out = std::env::var("OUT").unwrap_or_else(|_| "base_rounds.txt".into());
        std::fs::write(out, results.iter().map(|r| r.2.clone() + "\n").collect::<String>()).unwrap();
    }
}
