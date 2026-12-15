use crate::{Match, Round};
use std::collections::HashMap;

/// Distribution options take effect only if the number of tables is not sufficient to play the
/// matches in one round.
/// If no option is provided [DistributionOption::FillUp] is the default one.
#[derive(PartialEq, Clone, Debug)]
pub enum DistributionOption {
    /// [DistributionOption::FillUp] distribute as many matches as possible in the first subround
    /// This means, that all available tables are used.
    /// This is the default option.
    FillUp,
    /// [DistributionOption::Evenly] ensures that the number of tables used in the
    /// sub-rounds are balanced. However, the number of sub-rounds to be played remains the same
    /// compared to [DistributionOption::FillUp].
    Evenly,
}


#[derive(Debug, Clone)]
pub struct Table {
    /// A table has a numerical value to identify it in the gym or room.
    pub table_number: usize,
    /// If there are more games than tables, a round must be played in several sub-rounds.
    /// Therefore, a table can be occupied in sub-rounds 0, 1, ...
    pub occupied_number: usize,
}

/// Interface to distribute the tables for the tournament.
///
/// Provides an interface to pass the drawn tournament [Round] and the number of your
/// `available_tables`.
/// Sometimes you may have more tables, but not enough space. Specify how
/// many [Table] you can provide for the tournament in your room or gym. The algorithm ensures
/// that enough sub-rounds are formed. You can specify the forming method by providing the
/// [DistributionOption]. Depending on the option you choose, can have as many matches as possible
/// in a sub-round or mainly even matches in each sub-round.
///
/// `players` gives the players of a match, or `None` if it is not played (a bye). Byes get no
/// table of their own. If a round is played in sub-rounds, the players who have played late
/// most often so far play first, so that everybody waits about equally often.
pub(crate) fn distribute_tables(
    tournament: &[Round],
    available_tables: usize,
    distribution_option: Option<DistributionOption>,
    players: impl Fn(&Match) -> Option<Vec<usize>>,
) -> Vec<Vec<Table>> {
    let option = distribution_option.unwrap_or(DistributionOption::FillUp);
    // sum of the sub-rounds a player has played in so far
    let mut waited: HashMap<usize, i64> = HashMap::new();
    tournament.iter().map(|round| {
        let played: Vec<(usize, Vec<usize>)> = round.matches.iter().enumerate()
            .filter_map(|(i, m)| players(m).map(|p| (i, p)))
            .collect();
        let capacities = sub_round_capacities(played.len(), available_tables, &option);
        let sub_rounds = assign_sub_rounds(&played, &capacities, &waited);
        let mut tables = vec![Table { table_number: 0, occupied_number: 0 }; round.matches.len()];
        let mut next_table = vec![0; capacities.len()];
        for ((position, match_players), &sub_round) in played.iter().zip(&sub_rounds) {
            tables[*position] = Table { table_number: next_table[sub_round], occupied_number: sub_round };
            next_table[sub_round] += 1;
            for p in match_players {
                *waited.entry(*p).or_default() += sub_round as i64;
            }
        }
        tables
    }).collect()
}

/// Number of matches in each sub-round.
fn sub_round_capacities(matches: usize, available_tables: usize, option: &DistributionOption) -> Vec<usize> {
    if matches == 0 {
        return vec![];
    }
    let sub_rounds = matches.div_ceil(available_tables);
    let per_sub_round = match option {
        DistributionOption::FillUp => available_tables,
        DistributionOption::Evenly => matches.div_ceil(sub_rounds),
    };
    (0..sub_rounds).map(|k| per_sub_round.min(matches - k * per_sub_round)).collect()
}

/// The sub-round of every match: those whose players have waited most play first, then pairs
/// of matches are swapped as long as the waiting gets more even (smaller sum of squares).
fn assign_sub_rounds(played: &[(usize, Vec<usize>)], capacities: &[usize], waited: &HashMap<usize, i64>) -> Vec<usize> {
    let waited_of = |p: &usize| waited.get(p).copied().unwrap_or(0);
    let mut order: Vec<usize> = (0..played.len()).collect();
    order.sort_by_key(|&m| (std::cmp::Reverse(played[m].1.iter().map(waited_of).sum::<i64>()), m));
    let mut sub_round = vec![0; played.len()];
    let mut slots = capacities.iter().enumerate().flat_map(|(k, &c)| std::iter::repeat_n(k, c));
    for &m in &order {
        sub_round[m] = slots.next().expect("a slot for every match");
    }
    // change of the sum of squares if the players of match m play in sub-round k instead
    let cost = |m: usize, k: usize| -> i64 {
        played[m].1.iter().map(|p| {
            let w = waited_of(p) + k as i64;
            w * w
        }).sum()
    };
    let mut improved = true;
    while improved {
        improved = false;
        for a in 0..played.len() {
            for b in (a + 1)..played.len() {
                let (ka, kb) = (sub_round[a], sub_round[b]);
                if ka != kb && cost(a, kb) + cost(b, ka) < cost(a, ka) + cost(b, kb) {
                    sub_round.swap(a, b);
                    improved = true;
                }
            }
        }
    }
    sub_round
}

