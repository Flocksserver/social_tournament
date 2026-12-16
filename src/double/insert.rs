//! Perfect schedules for `4m + 1` and `4m + 2` players from a perfect schedule of `4m` players.
//!
//! The extra players are inserted into the rounds of the smaller schedule:
//!
//! * byes for one player (`4m + 1`): in every round the extra player takes the place of one
//!   player of a group, who has the bye,
//! * byes for two players (`4m + 2`): the same with two extra players in two different groups,
//! * a single match and a 3-player double (`4m + 1`): one group is split, two of its players play
//!   the single match, the other two play the 3-player double with the extra player.
//!
//! Players of a group of the smaller schedule meet only there, so nobody meets anybody twice if
//! every extra player meets different players in every round. Byes, single matches and playing
//! alone in the 3-player double go to different players. A small local search (min-conflicts)
//! chooses the groups and players.

use super::known;
use super::rotational;
use super::solver::{GroupKind, Rng};

/// Steps of the local search before it gives up. With two extra players and every role at most
/// once no solution was found even with many more steps, so that search is kept short.
fn max_steps(extra: usize, role_cap: i32) -> usize {
    if extra == 1 && role_cap == 1 { 1_000_000 } else { 200_000 }
}
const SEED: u64 = 0x2545_F491_4F6C_DD1D;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    /// The extra players replace one player each, who has a bye.
    Byes,
    /// One group is split into a single match and a 3-player double with the extra player.
    SingleAndThree,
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
        _ => None,
    }
}

/// Slots of all rounds (`slots[round][group * 4 + position]`, partners in positions 0/1 and
/// 2/3) for the layout, if the smaller schedule exists and the extra players fit into it.
pub(crate) fn construct(number_of_players: usize, rounds: usize, layout: &[GroupKind]) -> Option<Vec<Vec<usize>>> {
    let (kind, extra) = kind_of(number_of_players, layout)?;
    let base_players = number_of_players - extra;
    if rounds == 0 || base_players < 8 {
        return None;
    }
    let full = vec![GroupKind::Full; base_players / 4];
    let base = known::construct(base_players, rounds, &full).or_else(|| rotational::from_table(base_players, rounds, &full))?;
    let groups: Vec<Vec<[usize; 4]>> = base.iter().map(|round| round.chunks(4).map(|g| [g[0], g[1], g[2], g[3]]).collect()).collect();
    // first every player gets the bye or single match at most once, else at most twice: the
    // solver compares the result with the local search, which repeats encounters instead
    let choices = [1, 2].into_iter().find_map(|role_cap| Search::new(&groups, kind, extra, number_of_players, role_cap).run(&mut Rng(SEED)))?;
    Some(build(&groups, kind, &choices, base_players, number_of_players))
}

/// An option of an extra player in one round: the group and the player(s) of the group who leave
/// it (the one with the bye, or the two of the single match).
#[derive(Clone, Copy)]
struct Choice {
    group: usize,
    /// index into `options(kind)` of the group
    option: usize,
}

/// Positions in a group that leave it, by kind.
fn leaving(kind: Kind) -> &'static [&'static [usize]] {
    match kind {
        Kind::Byes => &[&[0], &[1], &[2], &[3]],
        Kind::SingleAndThree => &[&[0, 1], &[0, 2], &[0, 3], &[1, 2], &[1, 3], &[2, 3]],
    }
}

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
        }
    }

    fn options(&self) -> usize {
        self.groups[0].len() * leaving(self.kind).len()
    }

    fn choice(&self, index: usize) -> Choice {
        let per_group = leaving(self.kind).len();
        Choice { group: index / per_group, option: index % per_group }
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
        }
        conflicts
    }

    fn run(mut self, rng: &mut Rng) -> Option<Vec<Vec<Choice>>> {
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
        }
        for _ in 0..max_steps(self.extra, self.role_cap) {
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
        }
        None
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
                    Kind::Byes => {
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
            if kind == Kind::Byes {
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
    use crate::double::solver::group_layout;

    /// Every pair of real players meets at most once and every round contains every slot once.
    fn assert_perfect(number_of_players: usize, layout: &[GroupKind], slots: &[Vec<usize>]) {
        let mut met = std::collections::HashSet::new();
        for round in slots {
            let mut sorted = round.clone();
            sorted.sort_unstable();
            assert_eq!(sorted, (0..layout.len() * 4).collect::<Vec<_>>());
            for (gi, kind) in layout.iter().enumerate() {
                let g = &round[gi * 4..gi * 4 + 4];
                let real = kind.real_slots();
                assert!(g[..real].iter().all(|&p| p < number_of_players), "{g:?} {kind:?}");
                assert!(g[real..].iter().all(|&p| p >= number_of_players), "{g:?} {kind:?}");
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
    }

    #[test]
    fn extra_players_meet_nobody_twice() {
        for (n, rounds, option) in [
            (41, 13, DrawOption::ForceDoubleOnly),
            (41, 13, DrawOption::AllInAction),
            (54, 17, DrawOption::ForceDoubleOnly),
            (57, 18, DrawOption::AllInAction),
        ] {
            let layout = group_layout(n, &Some(option));
            let slots = construct(n, rounds, &layout).unwrap_or_else(|| panic!("{n} players, {rounds} rounds"));
            assert_eq!(slots.len(), rounds);
            assert_perfect(n, &layout, &slots);
        }
    }
}
