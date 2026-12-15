mod playing_cards;
pub mod language;
pub(crate) mod referee_sheet;
pub(crate) mod route_card;
pub(crate) mod text;

use crate::double::DrawOption;
use crate::pdf::language::Language;
use crate::pdf::playing_cards::{get_card_image, CARD_NAME_MAP_DE, CARD_NAME_MAP_EN};
use crate::table::Table;
use crate::Match;

/// A player is represented by a playing card on the sheets.
#[derive(Debug, Clone)]
pub(crate) struct Card {
    pub name: String,
    pub image: &'static [u8],
}

pub(crate) fn get_player_card(number_of_player: usize, player_number: usize, language: Language) -> Card {
    let alphabet: Vec<char> = "ABCDEFGHIJKLMNOPQRSTUVWXYZ".chars().collect();

    let name_extension = if number_of_player >= 52 {
        let div = player_number / 51;
        if div < 26 { Some(alphabet[div].to_string()) } else { None }
    } else {
        None
    };

    let card_name = match language {
        Language::DE => CARD_NAME_MAP_DE[player_number % 51],
        Language::EN => CARD_NAME_MAP_EN[player_number % 51],
    };
    let name = match name_extension {
        None => card_name.to_string(),
        Some(e) => format!("{} {}", card_name, e),
    };

    Card { name, image: get_card_image(player_number % 51) }
}

/// The name printed for a player: the given name or the name of the playing card.
pub(crate) fn display_name(card: &Card, names: &[Option<String>], player: usize) -> String {
    names.get(player).cloned().flatten().unwrap_or_else(|| card.name.clone())
}

/// Ids >= `number_of_players` are placeholders for missing players in a double tournament.
pub(crate) fn is_dummy_double_player(i: usize, number_of_players: usize) -> bool {
    if number_of_players % 4 == 1 {
        i == number_of_players || i == number_of_players + 1 || i == number_of_players + 2
    } else if number_of_players % 4 == 2 {
        i == number_of_players || i == number_of_players + 1
    } else if number_of_players % 4 == 3 {
        i == number_of_players
    } else {
        false
    }
}

/// Whether the players of a double match have a bye instead of playing.
pub(crate) fn is_double_bye(number_of_players: usize, double_match: &Match, draw_option: &DrawOption) -> bool {
    match double_match {
        Match::DoubleMatch { double_a, double_b } => {
            let dummies = [double_a.0, double_a.1, double_b.0, double_b.1]
                .iter()
                .filter(|p| is_dummy_double_player(**p, number_of_players))
                .count();
            match (dummies, draw_option) {
                (0, _) => false,
                (_, DrawOption::AllInAction) => false,
                (_, DrawOption::ForceDoubleOnly) => true,
                (_, DrawOption::ValidCompositionsOnly) => dummies % 2 != 0,
            }
        }
        Match::SingleMatch { .. } => false,
    }
}

/// Whether a round is played in several sub-rounds because there are not enough tables.
pub(crate) fn has_sub_rounds(tables: &[Vec<Table>]) -> bool {
    tables.iter().flatten().any(|t| t.occupied_number > 0)
}

/// "Round 3" or "Round 3-2" if the round is played in sub-rounds.
pub(crate) fn round_label(round: &str, round_number: usize, sub_round: Option<usize>) -> String {
    match sub_round {
        Some(s) => format!("{} {}-{}", round, round_number + 1, s + 1),
        None => format!("{} {}", round, round_number + 1),
    }
}
