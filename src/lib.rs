//!
//! This is a library for creating tournament schedules for the sport I love.
//!
//! 🏓  table tennis 🏓
//!
//! The focus is on meeting as many opponents and teammates as possible during the tournament. One can draw a single or double tournament.
//! After the games are drawn, you can decide whether you also want to use the automatic table distribution algorithm.
use crate::double::{DrawOption, draw_doubles};
use crate::table::{DistributionOption, Table, distribute_tables};
use crate::single::draw_singles;
use thiserror::Error;
use crate::pdf::language::Language;
use crate::pdf::referee_sheet::create_referee_sheets;
use crate::pdf::route_card::{create_route_cards_for_double, create_route_cards_for_single};
use crate::plan::{PlannedMatch, Statistics};

pub mod single;
pub mod double;
pub mod table;
pub mod pdf;
pub mod plan;

/// Result type of this crate.
pub type Result<T> = std::result::Result<T, Error>;

/// Errors that can occur while creating a tournament.
#[derive(Error, Debug, PartialEq, Eq)]
pub enum Error {
    /// [SocialTournament::draw] has to be called first.
    #[error("the tournament has not been drawn yet")]
    NotDrawn,
    /// [SocialTournament::distribute] has to be called first.
    #[error("the tables have not been distributed yet")]
    NotDistributed,
    /// [TableConfig::available_tables] has to be at least 1.
    #[error("at least one table is required")]
    NoTables,
}

/// This enum describes all relevant parameters for the tournament. Choose between a single
/// and a double tournament. How many players and rounds do you have? If you are playing doubles,
/// what is your preferred [DrawOption] if there are not enough players for "full" double pairs.
/// How many tables do you have? Specify a [TableConfig] to determine how many tables you can set up
/// in your room or gym and choose a [DistributionOption] if you have more matches in a round than
/// tables available.
#[derive(PartialEq, Clone, Debug)]
pub enum TournamentConfig {
    Single {
        number_of_players: usize,
        number_of_rounds: usize,
        table_config: TableConfig,
    },
    Double {
        number_of_players: usize,
        number_of_rounds: usize,
        draw_option: Option<DrawOption>,
        table_config: TableConfig,
    },
}

/// Specify a [TableConfig] to determine how many tables you can set up
/// in your room or gym and choose a [DistributionOption] if you have more matches in a round than
/// tables available.
#[derive(PartialEq, Clone, Debug)]
pub struct TableConfig {
    pub available_tables: usize,
    pub distribution_option: Option<DistributionOption>,
}

/// Enum that represent one match.
#[derive(PartialEq, Clone, Debug)]
pub enum Match {
    /// Struct that represent a single match. It holds the opponents `a` and `b`.
    /// The unique numbers is the id of the corresponding player.
    SingleMatch { a: usize, b: usize },
    /// Struct that represent a double match. It holds the pairs `double_a` and `double_b`.
    /// The tuple contains two numbers, the unique player ids.
    DoubleMatch { double_a: (usize, usize), double_b: (usize, usize) },
}

/// Struct for a tournament that represent one round. It holds the `round_number`
/// and the `matches` that take place in this round. Matches are a list of [Match].
#[derive(Debug, Clone)]
pub struct Round {
    pub round_number: usize,
    pub matches: Vec<Match>,
}

/// This struct provides the interface to `draw` the tournament, `distribute` the tables and
/// `create_route_cards_pdf` or `create_referee_sheets_pdf`. All results are stored in this instance and can be read out
/// by accessing the corresponding field.
/// `rounds` contains the drawn rounds, `tables` contains the distributed tables and `pdf` contains
/// a pdf as a byte array.
#[derive(Debug, Clone)]
pub struct SocialTournament {
    config: TournamentConfig,
    pub rounds: Option<Vec<Round>>,
    pub tables: Option<Vec<Vec<Table>>>,
    pub pdf: Option<Vec<u8>>,
    /// Given names by player id, `None` keeps the playing card.
    player_names: Vec<Option<String>>,
}

impl SocialTournament {

    /// This method is used to get a new instance of [SocialTournament]. You have to provide a
    /// [TournamentConfig].
    pub fn new(config: TournamentConfig) -> SocialTournament {
        SocialTournament { config, rounds: None, tables: None, pdf: None, player_names: Vec::new() }
    }

