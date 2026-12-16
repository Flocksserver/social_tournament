use crate::Round;

mod base_rounds;
mod insert;
mod insertions;
mod known;
mod rotational;
mod solved;
mod solver;

/// Draw options take effect only if the number of players is not completely divisible by 4
/// Or in other words `number_of_players % 4 != 0`
/// If no option is provided [DrawOption::AllInAction] is the default one
#[derive(PartialEq, Clone, Debug)]
pub enum DrawOption {
    /// [DrawOption::AllInAction] ensures that there are no byes
    /// For 3 players short -> there are one single match and one double with 3 players
    /// For 2 players short -> there is one single match
    /// For 1 player short -> there is one double with 3 players
    /// This is the default option
    AllInAction,
    /// [DrawOption::ForceDoubleOnly] ensures that there are only full valid double matches with 4 player
    /// That implies some byes
    /// For 3 players short -> 1 bye
    /// For 2 players short -> 2 byes
    /// For 1 player short -> 3 byes
    ForceDoubleOnly,
    /// [DrawOption::ValidCompositionsOnly] ensures that only valid table tennis matches can take place
    /// In other words: A double have to be played with 4 players
    /// That implies some byes
    /// For 3 players short -> 1 bye
    /// For 2 players short -> there is one single match
    /// For 1 player short -> 3 byes
    ValidCompositionsOnly,
}

/// Interface to create the double tournament.
///
/// For a given `number_of_players` and `number_of_rounds` it returns a schedule of Rounds
/// with the corresponding matches.
/// For number of players that are not completely divisible by 4 you can choose between three
/// [DrawOption].
/// Depending on the selected option you can have doubles with only 3 players, single matches or
/// player with byes. You have to make sure that the player ids >= `number_of_players` in the
/// schedule post processed correctly. So that you can mark them as byes for example.
///
/// The schedule is built with a rotational construction (see `rotational`) and a local search
/// (see `solver`): players meet each other (as partner or opponent) as rarely as possible,
/// partners repeat even more rarely and byes,
/// single matches and solo roles are spread evenly over all players.
pub(crate) fn draw_doubles(number_of_players: usize, number_of_rounds: usize, draw_option: Option<DrawOption>) -> Vec<Round> {
    let option = if number_of_players.is_multiple_of(4) {
        None
    } else {
        Some(draw_option.unwrap_or(DrawOption::AllInAction))
    };
    solver::solve(number_of_players, number_of_rounds, &option)
}

#[cfg(test)]
mod tests {
    use crate::double::{draw_doubles, DrawOption};
    use crate::Match;

    #[test]
    fn draw_144_12() {
        let number_of_players = 144;
        let number_of_rounds = 12;

        let rounds = draw_doubles(number_of_players, number_of_rounds, None);

        assert_eq!(rounds.len(), number_of_rounds);

        rounds.iter().for_each(|r| {
            assert_eq!(r.matches.len(), number_of_players / 4);
            for i in 0..number_of_players {
                let fp = r.matches.iter().filter(|p| {
                    match p {
                        Match::SingleMatch { .. } => {false}
                        Match::DoubleMatch { double_a, double_b } => {
                            double_a.0 == i || double_a.1 == i || double_b.0 == i || double_b.1 == i
                        }
                    }
                }).collect::<Vec<&Match>>();
                assert_eq!(fp.len(), 1);
            }
        });
    }

    #[test]
    fn draw_28_12() {
        let number_of_players = 28;
        let number_of_rounds = 12;

        let rounds = draw_doubles(number_of_players, number_of_rounds, None);

        assert_eq!(rounds.len(), number_of_rounds);

        rounds.iter().for_each(|r| {
            assert_eq!(r.matches.len(), number_of_players / 4);
            for i in 0..number_of_players {
                let fp = r.matches.iter().filter(|p| {
                    match p {
                        Match::SingleMatch { .. } => {false}
                        Match::DoubleMatch { double_a, double_b } => {
                            double_a.0 == i || double_a.1 == i || double_b.0 == i || double_b.1 == i
                        }
                    }
                }).collect::<Vec<&Match>>();
                println!("Player number {}", i);
                println!("{:?}",fp);
                println!("--------------");
                assert_eq!(fp.len(), 1);
            }
        });
    }

