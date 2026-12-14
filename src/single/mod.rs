use round_robin_tournament::round_robin_tournament::draw;
use crate::Round;
use crate::Match::SingleMatch;

/// Interface to create the single tournament.
///
/// For a given `number_of_players` and `number_of_rounds` it returns a schedule of Rounds
/// with the corresponding matches. For `number_of_rounds` < `number_of_players` the round
/// robin algorithm ensures, that one does not face an opponents twice. For
/// `number_of_rounds` >= `number_of_players` the round robin is calculated one more round.
/// For an odd number of players one player has a bye in each round: that player is not part of
/// any match.
pub(crate) fn draw_singles(number_of_players: usize, number_of_rounds: usize) -> Vec<Round> {
    let round_robin_pairs = draw(number_of_players);
    let mut rounds: Vec<Round> = Vec::new();

    let mut iter_rounds = round_robin_pairs.iter().peekable();
    for i in 0..number_of_rounds {
        let mut iter_clone = iter_rounds.clone();
        let r = if iter_clone.peek().is_some() {
            iter_rounds.next().unwrap()
        }else {
            iter_rounds = round_robin_pairs.iter().peekable();
            iter_rounds.next().unwrap()
        };
        let mut matches = Vec::new();
        r.iter().filter(|p| p.0 < number_of_players && p.1 < number_of_players).for_each(|p| {
            matches.push(SingleMatch { a: p.0, b: p.1 })
        });
        rounds.push(Round { round_number: i, matches });
    }
    rounds
}

#[cfg(test)]
mod tests {
    use crate::single::draw_singles;
    use crate::Match;

    #[test]
    fn draw_20_12() {
        let number_of_players = 20;
        let number_of_rounds = 12;

        let rounds = draw_singles(number_of_players, number_of_rounds);

        assert_eq!(rounds.len(), number_of_rounds);

        rounds.iter().for_each(|r| {
            assert_eq!(r.matches.len(), number_of_players / 2);
            for i in 0..number_of_players {
                let fp = r.matches.iter().filter(|p| {
                    match p {
                        Match::SingleMatch { a, b } => { a == &i || b == &i}
                        Match::DoubleMatch { .. } => {false}
                    }
                }).collect::<Vec<&Match>>();
                assert_eq!(fp.len(), 1);
            }
        });
    }
    #[test]
    fn draw_19_12() {
        let number_of_players = 19;
        let number_of_rounds = 12;

        let rounds = draw_singles(number_of_players, number_of_rounds);

        assert_eq!(rounds.len(), number_of_rounds);

        rounds.iter().for_each(|r| {
            assert_eq!(r.matches.len(), number_of_players / 2);
            for i in 0..number_of_players {
                let fp = r.matches.iter().filter(|p| {
                    match p {
                        Match::SingleMatch { a, b } => { a == &i || b == &i}
                        Match::DoubleMatch { .. } => {false}
                    }
                }).collect::<Vec<&Match>>();
                assert!(fp.len() <= 1);
            }
            // nobody plays against the placeholder
            assert!(r.matches.iter().all(|m| matches!(m, Match::SingleMatch { a, b } if *a < number_of_players && *b < number_of_players)));
        });
    }
    #[test]
    fn draw_10_10() {
        let number_of_players = 10;
        let number_of_rounds = 10;

        let rounds = draw_singles(number_of_players, number_of_rounds);

        assert_eq!(rounds.len(), number_of_rounds);

        rounds.iter().for_each(|r| {
            assert_eq!(r.matches.len(), number_of_players / 2);
            for i in 0..number_of_players {
                let fp = r.matches.iter().filter(|p| {
                    match p {
                        Match::SingleMatch { a, b } => { a == &i || b == &i}
                        Match::DoubleMatch { .. } => {false}
                    }
                }).collect::<Vec<&Match>>();
                assert_eq!(fp.len(), 1);
            }
        });
    }
}