#[cfg(test)]
mod tests {
    use crate::table::{distribute_tables, DistributionOption};
    use crate::Match::{DoubleMatch, SingleMatch};
    use crate::{Match, Round};

    fn all_players(m: &Match) -> Option<Vec<usize>> {
        Some(match m {
            SingleMatch { a, b } => vec![*a, *b],
            DoubleMatch { double_a, double_b } => vec![double_a.0, double_a.1, double_b.0, double_b.1],
        })
    }

    /// Every round has the same number of matches in each sub-round, and the tables of a
    /// sub-round are numbered from 0 without gaps.
    fn assert_valid_sub_rounds(tables: &[Vec<crate::table::Table>]) {
        let sizes = |round: &Vec<crate::table::Table>| {
            let mut sizes = vec![0; round.iter().map(|t| t.occupied_number + 1).max().unwrap_or(0)];
            round.iter().for_each(|t| sizes[t.occupied_number] += 1);
            sizes
        };
        for round in tables {
            assert_eq!(sizes(round), sizes(&tables[0]));
            for (sub_round, &size) in sizes(round).iter().enumerate() {
                let mut numbers: Vec<usize> = round.iter().filter(|t| t.occupied_number == sub_round).map(|t| t.table_number).collect();
                numbers.sort_unstable();
                assert_eq!(numbers, (0..size).collect::<Vec<_>>());
            }
        }
    }

    fn get_double_data() -> Vec<Round> {
        vec![
            Round {
                round_number: 0,
                matches: vec![
                    DoubleMatch { double_a: (2, 37), double_b: (1, 38) },
                    DoubleMatch { double_a: (3, 36), double_b: (4, 35) },
                    DoubleMatch { double_a: (5, 34), double_b: (6, 33) },
                    DoubleMatch { double_a: (7, 32), double_b: (8, 31) },
                    DoubleMatch { double_a: (9, 30), double_b: (10, 29) },
                    DoubleMatch { double_a: (11, 28), double_b: (12, 27) },
                    DoubleMatch { double_a: (13, 26), double_b: (14, 25) },
                    DoubleMatch { double_a: (15, 24), double_b: (16, 23) },
                    DoubleMatch { double_a: (17, 22), double_b: (18, 21) },
                ],
            },
            Round {
                round_number: 1,
                matches: vec![
                    DoubleMatch { double_a: (20, 21), double_b: (2, 0) },
                    DoubleMatch { double_a: (3, 38), double_b: (7, 34) },
                    DoubleMatch { double_a: (4, 37), double_b: (6, 35) },
                    DoubleMatch { double_a: (5, 36), double_b: (9, 32) },
                    DoubleMatch { double_a: (8, 33), double_b: (10, 31) },
                    DoubleMatch { double_a: (11, 30), double_b: (15, 26) },
                    DoubleMatch { double_a: (12, 29), double_b: (14, 27) },
                    DoubleMatch { double_a: (13, 28), double_b: (17, 24) },
                    DoubleMatch { double_a: (16, 25), double_b: (18, 23) },
                ],
            },
        ]
    }

    fn get_single_data() -> Vec<Round> {
        vec![
            Round {
                round_number: 0,
                matches: vec![
                    SingleMatch { a: 2, b: 37 },
                    SingleMatch { a: 3, b: 36 },
                    SingleMatch { a: 5, b: 34 },
                    SingleMatch { a: 7, b: 32 },
                    SingleMatch { a: 9, b: 30 },
                    SingleMatch { a: 11, b: 28 },
                    SingleMatch { a: 13, b: 26 },
                    SingleMatch { a: 15, b: 24 },
                    SingleMatch { a: 17, b: 22 },
                ],
            },
            Round {
                round_number: 1,
                matches: vec![
                    SingleMatch { a: 20, b: 21 },
                    SingleMatch { a: 3, b: 38 },
                    SingleMatch { a: 4, b: 37 },
                    SingleMatch { a: 5, b: 36 },
                    SingleMatch { a: 8, b: 33 },
                    SingleMatch { a: 11, b: 30 },
                    SingleMatch { a: 12, b: 29 },
                    SingleMatch { a: 13, b: 28 },
                    SingleMatch { a: 16, b: 25 },
                ],
            },
        ]
    }