    #[test]
    fn draw_40_12() {
        let number_of_players = 40;
        let number_of_rounds = 12;

        let rounds = draw_doubles(number_of_players, number_of_rounds, None);

        assert_eq!(rounds.len(), number_of_rounds);

        rounds.iter().for_each(|r| {
            assert_eq!(r.matches.len(), number_of_players / 4);
            for i in 0..number_of_players {
                let fp = r.matches.iter().filter(|p| {
                    match p {
                        Match::SingleMatch { .. } => {false}
                        Match::DoubleMatch { double_a, double_b } => {
                            double_a.0 == i || double_a.1 == i || double_b.0 == i || double_b.1 == i
                        }
                    }
                }).collect::<Vec<&Match>>();
                assert_eq!(fp.len(), 1);
            }
        });
    }

    #[test]
    fn draw_39_12_option_none() {
        let number_of_players = 39;
        let number_of_rounds = 12;

        let rounds = draw_doubles(number_of_players, number_of_rounds, None);

        assert_eq!(rounds.len(), number_of_rounds);

        rounds.iter().for_each(|r| {
            assert_eq!(r.matches.len(), (number_of_players + 1) / 4);
            for i in 0..(number_of_players + 1) {
                let fp = r.matches.iter().filter(|p| {
                    match p {
                        Match::SingleMatch { .. } => {false}
                        Match::DoubleMatch { double_a, double_b } => {
                            double_a.0 == i || double_a.1 == i || double_b.0 == i || double_b.1 == i
                        }
                    }
                }).collect::<Vec<&Match>>();
                assert_eq!(fp.len(), 1);
            }
        });
    }

    #[test]
    fn draw_38_12_option_none() {
        let number_of_players = 38;
        let number_of_rounds = 12;

        let rounds = draw_doubles(number_of_players, number_of_rounds, None);

        assert_eq!(rounds.len(), number_of_rounds);

        rounds.iter().for_each(|r| {
            assert_eq!(r.matches.len(), (number_of_players + 2) / 4);
            for i in 0..(number_of_players + 2) {
                println!("{:?}", r);
                let fp = r.matches.iter().filter(|p| {
                    match p {
                        Match::SingleMatch { .. } => {false}
                        Match::DoubleMatch { double_a, double_b } => {
                            double_a.0 == i || double_a.1 == i || double_b.0 == i || double_b.1 == i
                        }
                    }
                }).collect::<Vec<&Match>>();
                assert_eq!(fp.len(), 1);
            }
        });
    }

    #[test]
    fn draw_37_12_option_none() {
        let number_of_players = 37;
        let number_of_rounds = 12;

        let rounds = draw_doubles(number_of_players, number_of_rounds, None);

        assert_eq!(rounds.len(), number_of_rounds);

        rounds.iter().for_each(|r| {
            assert_eq!(r.matches.len(), number_of_players.div_ceil(4));
            for i in 0..(number_of_players + 3) {
                let fp = r.matches.iter().filter(|p| {
                    match p {
                        Match::SingleMatch { .. } => {false}
                        Match::DoubleMatch { double_a, double_b } => {
                            double_a.0 == i || double_a.1 == i || double_b.0 == i || double_b.1 == i
                        }
                    }
                }).collect::<Vec<&Match>>();
                assert_eq!(fp.len(), 1);
            }
        });
    }

    #[test]
    fn draw_39_12_option_all_in_action() {
        let number_of_players = 39;
        let number_of_rounds = 12;

        let rounds = draw_doubles(number_of_players, number_of_rounds, Some(DrawOption::AllInAction));

        assert_eq!(rounds.len(), number_of_rounds);

        rounds.iter().for_each(|r| {
            assert_eq!(r.matches.len(), (number_of_players + 1) / 4);
            for i in 0..(number_of_players + 1) {
                let fp = r.matches.iter().filter(|p| {
                    match p {
                        Match::SingleMatch { .. } => {false}
                        Match::DoubleMatch { double_a, double_b } => {
                            double_a.0 == i || double_a.1 == i || double_b.0 == i || double_b.1 == i
                        }
                    }
                }).collect::<Vec<&Match>>();
                assert_eq!(fp.len(), 1);
            }
        });
    }