    /// Interface to "create" a tournament.
    ///
    /// For a given `number_of_players` and `number_of_rounds` in [TournamentConfig] it returns a
    /// schedule of Rounds with the corresponding matches.
    ///
    /// # Example Single Tournament
    ///
    /// For `number_of_rounds` < `number_of_players` the round
    /// robin algorithm ensures, that one does not face an opponents twice. For
    /// `number_of_rounds` >= `number_of_players` the round robin is calculated one more round.
    /// For an odd number of players one player has a bye in each round and is not part of any match.
    /// ```
    /// use social_tournament::{Round, SocialTournament, TournamentConfig, TableConfig};
    ///
    /// let mut tournament = SocialTournament::new(TournamentConfig::Single {
    ///     number_of_players: 12,
    ///     number_of_rounds: 2,
    ///     table_config: TableConfig { available_tables: 10, distribution_option: None }
    /// });
    ///
    /// tournament.draw().unwrap();
    /// let rounds: Vec<Round> = tournament.rounds.unwrap();
    /// /*
    /// Creates:
    /// Round number: 0
    /// SingleMatch { a: 0, b: 11 }
    /// SingleMatch { a: 1, b: 10 }
    /// SingleMatch { a: 2, b: 9 }
    /// SingleMatch { a: 3, b: 8 }
    /// SingleMatch { a: 4, b: 7 }
    /// SingleMatch { a: 5, b: 6 }
    /// --------------
    /// Round number: 1
    /// SingleMatch { a: 1, b: 11 }
    /// SingleMatch { a: 2, b: 0 }
    /// SingleMatch { a: 3, b: 10 }
    /// SingleMatch { a: 4, b: 9 }
    /// SingleMatch { a: 5, b: 8 }
    /// SingleMatch { a: 6, b: 7 }
    /// --------------
    /// ...
    /// */
    /// ```
    /// # Example Double Tournament
    ///
    /// For number of players that are not completely divisible by 4 you can choose between three
    /// [DrawOption].
    /// Depending on the selected option you can have doubles with only 3 players, single matches or
    /// player with byes. You have to make sure that the player ids >= `number_of_players` in the
    /// schedule post processed correctly. So that you can mark them as byes for example.
    ///
    /// ```
    /// use social_tournament::{Round, SocialTournament, TournamentConfig, TableConfig};
    ///
    /// let mut tournament = SocialTournament::new(TournamentConfig::Double {
    ///     number_of_players: 24,
    ///     number_of_rounds: 2,
    ///     draw_option: None,
    ///     table_config: TableConfig { available_tables: 10, distribution_option: None }
    /// });
    ///
    /// tournament.draw().unwrap();
    /// let rounds: Vec<Round> = tournament.rounds.unwrap();
    /// /*
    /// Creates:
    /// Round number: 0
    /// DoubleMatch { double_a: (22, 17), double_b: (6, 11) }
    /// DoubleMatch { double_a: (23, 3), double_b: (13, 18) }
    /// DoubleMatch { double_a: (21, 10), double_b: (20, 4) }
    /// DoubleMatch { double_a: (2, 19), double_b: (15, 14) }
    /// DoubleMatch { double_a: (9, 5), double_b: (1, 0) }
    /// DoubleMatch { double_a: (16, 12), double_b: (8, 7) }
    /// --------------
    /// Round number: 1
    /// DoubleMatch { double_a: (22, 18), double_b: (0, 12) }
    /// DoubleMatch { double_a: (23, 4), double_b: (7, 19) }
    /// DoubleMatch { double_a: (21, 11), double_b: (14, 5) }
    /// DoubleMatch { double_a: (3, 20), double_b: (16, 15) }
    /// DoubleMatch { double_a: (10, 6), double_b: (2, 1) }
    /// DoubleMatch { double_a: (17, 13), double_b: (9, 8) }
    /// --------------
    /// ...
    /// */
    /// ```
    pub fn draw(&mut self) -> Result<()> {
        let rounds = match &self.config {
            TournamentConfig::Single { number_of_players, number_of_rounds, .. } => {
                draw_singles(*number_of_players, *number_of_rounds)
            }
            TournamentConfig::Double { number_of_players, number_of_rounds, draw_option, .. } => {
                draw_doubles(*number_of_players, *number_of_rounds, draw_option.clone())
            }
        };
        self.rounds = Some(rounds);
        self.tables = None;
        self.pdf = None;
        Ok(())
    }


