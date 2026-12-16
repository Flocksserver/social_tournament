//! Perfect schedules for `4m + 1` and `4m + 2` players from a perfect schedule of `4m` players.
//!
//! The extra players are inserted into the rounds of the smaller schedule:
//!
//! * byes for one player (`4m + 1`): in every round the extra player takes the place of one
//!   player of a group, who has the bye,
//! * byes for two players (`4m + 2`): the same with two extra players in two different groups,
//! * a single match and a 3-player double (`4m + 1`): one group is split, two of its players play
//!   the single match, the other two play the 3-player double with the extra player,
//! * a single match (`4m + 2`): the two extra players take the places of two players of different
//!   groups, who play the single match. They must not have met in the smaller schedule, so this
//!   needs a schedule with fewer than its maximum rounds.
//!
//! Players of a group of the smaller schedule meet only there, so nobody meets anybody twice if
//! every extra player meets different players in every round. Byes and single matches go to
//! different players, else to at most two each. The groups and players were chosen offline by a
//! small local search (min-conflicts) and are stored in `insertions.rs`: the search needs up to
//! many seconds.

use super::insertions::INSERTIONS;
use super::known;
use super::rotational;
use super::solver::GroupKind;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    /// The extra players replace one player each, who has a bye.
    Byes,
    /// One group is split into a single match and a 3-player double with the extra player.
    SingleAndThree,
    /// The two extra players replace one player each, who play the single match.
    Single,
}

/// The kind of insertion and the number of extra players for the layout, if it is one of them.
fn kind_of(number_of_players: usize, layout: &[GroupKind]) -> Option<(Kind, usize)> {
    let full = layout.iter().filter(|k| **k == GroupKind::Full).count();
    let special: Vec<GroupKind> = layout[full..].to_vec();
    let extra = number_of_players % 4;
    match (extra, special.as_slice()) {
        (1, [GroupKind::Bye { real_players: 1 }]) => Some((Kind::Byes, 1)),
        (2, [GroupKind::Bye { real_players: 2 }]) => Some((Kind::Byes, 2)),
        (1, [GroupKind::Single, GroupKind::ThreeDouble]) if full >= 1 => Some((Kind::SingleAndThree, 1)),
        (2, [GroupKind::Single]) => Some((Kind::Single, 2)),
        _ => None,
    }
}

/// Slots of all rounds (`slots[round][group * 4 + position]`, partners in positions 0/1 and
/// 2/3) for the layout, if the extra players were inserted into the smaller schedule offline.
pub(crate) fn construct(number_of_players: usize, rounds: usize, layout: &[GroupKind]) -> Option<Vec<Vec<usize>>> {
    let (kind, extra) = kind_of(number_of_players, layout)?;
    let code = rotational::layout_code(layout);
    let entry = INSERTIONS.iter().find(|e| e.players as usize == number_of_players && e.layout == code)?;
    if rounds == 0 || rounds > entry.rounds as usize {
        return None;
    }
    let base_players = number_of_players - extra;
    let groups = base_groups(base_players, rounds)?;
    let choices: Vec<Vec<Choice>> = entry.choices.chunks(extra).take(rounds).map(|c| c.iter().map(|&i| choice(kind, i as usize)).collect()).collect();
    Some(build(&groups, kind, &choices, base_players, number_of_players))
}

/// The groups of the perfect schedule of `base_players` players, if there is one.
fn base_groups(base_players: usize, rounds: usize) -> Option<Vec<Vec<[usize; 4]>>> {
    if base_players < 8 {
        return None;
    }
    let full = vec![GroupKind::Full; base_players / 4];
    let base = known::construct(base_players, rounds, &full).or_else(|| rotational::from_table(base_players, rounds, &full))?;
    Some(base.iter().map(|round| round.chunks(4).map(|g| [g[0], g[1], g[2], g[3]]).collect()).collect())
}

/// An option of an extra player in one round: the group and the player(s) of the group who leave
/// it (the one with the bye, or the two of the single match).
#[derive(Clone, Copy)]
struct Choice {
    group: usize,
    /// index into `leaving(kind)`
    option: usize,
}

/// The choice with the index `group * leaving(kind).len() + option`.
fn choice(kind: Kind, index: usize) -> Choice {
    let per_group = leaving(kind).len();
    Choice { group: index / per_group, option: index % per_group }
}

/// Positions in a group that leave it, by kind.
fn leaving(kind: Kind) -> &'static [&'static [usize]] {
    match kind {
        Kind::Byes | Kind::Single => &[&[0], &[1], &[2], &[3]],
        Kind::SingleAndThree => &[&[0, 1], &[0, 2], &[0, 3], &[1, 2], &[1, 3], &[2, 3]],
    }
}