    #[test]
    fn distribute_double_enough_tables() {
        let data = get_double_data();
        let tables = distribute_tables(&data, 9, None, all_players);
        assert_eq!(tables.len(), data.len());
        assert_eq!(tables.first().unwrap().len(), data.first().unwrap().matches.len());
        tables.iter().for_each(|t_round| {
            t_round.iter().for_each(|t| assert_eq!(t.occupied_number, 0));
        });
    }

    #[test]
    fn distribute_double_not_enough_tables_none_option() {
        let data = get_double_data();
        let tables = distribute_tables(&data, 3, None, all_players);
        assert_eq!(tables.len(), data.len());
        assert_eq!(tables.first().unwrap().len(), data.first().unwrap().matches.len());
        // the first round in the order of the matches, the others by waiting
        assert_valid_sub_rounds(&tables);
        tables[..1].iter().for_each(|t_round| {
            for t in t_round.iter().enumerate() {
                match t.0 {
                    0 => assert_eq!(t.1.occupied_number, 0),
                    1 => assert_eq!(t.1.occupied_number, 0),
                    2 => assert_eq!(t.1.occupied_number, 0),
                    3 => assert_eq!(t.1.occupied_number, 1),
                    4 => assert_eq!(t.1.occupied_number, 1),
                    5 => assert_eq!(t.1.occupied_number, 1),
                    6 => assert_eq!(t.1.occupied_number, 2),
                    7 => assert_eq!(t.1.occupied_number, 2),
                    8 => assert_eq!(t.1.occupied_number, 2),
                    _ => {}
                }
            }
        });
    }

    #[test]
    fn distribute_double_not_enough_tables_fill_up_option() {
        let data = get_double_data();
        let tables = distribute_tables(&data, 4, Some(DistributionOption::FillUp), all_players);
        assert_eq!(tables.len(), data.len());
        assert_eq!(tables.first().unwrap().len(), data.first().unwrap().matches.len());
        // the first round in the order of the matches, the others by waiting
        assert_valid_sub_rounds(&tables);
        tables[..1].iter().for_each(|t_round| {
            for t in t_round.iter().enumerate() {
                match t.0 {
                    0 => assert_eq!(t.1.occupied_number, 0),
                    1 => assert_eq!(t.1.occupied_number, 0),
                    2 => assert_eq!(t.1.occupied_number, 0),
                    3 => assert_eq!(t.1.occupied_number, 0),
                    4 => assert_eq!(t.1.occupied_number, 1),
                    5 => assert_eq!(t.1.occupied_number, 1),
                    6 => assert_eq!(t.1.occupied_number, 1),
                    7 => assert_eq!(t.1.occupied_number, 1),
                    8 => assert_eq!(t.1.occupied_number, 2),
                    _ => {}
                }
            }
        });
    }

    #[test]
    fn distribute_double_not_enough_tables_evenly_option() {
        let data = get_double_data();
        let tables = distribute_tables(&data, 4, Some(DistributionOption::Evenly), all_players);
        assert_eq!(tables.len(), data.len());
        assert_eq!(tables.first().unwrap().len(), data.first().unwrap().matches.len());
        // the first round in the order of the matches, the others by waiting
        assert_valid_sub_rounds(&tables);
        tables[..1].iter().for_each(|t_round| {
            for t in t_round.iter().enumerate() {
                match t.0 {
                    0 => assert_eq!(t.1.occupied_number, 0),
                    1 => assert_eq!(t.1.occupied_number, 0),
                    2 => assert_eq!(t.1.occupied_number, 0),
                    3 => assert_eq!(t.1.occupied_number, 1),
                    4 => assert_eq!(t.1.occupied_number, 1),
                    5 => assert_eq!(t.1.occupied_number, 1),
                    6 => assert_eq!(t.1.occupied_number, 2),
                    7 => assert_eq!(t.1.occupied_number, 2),
                    8 => assert_eq!(t.1.occupied_number, 2),
                    _ => {}
                }
            }
        });
    }