    /// Public interface to distribute the tables in a room or gym for the drawn tournament.
    ///
    /// Provides an interface to pass the drawn tournament [Round] and the number of your
    /// `available_tables`.
    /// Sometimes you may have more tables, but not enough space. Specify how
    /// many [Table] you can provide for the tournament in your room or gym. The algorithm ensures
    /// that enough sub-rounds are formed. You can specify the forming method by providing the
    /// [DistributionOption]. Depending on the option you choose, can have as many matches as possible
    /// in a sub-round or mainly even matches in each sub-round.
    /// Make sure to call the draw method first.
    ///
    /// # Example Single Tournament
    /// ```
    /// use social_tournament::{Round, SocialTournament, TournamentConfig, TableConfig};
    /// use social_tournament::table::Table;
    ///
    /// let mut tournament = SocialTournament::new(TournamentConfig::Single {
    ///     number_of_players: 12,
    ///     number_of_rounds: 2,
    ///     table_config: TableConfig { available_tables: 4, distribution_option: None }
    /// });
    ///
    /// tournament.draw().unwrap();
    /// tournament.distribute().unwrap();
    ///
    /// let tables: Vec<Vec<Table>> = tournament.tables.unwrap();
    /// /*
    /// Creates:
    /// Table { table_number: 0, occupied_number: 0 }
    /// Table { table_number: 1, occupied_number: 0 }
    /// Table { table_number: 2, occupied_number: 0 }
    /// Table { table_number: 3, occupied_number: 0 }
    /// Table { table_number: 0, occupied_number: 1 }
    /// Table { table_number: 1, occupied_number: 1 }
    /// --------------
    /// Table { table_number: 0, occupied_number: 0 }
    /// Table { table_number: 1, occupied_number: 0 }
    /// Table { table_number: 2, occupied_number: 0 }
    /// Table { table_number: 3, occupied_number: 0 }
    /// Table { table_number: 0, occupied_number: 1 }
    /// Table { table_number: 1, occupied_number: 1 }
    /// --------------
    /// */
    /// ```
    /// # Example Double Tournament
    /// ```
    /// use social_tournament::{Round, SocialTournament, TournamentConfig, TableConfig};
    /// use social_tournament::table::Table;
    ///
    /// let mut tournament = SocialTournament::new(TournamentConfig::Double {
    ///     number_of_players: 24,
    ///     number_of_rounds: 2,
    ///     draw_option: None,
    ///     table_config: TableConfig { available_tables: 4, distribution_option: None }
    /// });
    ///
    /// tournament.draw().unwrap();
    /// tournament.distribute().unwrap();
    ///
    /// let tables: Vec<Vec<Table>> = tournament.tables.unwrap();
    /// /*
    /// Creates:
    /// Table { table_number: 0, occupied_number: 0 }
    /// Table { table_number: 1, occupied_number: 0 }
    /// Table { table_number: 2, occupied_number: 0 }
    /// Table { table_number: 3, occupied_number: 0 }
    /// Table { table_number: 0, occupied_number: 1 }
    /// Table { table_number: 1, occupied_number: 1 }
    /// --------------
    /// Table { table_number: 0, occupied_number: 0 }
    /// Table { table_number: 1, occupied_number: 0 }
    /// Table { table_number: 2, occupied_number: 0 }
    /// Table { table_number: 3, occupied_number: 0 }
    /// Table { table_number: 0, occupied_number: 1 }
    /// Table { table_number: 1, occupied_number: 1 }
    /// --------------
    /// */
    /// ```
    ///
    pub fn distribute(&mut self) -> Result<()> {
        let rounds = self.rounds.as_ref().ok_or(Error::NotDrawn)?;
        let table_config = match &self.config {
            TournamentConfig::Single { table_config, .. } | TournamentConfig::Double { table_config, .. } => table_config,
        };
        if table_config.available_tables == 0 {
            return Err(Error::NoTables);
        }
        let (number_of_players, draw_option) = self.players_and_option();
        let players = |m: &Match| plan::sides(number_of_players, m, &draw_option).map(|(a, b)| [a, b].concat());
        self.tables = Some(distribute_tables(rounds, table_config.available_tables, table_config.distribution_option.clone(), players));
        self.pdf = None;
        Ok(())
    }

