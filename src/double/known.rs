//! Known perfect schedules that the constructions do not find.
//!
//! Every pair of players meets at most once. They are used for their number of players, and with
//! one player less (the missing player becomes the dummy of a 3-player double or of the byes).

use super::solver::GroupKind;

/// 32 players, 10 rounds, 8 groups of 4: the solution of the original social golfer problem
/// (8-4-10) by Alejandro Aguado (2004), as published on <https://www.metalevel.at/sgp/>.
const AGUADO_32_10: [[[u8; 4]; 8]; 10] = [
    [[0, 1, 2, 3], [4, 5, 22, 23], [6, 7, 20, 21], [8, 25, 26, 27], [9, 10, 11, 24], [12, 13, 15, 30], [14, 28, 29, 31], [16, 17, 18, 19]],
    [[0, 4, 8, 28], [1, 6, 18, 23], [2, 7, 17, 22], [3, 5, 26, 31], [9, 13, 14, 27], [10, 15, 19, 21], [11, 25, 29, 30], [12, 16, 20, 24]],
    [[0, 11, 14, 21], [1, 7, 10, 28], [2, 15, 20, 25], [3, 13, 22, 24], [4, 9, 18, 31], [5, 16, 27, 30], [6, 8, 19, 29], [12, 17, 23, 26]],
    [[0, 18, 24, 27], [1, 9, 19, 26], [2, 8, 11, 16], [3, 10, 17, 25], [4, 7, 12, 29], [5, 6, 14, 15], [13, 20, 23, 28], [21, 22, 30, 31]],
    [[0, 6, 13, 26], [1, 4, 11, 15], [2, 9, 21, 28], [3, 8, 14, 23], [5, 12, 18, 25], [7, 19, 24, 30], [10, 16, 22, 29], [17, 20, 27, 31]],
    [[0, 7, 25, 31], [1, 5, 24, 29], [2, 12, 14, 19], [3, 18, 28, 30], [4, 6, 10, 27], [8, 13, 17, 21], [9, 15, 16, 23], [11, 20, 22, 26]],
    [[0, 5, 19, 20], [1, 14, 22, 25], [2, 23, 27, 29], [3, 4, 16, 21], [6, 9, 17, 30], [7, 11, 13, 18], [8, 10, 12, 31], [15, 24, 26, 28]],
    [[0, 15, 17, 29], [1, 13, 16, 31], [2, 4, 26, 30], [3, 6, 11, 12], [5, 7, 8, 9], [10, 14, 18, 20], [19, 22, 27, 28], [21, 23, 24, 25]],
    [[0, 9, 12, 22], [1, 8, 20, 30], [2, 5, 10, 13], [3, 7, 15, 27], [4, 14, 17, 24], [6, 16, 25, 28], [11, 19, 23, 31], [18, 21, 26, 29]],
    [[0, 10, 23, 30], [1, 12, 21, 27], [2, 6, 24, 31], [3, 9, 20, 29], [4, 13, 19, 25], [5, 11, 17, 28], [7, 14, 16, 26], [8, 15, 18, 22]],
];

/// Slots of all rounds (`slots[round][group * 4 + position]`, partners in positions 0/1 and
/// 2/3) for the given layout, if a known schedule fits.
pub(crate) fn construct(number_of_players: usize, rounds: usize, layout: &[GroupKind]) -> Option<Vec<Vec<usize>>> {
    let slot_count = layout.len() * 4;
    if slot_count != 32 || rounds == 0 || rounds > AGUADO_32_10.len() {
        return None;
    }
    let dummies = slot_count - number_of_players;
    let special = layout.iter().filter(|k| **k != GroupKind::Full).count();
    // With one dummy (player 31) its group is the special group. With more dummies they would
    // have to share a group in every round, but in a perfect schedule they meet only once.
    if dummies > 1 || special != dummies || (special == 1 && layout.last().is_some_and(|k| *k == GroupKind::Full)) {
        return None;
    }
    let mut solo = vec![0usize; number_of_players];
    let slots = AGUADO_32_10[..rounds]
        .iter()
        .map(|round| {
            let mut full: Vec<[usize; 4]> = Vec::new();
            let mut with_dummy: Option<Vec<usize>> = None;
            for group in round {
                let group = group.map(usize::from);
                if group.iter().any(|&p| p >= number_of_players) {
                    with_dummy = Some(group.iter().copied().filter(|&p| p < number_of_players).collect());
                } else {
                    full.push(group);
                }
            }
            let mut slots: Vec<usize> = full.iter().flatten().copied().collect();
            if let Some(mut real) = with_dummy {
                // the player who plays alone (position 2) has played alone the fewest times
                real.sort_by_key(|&p| (solo[p], p));
                let alone = real.remove(0);
                solo[alone] += 1;
                slots.extend(real);
                slots.push(alone);
                slots.push(number_of_players);
            }
            slots
        })
        .collect();
    Some(slots)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn aguado_schedule_is_perfect() {
        let mut met = HashSet::new();
        for round in &AGUADO_32_10 {
            let mut players: Vec<u8> = round.iter().flatten().copied().collect();
            players.sort_unstable();
            assert_eq!(players, (0..32).collect::<Vec<u8>>());
            for group in round {
                for i in 0..4 {
                    for j in (i + 1)..4 {
                        assert!(met.insert((group[i].min(group[j]), group[i].max(group[j]))));
                    }
                }
            }
        }
        assert_eq!(met.len(), 480);
    }
}