    #[test]
    fn draw_38_12_option_all_in_action() {
        let number_of_players = 38;
        let number_of_rounds = 12;

        let rounds = draw_doubles(number_of_players, number_of_rounds, Some(DrawOption::AllInAction));

        assert_eq!(rounds.len(), number_of_rounds);

        rounds.iter().for_each(|r| {
            assert_eq!(r.matches.len(), (number_of_players + 2) / 4);
            for i in 0..(number_of_players + 2) {
                println!("{:?}", r);
                let fp = r.matches.iter().filter(|p| {
                    match p {
                        Match::SingleMatch { .. } => {false}
                        Match::DoubleMatch { double_a, double_b } => {
                            double_a.0 == i || double_a.1 == i || double_b.0 == i || double_b.1 == i
                        }
                    }
                }).collect::<Vec<&Match>>();
                assert_eq!(fp.len(), 1);
            }
        });
    }

    #[test]
    fn draw_37_12_all_in_action() {
        let number_of_players = 37;
        let number_of_rounds = 12;

        let rounds = draw_doubles(number_of_players, number_of_rounds, Some(DrawOption::AllInAction));

        assert_eq!(rounds.len(), number_of_rounds);

        rounds.iter().for_each(|r| {
            assert_eq!(r.matches.len(), number_of_players.div_ceil(4));
            for i in 0..(number_of_players + 3) {
                let fp = r.matches.iter().filter(|p| {
                    match p {
                        Match::SingleMatch { .. } => {false}
                        Match::DoubleMatch { double_a, double_b } => {
                            double_a.0 == i || double_a.1 == i || double_b.0 == i || double_b.1 == i
                        }
                    }
                }).collect::<Vec<&Match>>();
                assert_eq!(fp.len(), 1);
            }
        });
    }


    #[test]
    fn draw_39_12_option_force_double_only() {
        let number_of_players = 39;
        let number_of_rounds = 12;

        let rounds = draw_doubles(number_of_players, number_of_rounds, Some(DrawOption::ForceDoubleOnly));

        assert_eq!(rounds.len(), number_of_rounds);

        rounds.iter().for_each(|r| {
            assert_eq!(r.matches.len(), ((number_of_players + 1) / 4) - 1);
            assert_eq!(r.matches.len(), number_of_players.div_ceil(4) - 1);
            // ghost player should not be in the games list
            let fp = r.matches.iter().filter(|p| {
                match p {
                    Match::SingleMatch { .. } => {false}
                    Match::DoubleMatch { double_a, double_b } => {
                        double_a.0 == number_of_players || double_a.1 == number_of_players || double_b.0 == number_of_players || double_b.1 == number_of_players
                    }
                }
            }).collect::<Vec<&Match>>();
            assert_eq!(fp.len(), 0);

            // ghost player should not be in the games list
            let fp = r.matches.iter().filter(|p| {
                match p {
                    Match::SingleMatch { .. } => {false}
                    Match::DoubleMatch { double_a, double_b } => {
                        double_a.0 == number_of_players + 1 || double_a.1 == number_of_players + 1 || double_b.0 == number_of_players + 1 || double_b.1 == number_of_players + 1
                    }
                }
            }).collect::<Vec<&Match>>();
            assert_eq!(fp.len(), 0);

            // ghost player should not be in the games list
            let fp = r.matches.iter().filter(|p| {
                match p {
                    Match::SingleMatch { .. } => {false}
                    Match::DoubleMatch { double_a, double_b } => {
                        double_a.0 == number_of_players + 2 || double_a.1 == number_of_players + 2 || double_b.0 == number_of_players + 2 || double_b.1 == number_of_players + 2
                    }
                }
            }).collect::<Vec<&Match>>();
            assert_eq!(fp.len(), 0);
        });
    }