    /// Public interface to generate route cards for a drawn tournament with distributed tables.
    ///
    /// Every player gets a card with a playing card as identity and a field for each round with
    /// the table, the opponents and, in a double tournament, the partner.
    /// Available [Language] are English and German. Make sure you have drawn and distributed before
    /// calling this method.
    ///
    /// # Example Double Tournament
    /// ```
    /// use social_tournament::{Round, SocialTournament, TournamentConfig, TableConfig};
    /// use social_tournament::table::Table;
    /// use social_tournament::pdf::language::Language;
    ///
    /// let mut tournament = SocialTournament::new(TournamentConfig::Double {
    ///     number_of_players: 24,
    ///     number_of_rounds: 2,
    ///     draw_option: None,
    ///     table_config: TableConfig { available_tables: 10, distribution_option: None }
    /// });
    ///
    /// tournament.draw().unwrap();
    /// tournament.distribute().unwrap();
    /// tournament.create_route_cards_pdf(Language::EN).unwrap();
    ///
    /// let pdf: Vec<u8> = tournament.pdf.unwrap();
    /// ```
    pub fn create_route_cards_pdf(&mut self, language: Language) -> Result<()> {
        let rounds = self.rounds.as_ref().ok_or(Error::NotDrawn)?;
        let tables = self.tables.as_ref().ok_or(Error::NotDistributed)?;
        self.pdf = Some(match &self.config {
            TournamentConfig::Single { number_of_players, table_config, .. } => {
                create_route_cards_for_single(rounds, tables, *number_of_players, table_config.available_tables, &self.player_names, language)
            }
            TournamentConfig::Double { number_of_players, draw_option, table_config, .. } => {
                let draw_option = draw_option.clone().unwrap_or(DrawOption::AllInAction);
                create_route_cards_for_double(rounds, tables, *number_of_players, draw_option, table_config.available_tables, &self.player_names, language)
            }
        });
        Ok(())
    }

    /// Public interface to generate referee sheets for a drawn tournament with distributed tables.
    ///
    /// There is one sheet for each match with the round, the table, the players and fields for
    /// five sets. Six sheets fit on one A4 page, ordered by round and table. Players are named
    /// after the playing cards of their route cards. Make sure you have drawn and distributed
    /// before calling this method.
    ///
    /// # Example Single Tournament
    /// ```
    /// use social_tournament::{SocialTournament, TournamentConfig, TableConfig};
    /// use social_tournament::pdf::language::Language;
    ///
    /// let mut tournament = SocialTournament::new(TournamentConfig::Single {
    ///     number_of_players: 9,
    ///     number_of_rounds: 3,
    ///     table_config: TableConfig { available_tables: 4, distribution_option: None }
    /// });
    ///
    /// tournament.draw().unwrap();
    /// tournament.distribute().unwrap();
    /// tournament.create_referee_sheets_pdf(Language::DE).unwrap();
    ///
    /// let pdf: Vec<u8> = tournament.pdf.unwrap();
    /// ```
    pub fn create_referee_sheets_pdf(&mut self, language: Language) -> Result<()> {
        let rounds = self.rounds.as_ref().ok_or(Error::NotDrawn)?;
        let tables = self.tables.as_ref().ok_or(Error::NotDistributed)?;
        let (number_of_players, draw_option) = match &self.config {
            TournamentConfig::Single { number_of_players, .. } => (*number_of_players, DrawOption::AllInAction),
            TournamentConfig::Double { number_of_players, draw_option, .. } => {
                (*number_of_players, draw_option.clone().unwrap_or(DrawOption::AllInAction))
            }
        };
        self.pdf = Some(create_referee_sheets(rounds, tables, number_of_players, &draw_option, &self.player_names, language));
        Ok(())
    }

    fn players_and_option(&self) -> (usize, DrawOption) {
        match &self.config {
            TournamentConfig::Single { number_of_players, .. } => (*number_of_players, DrawOption::AllInAction),
            TournamentConfig::Double { number_of_players, draw_option, .. } => {
                (*number_of_players, draw_option.clone().unwrap_or(DrawOption::AllInAction))
            }
        }
    }

    /// The matches as they are played, ordered by round, sub-round and table, without the
    /// placeholder players. Make sure you have drawn and distributed before calling this method.
    ///
    /// # Example
    /// ```
    /// use social_tournament::{SocialTournament, TournamentConfig, TableConfig};
    ///
    /// let mut tournament = SocialTournament::new(TournamentConfig::Single {
    ///     number_of_players: 9,
    ///     number_of_rounds: 3,
    ///     table_config: TableConfig { available_tables: 4, distribution_option: None }
    /// });
    /// tournament.draw().unwrap();
    /// tournament.distribute().unwrap();
    /// let matches = tournament.matches().unwrap();
    /// // 4 matches in each round, one player has a bye
    /// assert_eq!(matches.len(), 12);
    /// assert_eq!(tournament.byes().unwrap().iter().map(|b| b.len()).collect::<Vec<_>>(), vec![1, 1, 1]);
    /// ```
    pub fn matches(&self) -> Result<Vec<PlannedMatch>> {
        let rounds = self.rounds.as_ref().ok_or(Error::NotDrawn)?;
        let tables = self.tables.as_ref().ok_or(Error::NotDistributed)?;
        let (number_of_players, draw_option) = self.players_and_option();
        Ok(plan::planned_matches(rounds, tables, number_of_players, &draw_option))
    }

