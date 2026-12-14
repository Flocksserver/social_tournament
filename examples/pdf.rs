//! Draws a double tournament and writes the route cards and the referee sheets as PDF.
//!
//! ```sh
//! cargo run --release --example pdf             # writes the PDFs into the current directory
//! cargo run --release --example pdf -- out_dir  # writes the PDFs into `out_dir`
//! ```
//!
//! This is how `sample.pdf` and `sample_referee_sheets.pdf` in the repository are created.
use std::path::PathBuf;

use social_tournament::double::DrawOption;
use social_tournament::pdf::language::Language;
use social_tournament::table::DistributionOption;
use social_tournament::{SocialTournament, TableConfig, TournamentConfig};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out_dir = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".to_string()));
    std::fs::create_dir_all(&out_dir)?;

    let config = TournamentConfig::Double {
        number_of_players: 20,
        number_of_rounds: 12,
        draw_option: Some(DrawOption::AllInAction),
        table_config: TableConfig { available_tables: 10, distribution_option: Some(DistributionOption::FillUp) },
    };

    let mut tournament = SocialTournament::new(config);
    tournament.draw()?;
    tournament.distribute()?;

    tournament.create_route_cards_pdf(Language::DE)?;
    let route_cards = out_dir.join("sample.pdf");
    std::fs::write(&route_cards, tournament.pdf.take().unwrap())?;
    println!("route cards:    {}", route_cards.display());

    tournament.create_referee_sheets_pdf(Language::DE)?;
    let referee_sheets = out_dir.join("sample_referee_sheets.pdf");
    std::fs::write(&referee_sheets, tournament.pdf.take().unwrap())?;
    println!("referee sheets: {}", referee_sheets.display());

    Ok(())
}
