//! The matches as they are played and the quality of a drawn tournament.
//!
//! Placeholder players (for byes, single matches or doubles with three players) are left out,
//! so the matches are the ones that appear on the route cards and referee sheets.
use crate::double::DrawOption;
use crate::pdf::{has_sub_rounds, is_double_bye, is_dummy_double_player};
use crate::table::Table;
use crate::{Match, Round};

/// One match as it is played: round, table and the players of both sides, without placeholders.
/// A side has one player (single match) or two players (double).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedMatch {
    pub round_number: usize,
    /// The sub-round if a round is played in several sub-rounds because there are not enough
    /// tables, `None` if all rounds are played at once.
    pub sub_round: Option<usize>,
    pub table_number: usize,
    pub side_a: Vec<usize>,
    pub side_b: Vec<usize>,
}

/// Quality of a drawn tournament.
///
/// Two players meet if they play with or against each other. A repeated encounter is every
/// meeting of two players after their first one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statistics {
    /// All repeated encounters, 0 if nobody meets anybody twice.
    pub repeated_encounters: usize,
    /// Repeated encounters that no schedule can avoid: the meetings of all players beyond the
    /// number of different pairs of players (a lower bound).
    pub unavoidable_repeated_encounters: usize,
    /// Repeated partnerships in doubles, 0 if nobody plays with the same partner twice.
    pub repeated_partners: usize,
    /// Number of players with at least one repeated encounter.
    pub players_with_repeated_encounters: usize,
    /// The most repeated encounters of one player.
    pub most_repeated_encounters_of_a_player: usize,
    /// The fewest byes of one player (rounds without a match).
    pub fewest_byes: usize,
    /// The most byes of one player.
    pub most_byes: usize,
    /// If the rounds are played in sub-rounds: the fewest and the most matches of one player in
    /// the last sub-round of a round, when the others have finished already. `None` without
    /// sub-rounds or if the tables are not distributed.
    pub matches_in_last_sub_round: Option<(usize, usize)>,
}

/// The players of both sides of a match, without placeholders. `None` if nobody plays.
pub(crate) fn sides(number_of_players: usize, m: &Match, draw_option: &DrawOption) -> Option<(Vec<usize>, Vec<usize>)> {
    match m {
        Match::SingleMatch { a, b } => {
            if *a < number_of_players && *b < number_of_players {
                Some((vec![*a], vec![*b]))
            } else {
                None
            }
        }
        Match::DoubleMatch { double_a, double_b } => {
            if is_double_bye(number_of_players, m, draw_option) {
                return None;
            }
            let real = |pair: &(usize, usize)| -> Vec<usize> {
                [pair.0, pair.1].into_iter().filter(|p| !is_dummy_double_player(*p, number_of_players)).collect()
            };
            let (a, b) = (real(double_a), real(double_b));
            match (a.len(), b.len()) {
                (0, 2) => Some((vec![b[0]], vec![b[1]])),
                (2, 0) => Some((vec![a[0]], vec![a[1]])),
                (0, _) | (_, 0) => None,
                _ => Some((a, b)),
            }
        }
    }
}

/// All played matches, ordered by round, sub-round and table.
pub(crate) fn planned_matches(rounds: &[Round], tables: &[Vec<Table>], number_of_players: usize, draw_option: &DrawOption) -> Vec<PlannedMatch> {
    let sub_rounds = has_sub_rounds(tables);
    let mut matches: Vec<PlannedMatch> = rounds.iter().flat_map(|r| {
        r.matches.iter().enumerate().filter_map(move |(position, m)| {
            let (side_a, side_b) = sides(number_of_players, m, draw_option)?;
            let table = &tables[r.round_number][position];
            Some(PlannedMatch {
                round_number: r.round_number,
                sub_round: if sub_rounds { Some(table.occupied_number) } else { None },
                table_number: table.table_number,
                side_a,
                side_b,
            })
        })
    }).collect();
    matches.sort_by_key(|m| (m.round_number, m.sub_round, m.table_number));
    matches
}

/// The players without a match, for every round.
pub(crate) fn byes(rounds: &[Round], number_of_players: usize, draw_option: &DrawOption) -> Vec<Vec<usize>> {
    rounds.iter().map(|r| {
        let mut playing = vec![false; number_of_players];
        for m in &r.matches {
            if let Some((a, b)) = sides(number_of_players, m, draw_option) {
                a.iter().chain(b.iter()).for_each(|&p| playing[p] = true);
            }
        }
        (0..number_of_players).filter(|&p| !playing[p]).collect()
    }).collect()
}