    /// The players without a match, for every round. Make sure you have drawn before calling
    /// this method.
    pub fn byes(&self) -> Result<Vec<Vec<usize>>> {
        let rounds = self.rounds.as_ref().ok_or(Error::NotDrawn)?;
        let (number_of_players, draw_option) = self.players_and_option();
        Ok(plan::byes(rounds, number_of_players, &draw_option))
    }

    /// Quality of the drawn tournament: repeated encounters and partners, how they are spread
    /// over the players, byes and, once the tables are distributed, how often everybody plays
    /// in the last sub-round. Make sure you have drawn before calling this method.
    ///
    /// # Example
    /// ```
    /// use social_tournament::{SocialTournament, TournamentConfig, TableConfig};
    ///
    /// let mut tournament = SocialTournament::new(TournamentConfig::Double {
    ///     number_of_players: 24,
    ///     number_of_rounds: 7,
    ///     draw_option: None,
    ///     table_config: TableConfig { available_tables: 4, distribution_option: None }
    /// });
    /// tournament.draw().unwrap();
    /// let statistics = tournament.statistics().unwrap();
    /// // nobody meets anybody twice
    /// assert_eq!(statistics.repeated_encounters, 0);
    ///
    /// // 6 matches on 4 tables: 2 of them in a second sub-round
    /// tournament.distribute().unwrap();
    /// let (fewest, most) = tournament.statistics().unwrap().matches_in_last_sub_round.unwrap();
    /// assert!(most - fewest <= 4);
    /// ```
    pub fn statistics(&self) -> Result<Statistics> {
        let rounds = self.rounds.as_ref().ok_or(Error::NotDrawn)?;
        let (number_of_players, draw_option) = self.players_and_option();
        Ok(plan::statistics(rounds, self.tables.as_deref(), number_of_players, &draw_option))
    }

