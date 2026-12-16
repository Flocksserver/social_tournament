//! Perfect schedules for small numbers of players found by a SAT solver.
//!
//! For some small numbers of players neither the constructions nor the local search find a
//! schedule in which nobody meets anybody twice with as many rounds as possible. These were
//! found offline with the SAT solver kissat: every player is in one group per round, every pair
//! of players meets at most once and nobody has a bye, a single match or a 3-player double more
//! often than needed.

use super::rotational;
use super::solver::GroupKind;

/// One schedule found by the SAT solver.
struct Solved {
    players: u8,
    /// `rotational::layout_code` of the layout
    layout: u8,
    rounds: u8,
    /// The players of every round, group after group in the order of the layout.
    players_by_group: &'static [u8],
}

const SOLVED: &[Solved] = &[
    // 22 players, single match: 6 of 7 rounds (the local search finds 5)
    Solved {
        players: 22,
        layout: 2,
        rounds: 6,
        players_by_group: &[
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21,
        0, 11, 12, 21, 1, 7, 13, 17, 2, 8, 15, 16, 3, 6, 10, 18, 4, 14, 19, 20, 5, 9,
        0, 10, 13, 19, 1, 5, 16, 20, 2, 6, 11, 14, 3, 7, 8, 21, 4, 9, 15, 18, 12, 17,
        0, 8, 18, 20, 1, 4, 10, 12, 2, 7, 9, 19, 3, 5, 14, 17, 6, 13, 16, 21, 11, 15,
        0, 6, 9, 17, 1, 14, 18, 21, 3, 4, 11, 16, 5, 8, 12, 19, 7, 10, 15, 20, 2, 13,
        0, 7, 14, 16, 1, 6, 15, 19, 2, 10, 17, 21, 3, 9, 12, 20, 5, 11, 13, 18, 4, 8,
        ],
    },
];

/// Slots of all rounds (`slots[round][group * 4 + position]`, partners in positions 0/1 and
/// 2/3) for the layout, if a schedule with at least this many rounds was found.
pub(crate) fn construct(number_of_players: usize, rounds: usize, layout: &[GroupKind]) -> Option<Vec<Vec<usize>>> {
    let code = rotational::layout_code(layout);
    let entry = SOLVED.iter().find(|s| s.players as usize == number_of_players && s.layout == code)?;
    if rounds == 0 || rounds > entry.rounds as usize {
        return None;
    }
    // in a 3-player double the player who plays alone has done so the fewest times
    let mut alone = vec![0usize; number_of_players];
    let slots = entry
        .players_by_group
        .chunks(number_of_players)
        .take(rounds)
        .map(|round| {
            let mut players = round.iter().map(|&p| p as usize);
            let mut dummies = number_of_players..;
            let mut slots = Vec::with_capacity(layout.len() * 4);
            for kind in layout {
                let mut group: Vec<usize> = players.by_ref().take(kind.real_slots()).collect();
                if *kind == GroupKind::ThreeDouble {
                    group.sort_by_key(|&p| (alone[p], p));
                    let solo = group.remove(0);
                    alone[solo] += 1;
                    group.push(solo);
                }
                group.extend(dummies.by_ref().take(4 - kind.real_slots()));
                slots.extend(group);
            }
            slots
        })
        .collect();
    Some(slots)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::double::DrawOption;
    use crate::double::solver::group_layout;
    use std::collections::HashSet;

    #[test]
    fn solved_schedules_are_perfect() {
        for entry in SOLVED {
            let n = entry.players as usize;
            assert_eq!(entry.players_by_group.len(), n * entry.rounds as usize, "{n} players");
            let layout = [DrawOption::AllInAction, DrawOption::ForceDoubleOnly]
                .into_iter()
                .map(|o| group_layout(n, &Some(o)))
                .find(|l| rotational::layout_code(l) == entry.layout)
                .expect("layout of the entry");
            let slots = construct(n, entry.rounds as usize, &layout).expect("schedule");
            let mut met = HashSet::new();
            for round in &slots {
                let mut sorted = round.clone();
                sorted.sort_unstable();
                assert_eq!(sorted, (0..layout.len() * 4).collect::<Vec<_>>(), "{n} players");
                for (gi, kind) in layout.iter().enumerate() {
                    let g = &round[gi * 4..gi * 4 + kind.real_slots()];
                    assert!(g.iter().all(|&p| p < n));
                    if matches!(kind, GroupKind::Bye { .. }) {
                        continue;
                    }
                    for (i, &a) in g.iter().enumerate() {
                        for &b in &g[i + 1..] {
                            assert!(met.insert((a.min(b), a.max(b))), "{n} players: {a} and {b} meet twice");
                        }
                    }
                }
            }
        }
    }
}