pub(crate) fn statistics(rounds: &[Round], tables: Option<&[Vec<Table>]>, number_of_players: usize, draw_option: &DrawOption) -> Statistics {
    let n = number_of_players;
    let mut met = vec![0usize; n * n];
    let mut partners = vec![0usize; n * n];
    for r in rounds {
        for m in &r.matches {
            let Some((a, b)) = sides(n, m, draw_option) else { continue };
            let players: Vec<usize> = a.iter().chain(b.iter()).copied().collect();
            for i in 0..players.len() {
                for j in (i + 1)..players.len() {
                    met[players[i] * n + players[j]] += 1;
                    met[players[j] * n + players[i]] += 1;
                }
            }
            for side in [&a, &b] {
                if side.len() == 2 {
                    partners[side[0] * n + side[1]] += 1;
                }
            }
        }
    }
    let repeated = |counts: &[usize], p: usize| -> usize { counts[p * n..(p + 1) * n].iter().map(|c| c.saturating_sub(1)).sum() };
    let per_player: Vec<usize> = (0..n).map(|p| repeated(&met, p)).collect();
    let meetings: usize = met.iter().sum::<usize>() / 2;
    let pairs = n * n.saturating_sub(1) / 2;
    let byes_per_player: Vec<usize> = {
        let mut count = vec![0; n];
        byes(rounds, n, draw_option).iter().flatten().for_each(|&p| count[p] += 1);
        count
    };
    let matches_in_last_sub_round = tables.filter(|tables| has_sub_rounds(tables)).map(|tables| {
        let mut count = vec![0; n];
        for m in planned_matches(rounds, tables, n, draw_option) {
            let last = tables[m.round_number].iter().map(|t| t.occupied_number).max();
            if m.sub_round == last {
                m.side_a.iter().chain(&m.side_b).for_each(|&p| count[p] += 1);
            }
        }
        (count.iter().copied().min().unwrap_or(0), count.iter().copied().max().unwrap_or(0))
    });
    Statistics {
        matches_in_last_sub_round,
        repeated_encounters: per_player.iter().sum::<usize>() / 2,
        unavoidable_repeated_encounters: meetings.saturating_sub(pairs),
        repeated_partners: partners.iter().map(|c| c.saturating_sub(1)).sum(),
        players_with_repeated_encounters: per_player.iter().filter(|&&r| r > 0).count(),
        most_repeated_encounters_of_a_player: per_player.iter().copied().max().unwrap_or(0),
        fewest_byes: byes_per_player.iter().copied().min().unwrap_or(0),
        most_byes: byes_per_player.iter().copied().max().unwrap_or(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Match::{DoubleMatch, SingleMatch};

    #[test]
    fn placeholders_are_left_out() {
        // 6 players: ids 6 and 7 are placeholders
        let all_in = DrawOption::AllInAction;
        assert_eq!(sides(6, &DoubleMatch { double_a: (0, 1), double_b: (2, 3) }, &all_in), Some((vec![0, 1], vec![2, 3])));
        // the two remaining players play a single match
        assert_eq!(sides(6, &DoubleMatch { double_a: (4, 5), double_b: (6, 7) }, &all_in), Some((vec![4], vec![5])));
        assert_eq!(sides(6, &DoubleMatch { double_a: (4, 6), double_b: (5, 7) }, &all_in), Some((vec![4], vec![5])));
        assert_eq!(sides(6, &DoubleMatch { double_a: (4, 5), double_b: (6, 7) }, &DrawOption::ForceDoubleOnly), None);
        // 7 players: a double with three players
        assert_eq!(sides(7, &DoubleMatch { double_a: (4, 5), double_b: (6, 7) }, &all_in), Some((vec![4, 5], vec![6])));
        assert_eq!(sides(7, &DoubleMatch { double_a: (4, 5), double_b: (6, 7) }, &DrawOption::ValidCompositionsOnly), None);
        // singles: a match against the placeholder is a bye
        assert_eq!(sides(5, &SingleMatch { a: 1, b: 5 }, &all_in), None);
    }

    #[test]
    fn matches_are_ordered_by_round_and_table() {
        let rounds = vec![Round { round_number: 0, matches: vec![SingleMatch { a: 0, b: 1 }, SingleMatch { a: 2, b: 3 }, SingleMatch { a: 4, b: 5 }] }];
        let tables = vec![vec![
            Table { table_number: 0, occupied_number: 0 },
            Table { table_number: 1, occupied_number: 0 },
            Table { table_number: 0, occupied_number: 1 },
        ]];
        let matches = planned_matches(&rounds, &tables, 6, &DrawOption::AllInAction);
        assert_eq!(matches.len(), 3);
        assert_eq!(matches[2], PlannedMatch { round_number: 0, sub_round: Some(1), table_number: 0, side_a: vec![4], side_b: vec![5] });
    }

    #[test]
    fn statistics_count_repetitions_and_byes() {
        // 5 players in singles, player 5 is the placeholder
        let rounds = vec![
            Round { round_number: 0, matches: vec![SingleMatch { a: 0, b: 1 }, SingleMatch { a: 2, b: 3 }, SingleMatch { a: 4, b: 5 }] },
            Round { round_number: 1, matches: vec![SingleMatch { a: 0, b: 1 }, SingleMatch { a: 2, b: 4 }, SingleMatch { a: 3, b: 5 }] },
        ];
        let s = statistics(&rounds, None, 5, &DrawOption::AllInAction);
        assert_eq!(s.repeated_encounters, 1);
        assert_eq!(s.unavoidable_repeated_encounters, 0);
        assert_eq!(s.repeated_partners, 0);
        assert_eq!(s.players_with_repeated_encounters, 2);
        assert_eq!(s.most_repeated_encounters_of_a_player, 1);
        assert_eq!((s.fewest_byes, s.most_byes), (0, 1));
        assert_eq!(byes(&rounds, 5, &DrawOption::AllInAction), vec![vec![4], vec![3]]);

        // doubles: the same partners twice
        let rounds = vec![
            Round { round_number: 0, matches: vec![DoubleMatch { double_a: (0, 1), double_b: (2, 3) }] },
            Round { round_number: 1, matches: vec![DoubleMatch { double_a: (0, 1), double_b: (2, 3) }] },
        ];
        let s = statistics(&rounds, None, 4, &DrawOption::AllInAction);
        assert_eq!(s.repeated_encounters, 6);
        // 12 meetings, but only 6 pairs
        assert_eq!(s.unavoidable_repeated_encounters, 6);
        assert_eq!(s.repeated_partners, 2);
        assert_eq!(s.most_repeated_encounters_of_a_player, 3);
    }
}