    /// Gives the players names, by player id. The sheets and [player_name](Self::player_name)
    /// use them instead of the playing cards; the route cards still show the playing card and
    /// print the name below it. Players without a name (missing or blank) keep their playing
    /// card, names beyond the number of players are ignored.
    ///
    /// The playing cards are a draw: they are shuffled and dealt to the players. A list of names
    /// is usually ordered (by club, by strength, alphabetically), so shuffle it before, otherwise
    /// the order decides who plays with whom.
    ///
    /// # Example
    /// ```
    /// use social_tournament::{SocialTournament, TournamentConfig, TableConfig};
    /// use social_tournament::pdf::language::Language;
    ///
    /// let mut tournament = SocialTournament::new(TournamentConfig::Single {
    ///     number_of_players: 4,
    ///     number_of_rounds: 3,
    ///     table_config: TableConfig { available_tables: 2, distribution_option: None }
    /// });
    /// // already shuffled
    /// tournament.set_player_names(["Lena", "", "Jonas"]);
    /// assert_eq!(tournament.player_name(0, Language::EN), "Lena");
    /// assert_eq!(tournament.player_name(1, Language::EN), "Spades Ace");
    /// tournament.draw().unwrap();
    /// tournament.distribute().unwrap();
    /// tournament.create_referee_sheets_pdf(Language::EN).unwrap();
    /// ```
    pub fn set_player_names<I, S>(&mut self, names: I)
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let (number_of_players, _) = self.players_and_option();
        self.player_names = names
            .into_iter()
            .take(number_of_players)
            .map(|name| {
                let name: String = name.into();
                let name = name.trim();
                (!name.is_empty()).then(|| name.to_string())
            })
            .collect();
    }

    /// The name of a player: the given name (see [set_player_names](Self::set_player_names)) or
    /// the playing card of the route cards (for example "Kreuz Ass").
    pub fn player_name(&self, player: usize, language: Language) -> String {
        let (number_of_players, _) = self.players_and_option();
        pdf::display_name(&pdf::get_player_card(number_of_players, player, language), &self.player_names, player)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Error, SocialTournament, TableConfig, TournamentConfig};
    use crate::pdf::language::Language;

    /// Smallest and largest number of matches per player in the last sub-round.
    fn last_sub_round(players: usize, rounds: usize, tables: usize, option: crate::table::DistributionOption) -> (usize, usize) {
        let mut tournament = SocialTournament::new(TournamentConfig::Double {
            number_of_players: players,
            number_of_rounds: rounds,
            draw_option: None,
            table_config: TableConfig { available_tables: tables, distribution_option: Some(option) },
        });
        tournament.draw().unwrap();
        tournament.distribute().unwrap();
        tournament.statistics().unwrap().matches_in_last_sub_round.unwrap()
    }

    #[test]
    fn everybody_plays_in_the_last_sub_round_as_evenly_as_possible() {
        use crate::table::DistributionOption::{Evenly, FillUp};
        // the best that the groups of these schedules allow, found by trying all assignments
        assert_eq!(last_sub_round(16, 5, 3, Evenly), (1, 4));
        assert_eq!(last_sub_round(16, 5, 3, FillUp), (0, 2));
        let (fewest, most) = last_sub_round(24, 7, 4, Evenly);
        assert!(most - fewest <= 2, "{fewest}-{most}");
    }

    #[test]
    fn perfect_schedules_from_one_player_more_or_less() {
        use crate::double::DrawOption::{AllInAction, ForceDoubleOnly};
        // (players, rounds, option, most byes): the maximum of (players - 1) / 3 rounds
        for (players, rounds, option, most_byes) in [
            // one player less than a precomputed schedule: 3-player double, byes for 3 players
            (47, 15, AllInAction, 0),
            (59, 19, ForceDoubleOnly, 1),
            // one or two players more: byes, single match and 3-player double
            (41, 13, ForceDoubleOnly, 1),
            (57, 18, AllInAction, 0),
            (54, 17, ForceDoubleOnly, 2),
        ] {
            let mut tournament = SocialTournament::new(TournamentConfig::Double {
                number_of_players: players,
                number_of_rounds: rounds,
                draw_option: Some(option),
                table_config: TableConfig { available_tables: players, distribution_option: None },
            });
            tournament.draw().unwrap();
            let statistics = tournament.statistics().unwrap();
            assert_eq!(statistics.repeated_encounters, 0, "{players} players, {rounds} rounds");
            assert_eq!(statistics.repeated_partners, 0, "{players} players, {rounds} rounds");
            assert!(statistics.most_byes <= most_byes, "{players} players: {statistics:?}");
        }
    }

    fn double(available_tables: usize) -> SocialTournament {
        SocialTournament::new(TournamentConfig::Double {
            number_of_players: 8,
            number_of_rounds: 2,
            draw_option: None,
            table_config: TableConfig { available_tables, distribution_option: None },
        })
    }

    #[test]
    fn steps_have_to_be_called_in_order() {
        let mut tournament = double(2);
        assert_eq!(tournament.distribute(), Err(Error::NotDrawn));
        assert_eq!(tournament.create_route_cards_pdf(Language::EN), Err(Error::NotDrawn));
        tournament.draw().unwrap();
        assert_eq!(tournament.create_route_cards_pdf(Language::EN), Err(Error::NotDistributed));
    }

    #[test]
    fn zero_tables_is_an_error() {
        let mut tournament = double(0);
        tournament.draw().unwrap();
        assert_eq!(tournament.distribute(), Err(Error::NoTables));
    }

    #[test]
    fn all_sheets_for_single_and_double() {
        let configs = [
            TournamentConfig::Single { number_of_players: 9, number_of_rounds: 4, table_config: TableConfig { available_tables: 3, distribution_option: None } },
            TournamentConfig::Double { number_of_players: 10, number_of_rounds: 4, draw_option: None, table_config: TableConfig { available_tables: 2, distribution_option: None } },
        ];
        for config in configs {
            let mut tournament = SocialTournament::new(config);
            assert_eq!(tournament.create_referee_sheets_pdf(Language::DE), Err(Error::NotDrawn));
            tournament.draw().unwrap();
            assert_eq!(tournament.create_referee_sheets_pdf(Language::DE), Err(Error::NotDistributed));
            tournament.distribute().unwrap();
            tournament.create_route_cards_pdf(Language::EN).unwrap();
            assert!(tournament.pdf.take().unwrap().starts_with(b"%PDF"));
            tournament.create_referee_sheets_pdf(Language::DE).unwrap();
            assert!(tournament.pdf.take().unwrap().starts_with(b"%PDF"));
        }
    }
}