    #[test]
    fn draw_38_12_option_force_double_only() {
        let number_of_players = 38;
        let number_of_rounds = 12;

        let rounds = draw_doubles(number_of_players, number_of_rounds, Some(DrawOption::ForceDoubleOnly));

        assert_eq!(rounds.len(), number_of_rounds);

        rounds.iter().for_each(|r| {
            assert_eq!(r.matches.len(), ((number_of_players + 2) / 4) - 1);

            // ghost player should not be in the games list
            let fp = r.matches.iter().filter(|p| {
                match p {
                    Match::SingleMatch { .. } => {false}
                    Match::DoubleMatch { double_a, double_b } => {
                        double_a.0 == number_of_players || double_a.1 == number_of_players || double_b.0 == number_of_players || double_b.1 == number_of_players
                    }
                }
            }).collect::<Vec<&Match>>();
            assert_eq!(fp.len(), 0);

            // ghost player should not be in the games list
            let fp = r.matches.iter().filter(|p| {
                match p {
                    Match::SingleMatch { .. } => {false}
                    Match::DoubleMatch { double_a, double_b } => {
                        double_a.0 == number_of_players + 1 || double_a.1 == number_of_players + 1 || double_b.0 == number_of_players + 1 || double_b.1 == number_of_players + 1
                    }
                }
            }).collect::<Vec<&Match>>();
            assert_eq!(fp.len(), 0);
        });
    }

    #[test]
    fn draw_37_12_force_double_only() {
        let number_of_players = 37;
        let number_of_rounds = 12;

        let rounds = draw_doubles(number_of_players, number_of_rounds, Some(DrawOption::ForceDoubleOnly));

        assert_eq!(rounds.len(), number_of_rounds);

        rounds.iter().for_each(|r| {
            assert_eq!(r.matches.len(), number_of_players.div_ceil(4) - 1);
            // ghost player should not be in the games list
            let fp = r.matches.iter().filter(|p| {
                match p {
                    Match::SingleMatch { .. } => {false}
                    Match::DoubleMatch { double_a, double_b } => {
                        double_a.0 == number_of_players || double_a.1 == number_of_players || double_b.0 == number_of_players || double_b.1 == number_of_players
                    }
                }
            }).collect::<Vec<&Match>>();
            assert_eq!(fp.len(), 0);

            // ghost player should not be in the games list
            let fp = r.matches.iter().filter(|p| {
                match p {
                    Match::SingleMatch { .. } => {false}
                    Match::DoubleMatch { double_a, double_b } => {
                        double_a.0 == number_of_players + 1 || double_a.1 == number_of_players + 1 || double_b.0 == number_of_players + 1 || double_b.1 == number_of_players + 1
                    }
                }
            }).collect::<Vec<&Match>>();
            assert_eq!(fp.len(), 0);

            // ghost player should not be in the games list
            let fp = r.matches.iter().filter(|p| {
                match p {
                    Match::SingleMatch { .. } => {false}
                    Match::DoubleMatch { double_a, double_b } => {
                        double_a.0 == number_of_players + 2 || double_a.1 == number_of_players + 2 || double_b.0 == number_of_players + 2 || double_b.1 == number_of_players + 2
                    }
                }
            }).collect::<Vec<&Match>>();
            assert_eq!(fp.len(), 0);
        });
    }


    #[test]
    fn draw_39_12_option_valid_compositions_only() {
        let number_of_players = 39;
        let number_of_rounds = 12;

        let rounds = draw_doubles(number_of_players, number_of_rounds, Some(DrawOption::ValidCompositionsOnly));

        assert_eq!(rounds.len(), number_of_rounds);

        rounds.iter().for_each(|r| {
            assert_eq!(r.matches.len(), ((number_of_players + 1) / 4) - 1);

            // ghost player should not be in the games list
            let fp = r.matches.iter().filter(|p| {
                match p {
                    Match::SingleMatch { .. } => {false}
                    Match::DoubleMatch { double_a, double_b } => {
                        double_a.0 == number_of_players || double_a.1 == number_of_players || double_b.0 == number_of_players || double_b.1 == number_of_players
                    }
                }
            }).collect::<Vec<&Match>>();
            assert_eq!(fp.len(), 0);
        });
    }

