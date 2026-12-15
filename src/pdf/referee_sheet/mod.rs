use crate::double::DrawOption;
use crate::pdf::language::LanguageKey::{REFEREE_SHEET, RESULT, ROUND, SET, TABLE};
use crate::pdf::language::{get_language_value, Language};
use crate::pdf::text::fit;
use crate::pdf::{display_name, get_player_card, round_label};
use crate::plan::{planned_matches, PlannedMatch};
use crate::table::Table;
use crate::Round;
use printpdf::{BuiltinFont, IndirectFontRef, Line, Mm, PdfDocument, PdfLayerReference, Point};

const PAGE_WIDTH: f32 = 210.0;
const PAGE_HEIGHT: f32 = 297.0;
const SHEET_WIDTH: f32 = 95.0;
const SHEET_HEIGHT: f32 = 90.0;
const MARGIN_X: f32 = 7.5;
const MARGIN_Y: f32 = 9.0;
const GAP_X: f32 = 5.0;
const GAP_Y: f32 = 4.5;
const SHEETS_PER_PAGE: usize = 6;
const NUMBER_OF_SETS: usize = 5;

/// Creates one referee sheet per match, six on an A4 page, ordered by round and table.
pub(crate) fn create_referee_sheets(tournament: &[Round], tables: &[Vec<Table>], number_of_players: usize, draw_option: &DrawOption, names: &[Option<String>], language: Language) -> Vec<u8> {
    let sheets = planned_matches(tournament, tables, number_of_players, draw_option);
    let names: Vec<String> = (0..number_of_players).map(|p| display_name(&get_player_card(number_of_players, p, language), names, p)).collect();

    let title = get_language_value(language, REFEREE_SHEET);
    let (doc, first_page, first_layer) = PdfDocument::new(&title, Mm(PAGE_WIDTH), Mm(PAGE_HEIGHT), "Layer 1");
    let regular = doc.add_builtin_font(BuiltinFont::Helvetica).unwrap();
    let bold = doc.add_builtin_font(BuiltinFont::HelveticaBold).unwrap();
    let texts = Texts {
        round: get_language_value(language, ROUND),
        table: get_language_value(language, TABLE),
        set: get_language_value(language, SET),
        result: get_language_value(language, RESULT),
        title,
    };

    let mut layer = doc.get_page(first_page).get_layer(first_layer);
    for (i, sheet) in sheets.iter().enumerate() {
        if i > 0 && i % SHEETS_PER_PAGE == 0 {
            let (page, page_layer) = doc.add_page(Mm(PAGE_WIDTH), Mm(PAGE_HEIGHT), "Layer 1");
            layer = doc.get_page(page).get_layer(page_layer);
        }
        let k = i % SHEETS_PER_PAGE;
        let x = MARGIN_X + (k % 2) as f32 * (SHEET_WIDTH + GAP_X);
        let top = PAGE_HEIGHT - MARGIN_Y - (k / 2) as f32 * (SHEET_HEIGHT + GAP_Y);
        draw_sheet(&layer, sheet, &names, &texts, x, top, &regular, &bold);
    }

    doc.save_to_bytes().unwrap()
}

struct Texts {
    round: String,
    table: String,
    set: String,
    result: String,
    title: String,
}

fn rectangle(layer: &PdfLayerReference, x: f32, top: f32, width: f32, height: f32) {
    layer.add_line(Line {
        points: vec![
            (Point::new(Mm(x), Mm(top)), false),
            (Point::new(Mm(x + width), Mm(top)), false),
            (Point::new(Mm(x + width), Mm(top - height)), false),
            (Point::new(Mm(x), Mm(top - height)), false),
        ],
        is_closed: true,
    });
}

fn horizontal_line(layer: &PdfLayerReference, x: f32, y: f32, width: f32) {
    layer.add_line(Line {
        points: vec![(Point::new(Mm(x), Mm(y)), false), (Point::new(Mm(x + width), Mm(y)), false)],
        is_closed: false,
    });
}

/// Two boxes for the points of both sides, separated by a colon.
fn score_boxes(layer: &PdfLayerReference, x: f32, top: f32, bold: &IndirectFontRef) {
    rectangle(layer, x + 30.0, top, 15.0, 6.0);
    layer.use_text(":", 12.0, Mm(x + 47.0), Mm(top - 4.8), bold);
    rectangle(layer, x + 50.0, top, 15.0, 6.0);
}

#[allow(clippy::too_many_arguments)]
fn draw_sheet(layer: &PdfLayerReference, sheet: &PlannedMatch, names: &[String], texts: &Texts, x: f32, top: f32, regular: &IndirectFontRef, bold: &IndirectFontRef) {
    rectangle(layer, x, top, SHEET_WIDTH, SHEET_HEIGHT);

    // round and table
    let round = round_label(&texts.round, sheet.round_number, sheet.sub_round);
    layer.use_text(format!("{}   {} {}", round, texts.table, sheet.table_number + 1), 14.0, Mm(x + 4.0), Mm(top - 8.0), bold);
    horizontal_line(layer, x, top - 11.0, SHEET_WIDTH);

    // players
    let rows: &[f32] = if sheet.side_a.len() == 1 && sheet.side_b.len() == 1 { &[21.0] } else { &[18.0, 24.0] };
    for (side, column, width) in [(&sheet.side_a, 4.0, 40.0), (&sheet.side_b, 56.0, SHEET_WIDTH - 58.0)] {
        for (player, row) in side.iter().zip(rows) {
            let (name, size) = fit(&names[*player], 11.0, 7.0, width, false);
            layer.use_text(name, size, Mm(x + column), Mm(top - row), regular);
        }
    }
    layer.use_text("vs.", 12.0, Mm(x + 45.0), Mm(top - 21.0), bold);
    horizontal_line(layer, x, top - 28.0, SHEET_WIDTH);

    // sets
    for set in 0..NUMBER_OF_SETS {
        let row_top = top - 29.5 - set as f32 * 8.0;
        layer.use_text(format!("{} {}", texts.set, set + 1), 11.0, Mm(x + 4.0), Mm(row_top - 4.8), regular);
        score_boxes(layer, x, row_top, bold);
    }

    // result in sets
    horizontal_line(layer, x, top - 71.0, SHEET_WIDTH);
    layer.use_text(texts.result.clone(), 11.0, Mm(x + 4.0), Mm(top - 77.3), bold);
    score_boxes(layer, x, top - 72.5, bold);

    layer.use_text(texts.title.clone(), 7.0, Mm(x + 4.0), Mm(top - 87.0), regular);
}