/// The slots of the layout from the groups of the smaller schedule and the choices. Extra players
/// are `base_players..number_of_players`, dummies follow.
fn build(groups: &[Vec<[usize; 4]>], kind: Kind, choices: &[Vec<Choice>], base_players: usize, number_of_players: usize) -> Vec<Vec<usize>> {
    let mut dummies = number_of_players..;
    let dummy_ids: Vec<usize> = (0..4).map(|_| dummies.next().expect("unbounded")).collect();
    groups
        .iter()
        .zip(choices)
        .map(|(round, chosen)| {
            let mut slots = Vec::new();
            let mut special = Vec::new();
            for (gi, group) in round.iter().enumerate() {
                let Some((e, c)) = chosen.iter().enumerate().find(|(_, c)| c.group == gi) else {
                    slots.extend(group);
                    continue;
                };
                let leave = leaving(kind)[c.option];
                let (out, stay): (Vec<usize>, Vec<usize>) = (0..4).partition(|i| leave.contains(i));
                let extra = base_players + e;
                match kind {
                    Kind::Byes | Kind::Single => {
                        slots.push(extra);
                        slots.extend(stay.iter().map(|&i| group[i]));
                        special.push(group[out[0]]);
                    }
                    Kind::SingleAndThree => {
                        // single match, then the 3-player double: the extra player and one of
                        // the others are partners, the third player plays alone
                        special.extend(out.iter().map(|&i| group[i]));
                        special.extend([dummy_ids[0], dummy_ids[1]]);
                        special.extend([extra, group[stay[0]], group[stay[1]], dummy_ids[2]]);
                    }
                }
            }
            if kind != Kind::SingleAndThree {
                special.sort_unstable();
                let real = special.len();
                special.extend(&dummy_ids[..4 - real]);
            }
            slots.extend(special);
            slots
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::double::DrawOption;
    use crate::double::solver::{group_layout, Rng};
    use std::sync::{Arc, Mutex};

    struct Search<'a> {
        groups: &'a [Vec<[usize; 4]>],
        kind: Kind,
        extra: usize,
        /// `met[e][p]`: how often extra player `e` meets player `p`
        met: Vec<Vec<i32>>,
        /// how often a player has the special role (bye, single match)
        role: Vec<i32>,
        /// how often a player may have the special role
        role_cap: i32,
        /// `choices[round][e]`
        choices: Vec<Vec<Choice>>,
        /// single matches: `met_before[a][b]` if `a` and `b` meet in the smaller schedule,
        /// `singles[a][b]` how often they play the single match
        met_before: Vec<Vec<bool>>,
        singles: Vec<Vec<i32>>,
    }

    impl<'a> Search<'a> {
        fn new(groups: &'a [Vec<[usize; 4]>], kind: Kind, extra: usize, number_of_players: usize, role_cap: i32) -> Self {
            Search {
                groups,
                kind,
                extra,
                met: vec![vec![0; number_of_players]; extra],
                role: vec![0; number_of_players],
                role_cap,
                choices: Vec::new(),
                met_before: if kind == Kind::Single { met_before(groups, number_of_players) } else { Vec::new() },
                singles: if kind == Kind::Single { vec![vec![0; number_of_players]; number_of_players] } else { Vec::new() },
            }
        }

        /// The player of round `r` who leaves the group for extra player `e` with choice `c`.
        fn leaver(&self, r: usize, c: Choice) -> usize {
            self.groups[r][c.group][leaving(self.kind)[c.option][0]]
        }

        /// Adds (`d = 1`) or removes (`d = -1`) the single match of round `r`.
        fn apply_single(&mut self, r: usize, d: i32) {
            if self.kind == Kind::Single {
                let (a, b) = (self.leaver(r, self.choices[r][0]), self.leaver(r, self.choices[r][1]));
                self.singles[a][b] += d;
                self.singles[b][a] += d;
            }
        }

        fn options(&self) -> usize {
            self.groups[0].len() * leaving(self.kind).len()
        }

        fn choice(&self, index: usize) -> Choice {
            choice(self.kind, index)
        }

        /// Adds (`d = 1`) or removes (`d = -1`) the choice of extra player `e` in round `r`.
        fn apply(&mut self, r: usize, e: usize, c: Choice, d: i32) {
            let group = self.groups[r][c.group];
            let leave = leaving(self.kind)[c.option];
            for (i, &p) in group.iter().enumerate() {
                if leave.contains(&i) {
                    self.role[p] += d;
                } else {
                    self.met[e][p] += d;
                }
            }
        }

        /// Conflicts of choice `c` for extra player `e` in round `r` with all other choices; `own` is
        /// 1 if `c` is applied, 0 if not.
        fn conflicts(&self, r: usize, e: usize, c: Choice, own: i32) -> i32 {
            let group = self.groups[r][c.group];
            let leave = leaving(self.kind)[c.option];
            let mut conflicts = 0;
            for (i, &p) in group.iter().enumerate() {
                let count = if leave.contains(&i) { self.role[p] - (self.role_cap - 1) } else { self.met[e][p] };
                conflicts += (count - own).clamp(0, 1);
            }
            // two extra players in the same group would meet in every round
            for (other, o) in self.choices[r].iter().enumerate() {
                if other != e && o.group == c.group {
                    conflicts += 4;
                }
                // the two players of the single match must not have met
                if other != e && self.kind == Kind::Single {
                    let (a, b) = (self.leaver(r, c), self.leaver(r, *o));
                    if a != b && (self.met_before[a][b] || self.singles[a][b] - own > 0) {
                        conflicts += 1;
                    }
                }
            }
            conflicts
        }

        fn run(mut self, rng: &mut Rng, max_steps: usize) -> Option<Vec<Vec<Choice>>> {
            let rounds = self.groups.len();
            let options = self.options();
            if options == 0 {
                return None;
            }
            self.choices = vec![vec![Choice { group: 0, option: 0 }; self.extra]; rounds];
            for r in 0..rounds {
                for e in 0..self.extra {
                    let c = self.choice(rng.below(options));
                    self.choices[r][e] = c;
                    self.apply(r, e, c, 1);
                }
                self.apply_single(r, 1);
            }
            for _ in 0..max_steps {
                let conflicting: Vec<(usize, usize)> = (0..rounds)
                    .flat_map(|r| (0..self.extra).map(move |e| (r, e)))
                    .filter(|&(r, e)| self.conflicts(r, e, self.choices[r][e], 1) > 0)
                    .collect();
                if conflicting.is_empty() {
                    return Some(self.choices);
                }
                let (r, e) = conflicting[rng.below(conflicting.len())];
                let current = self.choices[r][e];
                self.apply(r, e, current, -1);
                self.apply_single(r, -1);
                let next = if rng.below(10) == 0 {
                    self.choice(rng.below(options))
                } else {
                    let scores: Vec<i32> = (0..options).map(|i| self.conflicts(r, e, self.choice(i), 0)).collect();
                    let best = *scores.iter().min().expect("there are options");
                    let ties: Vec<usize> = (0..options).filter(|&i| scores[i] == best).collect();
                    self.choice(ties[rng.below(ties.len())])
                };
                self.choices[r][e] = next;
                self.apply(r, e, next, 1);
                self.apply_single(r, 1);
            }
            None
        }
    }

    /// `met[a][b]`: whether players `a` and `b` meet in the groups.
    fn met_before(groups: &[Vec<[usize; 4]>], number_of_players: usize) -> Vec<Vec<bool>> {
        let mut met = vec![vec![false; number_of_players]; number_of_players];
        for group in groups.iter().flatten() {
            for &a in group {
                for &b in group {
                    met[a][b] = a != b;
                }
            }
        }
        met
    }

    /// Every pair of real players meets at most once, every round contains every slot once and
    /// nobody has a bye or a single match more than twice.
    fn assert_perfect(number_of_players: usize, layout: &[GroupKind], slots: &[Vec<usize>]) {
        let mut met = std::collections::HashSet::new();
        let mut roles = vec![0; number_of_players];
        for round in slots {
            let mut sorted = round.clone();
            sorted.sort_unstable();
            assert_eq!(sorted, (0..layout.len() * 4).collect::<Vec<_>>());
            for (gi, kind) in layout.iter().enumerate() {
                let g = &round[gi * 4..gi * 4 + 4];
                let real = kind.real_slots();
                assert!(g[..real].iter().all(|&p| p < number_of_players), "{g:?} {kind:?}");
                assert!(g[real..].iter().all(|&p| p >= number_of_players), "{g:?} {kind:?}");
                if matches!(kind, GroupKind::Bye { .. } | GroupKind::Single) {
                    g[..real].iter().for_each(|&p| roles[p] += 1);
                }
                if matches!(kind, GroupKind::Bye { .. }) {
                    continue;
                }
                for i in 0..real {
                    for j in (i + 1)..real {
                        assert!(met.insert((g[i].min(g[j]), g[i].max(g[j]))), "{number_of_players} players: {} and {} meet twice", g[i], g[j]);
                    }
                }
            }
        }
        assert!(roles.iter().all(|&r| r <= 2), "{number_of_players} players: {roles:?}");
    }

    /// The layouts of the number of players that have an insertion.
    fn layouts(number_of_players: usize) -> Vec<Vec<GroupKind>> {
        let mut layouts: Vec<Vec<GroupKind>> = Vec::new();
        for option in [DrawOption::AllInAction, DrawOption::ForceDoubleOnly, DrawOption::ValidCompositionsOnly] {
            let layout = group_layout(number_of_players, &Some(option));
            if kind_of(number_of_players, &layout).is_some() && !layouts.contains(&layout) {
                layouts.push(layout);
            }
        }
        layouts
    }

    #[test]
    fn precomputed_insertions_are_perfect() {
        for entry in INSERTIONS {
            let n = entry.players as usize;
            let layout = layouts(n).into_iter().find(|l| rotational::layout_code(l) == entry.layout).expect("layout of the entry");
            let (_, extra) = kind_of(n, &layout).expect("insertion layout");
            assert_eq!(entry.choices.len(), entry.rounds as usize * extra, "{n} players");
            let slots = construct(n, entry.rounds as usize, &layout).unwrap_or_else(|| panic!("{n} players"));
            assert_eq!(slots.len(), entry.rounds as usize);
            assert_perfect(n, &layout, &slots);
        }
    }

    /// Searches the insertions for 17 to 102 players with the budget `BUDGET` (steps of the local
    /// search) and writes the table entries to `OUT` (default `insertions.txt`). Only insertions
    /// with more rounds than the other constructions are kept. Run with
    /// `cargo test --release precompute_insertions -- --ignored`.
    #[test]
    #[ignore]
    fn precompute_insertions() {
        let budget: usize = std::env::var("BUDGET").map(|v| v.parse().unwrap()).unwrap_or(20_000_000);
        let mut jobs: Vec<(usize, Vec<GroupKind>)> = (17..=102).flat_map(|n| layouts(n).into_iter().map(move |l| (n, l))).collect();
        jobs.reverse();
        let jobs = Arc::new(Mutex::new(jobs));
        let results = Arc::new(Mutex::new(Vec::new()));
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        std::thread::scope(|scope| {
            for _ in 0..threads {
                let jobs = Arc::clone(&jobs);
                let results = Arc::clone(&results);
                scope.spawn(move || loop {
                    let Some((n, layout)) = jobs.lock().unwrap().pop() else { break };
                    let (kind, extra) = kind_of(n, &layout).expect("insertion layout");
                    let max = (n - 1) / 3;
                    let others = (1..=max)
                        .rev()
                        .find(|&r| {
                            known::construct(n, r, &layout).is_some()
                                || rotational::from_table(n, r, &layout).is_some()
                                || known::from_one_more(n, r, &layout).is_some()
                        })
                        .unwrap_or(0);
                    let base_max = (1..=max).rev().find(|&r| base_groups(n - extra, r).is_some()).unwrap_or(0);
                    let found = ((others + 1)..=base_max).rev().find_map(|rounds| {
                        let groups = base_groups(n - extra, rounds)?;
                        let choices = [1, 2].into_iter().find_map(|cap| Search::new(&groups, kind, extra, n, cap).run(&mut Rng(0x2545_F491_4F6C_DD1D), budget))?;
                        Some((rounds, choices))
                    });
                    let per_group = leaving(kind).len();
                    eprintln!("{n:>3} layout {:>2}: others {others}, base {base_max}, inserted {:?}", rotational::layout_code(&layout), found.as_ref().map(|f| f.0));
                    if let Some((rounds, choices)) = found {
                        let flat: Vec<usize> = choices.iter().flatten().map(|c| c.group * per_group + c.option).collect();
                        let line = format!("    Insertion {{ players: {n}, layout: {}, rounds: {rounds}, choices: &{flat:?} }},", rotational::layout_code(&layout));
                        results.lock().unwrap().push((n, rotational::layout_code(&layout), line));
                    }
                });
            }
        });
        let mut results = results.lock().unwrap().clone();
        results.sort();
        let out = std::env::var("OUT").unwrap_or_else(|_| "insertions.txt".into());
        std::fs::write(out, results.iter().map(|r| r.2.clone() + "\n").collect::<String>()).unwrap();
    }
}