    #[test]
    fn distribute_double_not_enough_tables_evenly_option_uneven() {
        let data = get_double_data();
        let tables = distribute_tables(&data, 6, Some(DistributionOption::Evenly), all_players);
        assert_eq!(tables.len(), data.len());
        assert_eq!(tables.first().unwrap().len(), data.first().unwrap().matches.len());
        // the first round in the order of the matches, the others by waiting
        assert_valid_sub_rounds(&tables);
        tables[..1].iter().for_each(|t_round| {
            for t in t_round.iter().enumerate() {
                match t.0 {
                    0 => assert_eq!(t.1.occupied_number, 0),
                    1 => assert_eq!(t.1.occupied_number, 0),
                    2 => assert_eq!(t.1.occupied_number, 0),
                    3 => assert_eq!(t.1.occupied_number, 0),
                    4 => assert_eq!(t.1.occupied_number, 0),
                    5 => assert_eq!(t.1.occupied_number, 1),
                    6 => assert_eq!(t.1.occupied_number, 1),
                    7 => assert_eq!(t.1.occupied_number, 1),
                    8 => assert_eq!(t.1.occupied_number, 1),
                    _ => {}
                }
            }
        });
    }


    #[test]
    fn distribute_single_enough_tables() {
        let data = get_single_data();
        let tables = distribute_tables(&data, 9, None, all_players);
        assert_eq!(tables.len(), data.len());
        assert_eq!(tables.first().unwrap().len(), data.first().unwrap().matches.len());
        tables.iter().for_each(|t_round| {
            t_round.iter().for_each(|t| assert_eq!(t.occupied_number, 0));
        });
    }

    #[test]
    fn distribute_single_not_enough_tables_none_option() {
        let data = get_single_data();
        let tables = distribute_tables(&data, 3, None, all_players);
        assert_eq!(tables.len(), data.len());
        assert_eq!(tables.first().unwrap().len(), data.first().unwrap().matches.len());
        // the first round in the order of the matches, the others by waiting
        assert_valid_sub_rounds(&tables);
        tables[..1].iter().for_each(|t_round| {
            for t in t_round.iter().enumerate() {
                match t.0 {
                    0 => assert_eq!(t.1.occupied_number, 0),
                    1 => assert_eq!(t.1.occupied_number, 0),
                    2 => assert_eq!(t.1.occupied_number, 0),
                    3 => assert_eq!(t.1.occupied_number, 1),
                    4 => assert_eq!(t.1.occupied_number, 1),
                    5 => assert_eq!(t.1.occupied_number, 1),
                    6 => assert_eq!(t.1.occupied_number, 2),
                    7 => assert_eq!(t.1.occupied_number, 2),
                    8 => assert_eq!(t.1.occupied_number, 2),
                    _ => {}
                }
            }
        });
    }

    #[test]
    fn distribute_single_not_enough_tables_fill_up_option() {
        let data = get_single_data();
        let tables = distribute_tables(&data, 4, Some(DistributionOption::FillUp), all_players);
        assert_eq!(tables.len(), data.len());
        assert_eq!(tables.first().unwrap().len(), data.first().unwrap().matches.len());
        // the first round in the order of the matches, the others by waiting
        assert_valid_sub_rounds(&tables);
        tables[..1].iter().for_each(|t_round| {
            for t in t_round.iter().enumerate() {
                match t.0 {
                    0 => assert_eq!(t.1.occupied_number, 0),
                    1 => assert_eq!(t.1.occupied_number, 0),
                    2 => assert_eq!(t.1.occupied_number, 0),
                    3 => assert_eq!(t.1.occupied_number, 0),
                    4 => assert_eq!(t.1.occupied_number, 1),
                    5 => assert_eq!(t.1.occupied_number, 1),
                    6 => assert_eq!(t.1.occupied_number, 1),
                    7 => assert_eq!(t.1.occupied_number, 1),
                    8 => assert_eq!(t.1.occupied_number, 2),
                    _ => {}
                }
            }
        });
    }

    #[test]
    fn distribute_single_not_enough_tables_evenly_option() {
        let data = get_single_data();
        let tables = distribute_tables(&data, 4, Some(DistributionOption::Evenly), all_players);
        assert_eq!(tables.len(), data.len());
        assert_eq!(tables.first().unwrap().len(), data.first().unwrap().matches.len());
        // the first round in the order of the matches, the others by waiting
        assert_valid_sub_rounds(&tables);
        tables[..1].iter().for_each(|t_round| {
            for t in t_round.iter().enumerate() {
                match t.0 {
                    0 => assert_eq!(t.1.occupied_number, 0),
                    1 => assert_eq!(t.1.occupied_number, 0),
                    2 => assert_eq!(t.1.occupied_number, 0),
                    3 => assert_eq!(t.1.occupied_number, 1),
                    4 => assert_eq!(t.1.occupied_number, 1),
                    5 => assert_eq!(t.1.occupied_number, 1),
                    6 => assert_eq!(t.1.occupied_number, 2),
                    7 => assert_eq!(t.1.occupied_number, 2),
                    8 => assert_eq!(t.1.occupied_number, 2),
                    _ => {}
                }
            }
        });
    }