    #[test]
    fn draw_38_12_option_valid_compositions_only() {
        let number_of_players = 38;
        let number_of_rounds = 12;

        let rounds = draw_doubles(number_of_players, number_of_rounds, Some(DrawOption::ValidCompositionsOnly));

        assert_eq!(rounds.len(), number_of_rounds);

        rounds.iter().for_each(|r| {
            assert_eq!(r.matches.len(), ((number_of_players + 2) / 4));

            // ghost player should be in the games list
            let fp = r.matches.iter().filter(|p| {
                match p {
                    Match::SingleMatch { .. } => {false}
                    Match::DoubleMatch { double_a, double_b } => {
                        double_a.0 == number_of_players || double_a.1 == number_of_players || double_b.0 == number_of_players || double_b.1 == number_of_players
                    }
                }
            }).collect::<Vec<&Match>>();
            assert_eq!(fp.len(), 1);

            // ghost player should be in the games list
            let fp = r.matches.iter().filter(|p| {
                match p {
                    Match::SingleMatch { .. } => {false}
                    Match::DoubleMatch { double_a, double_b } => {
                        double_a.0 == number_of_players + 1 || double_a.1 == number_of_players + 1 || double_b.0 == number_of_players + 1 || double_b.1 == number_of_players + 1
                    }
                }
            }).collect::<Vec<&Match>>();
            assert_eq!(fp.len(), 1);
        });
    }

    #[test]
    fn draw_37_12_valid_compositions_only() {
        let number_of_players = 37;
        let number_of_rounds = 12;

        let rounds = draw_doubles(number_of_players, number_of_rounds, Some(DrawOption::ValidCompositionsOnly));

        assert_eq!(rounds.len(), number_of_rounds);

        rounds.iter().for_each(|r| {
            assert_eq!(r.matches.len(), number_of_players.div_ceil(4) - 1);
            // ghost player should not be in the games list
            let fp = r.matches.iter().filter(|p| {
                match p {
                    Match::SingleMatch { .. } => {false}
                    Match::DoubleMatch { double_a, double_b } => {
                        double_a.0 == number_of_players || double_a.1 == number_of_players || double_b.0 == number_of_players || double_b.1 == number_of_players
                    }
                }
            }).collect::<Vec<&Match>>();
            assert_eq!(fp.len(), 0);

            // ghost player should not be in the games list
            let fp = r.matches.iter().filter(|p| {
                match p {
                    Match::SingleMatch { .. } => {false}
                    Match::DoubleMatch { double_a, double_b } => {
                        double_a.0 == number_of_players + 1 || double_a.1 == number_of_players + 1 || double_b.0 == number_of_players + 1 || double_b.1 == number_of_players + 1
                    }
                }
            }).collect::<Vec<&Match>>();
            assert_eq!(fp.len(), 0);

            // ghost player should not be in the games list
            let fp = r.matches.iter().filter(|p| {
                match p {
                    Match::SingleMatch { .. } => {false}
                    Match::DoubleMatch { double_a, double_b } => {
                        double_a.0 == number_of_players + 2 || double_a.1 == number_of_players + 2 || double_b.0 == number_of_players + 2 || double_b.1 == number_of_players + 2
                    }
                }
            }).collect::<Vec<&Match>>();
            assert_eq!(fp.len(), 0);
        });
    }
    #[test]
    fn draw_4_5() {
        let number_of_players = 4;
        let number_of_rounds = 5;

        let rounds = draw_doubles(number_of_players, number_of_rounds, None);

        assert_eq!(rounds.len(), number_of_rounds);

        rounds.iter().for_each(|r| {
            assert_eq!(r.matches.len(), number_of_players / 4);
            for i in 0..number_of_players {
                let fp = r.matches.iter().filter(|p| {
                    match p {
                        Match::SingleMatch { .. } => {false}
                        Match::DoubleMatch { double_a, double_b } => {
                            double_a.0 == i || double_a.1 == i || double_b.0 == i || double_b.1 == i
                        }
                    }
                }).collect::<Vec<&Match>>();
                assert_eq!(fp.len(), 1);
            }
        });
    }

}