    #[test]
    fn distribute_single_not_enough_tables_evenly_option_uneven() {
        let data = get_single_data();
        let tables = distribute_tables(&data, 6, Some(DistributionOption::Evenly), all_players);
        assert_eq!(tables.len(), data.len());
        assert_eq!(tables.first().unwrap().len(), data.first().unwrap().matches.len());
        // the first round in the order of the matches, the others by waiting
        assert_valid_sub_rounds(&tables);
        tables[..1].iter().for_each(|t_round| {
            for t in t_round.iter().enumerate() {
                match t.0 {
                    0 => assert_eq!(t.1.occupied_number, 0),
                    1 => assert_eq!(t.1.occupied_number, 0),
                    2 => assert_eq!(t.1.occupied_number, 0),
                    3 => assert_eq!(t.1.occupied_number, 0),
                    4 => assert_eq!(t.1.occupied_number, 0),
                    5 => assert_eq!(t.1.occupied_number, 1),
                    6 => assert_eq!(t.1.occupied_number, 1),
                    7 => assert_eq!(t.1.occupied_number, 1),
                    8 => assert_eq!(t.1.occupied_number, 1),
                    _ => {}
                }
            }
        });
    }

    #[test]
    fn evenly_keeps_the_number_of_sub_rounds() {
        let round = |n: usize| Round { round_number: 0, matches: (0..n).map(|i| SingleMatch { a: 2 * i, b: 2 * i + 1 }).collect() };
        let sub_rounds = |tables: &Vec<Vec<crate::table::Table>>| tables[0].iter().map(|t| t.occupied_number).max().unwrap() + 1;
        let per_sub_round = |tables: &Vec<Vec<crate::table::Table>>| {
            let mut count = vec![0; sub_rounds(tables)];
            tables[0].iter().for_each(|t| count[t.occupied_number] += 1);
            count
        };
        // 8 matches on 4 tables: two full sub-rounds with both options
        let fill_up = distribute_tables(&[round(8)], 4, Some(DistributionOption::FillUp), all_players);
        let evenly = distribute_tables(&[round(8)], 4, Some(DistributionOption::Evenly), all_players);
        assert_eq!(per_sub_round(&fill_up), vec![4, 4]);
        assert_eq!(per_sub_round(&evenly), vec![4, 4]);
        // 10 matches on 8 tables: 8 + 2 or 5 + 5
        assert_eq!(per_sub_round(&distribute_tables(&[round(10)], 8, Some(DistributionOption::FillUp), all_players)), vec![8, 2]);
        assert_eq!(per_sub_round(&distribute_tables(&[round(10)], 8, Some(DistributionOption::Evenly), all_players)), vec![5, 5]);
    }

    #[test]
    fn players_who_waited_play_first() {
        // the same 3 matches in every round on 2 tables: the waiting moves around
        let round = |r: usize| Round { round_number: r, matches: (0..3).map(|i| SingleMatch { a: 2 * i, b: 2 * i + 1 }).collect() };
        let rounds: Vec<Round> = (0..6).map(round).collect();
        let tables = distribute_tables(&rounds, 2, None, all_players);
        assert_valid_sub_rounds(&tables);
        for m in 0..3 {
            let late = tables.iter().filter(|round| round[m].occupied_number == 1).count();
            assert_eq!(late, 2, "match {m}");
        }
    }

    #[test]
    fn byes_get_no_table() {
        let rounds = vec![Round { round_number: 0, matches: (0..5).map(|i| SingleMatch { a: 2 * i, b: 2 * i + 1 }).collect() }];
        // the last match is a bye: 4 matches fit on 4 tables
        let tables = distribute_tables(&rounds, 4, None, |m| match m {
            SingleMatch { a: 8, .. } => None,
            m => all_players(m),
        });
        assert!(tables[0].iter().all(|t| t.occupied_number == 0));
        let mut numbers: Vec<usize> = tables[0][..4].iter().map(|t| t.table_number).collect();
        numbers.sort_unstable();
        assert_eq!(numbers, vec![0, 1, 2, 3]);
    }
}
