use crate::double::DrawOption;
use crate::pdf::language::LanguageKey::{REFEREE_SHEET, RESULT, ROUND, SET, TABLE};
use crate::pdf::language::{get_language_value, Language};
use crate::pdf::{get_player_card, has_sub_rounds, is_double_bye, is_dummy_double_player, round_label};
use crate::table::Table;
use crate::{Match, Round};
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

/// One match to be played, with the players of both sides.
#[derive(Debug, Clone, PartialEq)]
struct Sheet {
    round_number: usize,
    sub_round: Option<usize>,
    table_number: usize,
    side_a: Vec<usize>,
    side_b: Vec<usize>,
}

/// The players of both sides of a match, without placeholders. `None` if nobody plays.
fn sides(number_of_players: usize, m: &Match, draw_option: &DrawOption) -> Option<(Vec<usize>, Vec<usize>)> {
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

fn collect_sheets(tournament: &[Round], tables: &[Vec<Table>], number_of_players: usize, draw_option: &DrawOption) -> Vec<Sheet> {
    let sub_rounds = has_sub_rounds(tables);
    let mut sheets: Vec<Sheet> = tournament.iter().flat_map(|r| {
        r.matches.iter().enumerate().filter_map(move |(position, m)| {
            let (side_a, side_b) = sides(number_of_players, m, draw_option)?;
            let table = &tables[r.round_number][position];
            Some(Sheet {
                round_number: r.round_number,
                sub_round: if sub_rounds { Some(table.occupied_number) } else { None },
                table_number: table.table_number,
                side_a,
                side_b,
            })
        })
    }).collect();
    sheets.sort_by_key(|s| (s.round_number, s.sub_round, s.table_number));
    sheets
}

/// Creates one referee sheet per match, six on an A4 page, ordered by round and table.
pub(crate) fn create_referee_sheets(tournament: &[Round], tables: &[Vec<Table>], number_of_players: usize, draw_option: &DrawOption, language: Language) -> Vec<u8> {
    let sheets = collect_sheets(tournament, tables, number_of_players, draw_option);
    let names: Vec<String> = (0..number_of_players).map(|p| get_player_card(number_of_players, p, language).name).collect();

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
fn draw_sheet(layer: &PdfLayerReference, sheet: &Sheet, names: &[String], texts: &Texts, x: f32, top: f32, regular: &IndirectFontRef, bold: &IndirectFontRef) {
    rectangle(layer, x, top, SHEET_WIDTH, SHEET_HEIGHT);

    // round and table
    let round = round_label(&texts.round, sheet.round_number, sheet.sub_round);
    layer.use_text(format!("{}   {} {}", round, texts.table, sheet.table_number + 1), 14.0, Mm(x + 4.0), Mm(top - 8.0), bold);
    horizontal_line(layer, x, top - 11.0, SHEET_WIDTH);

    // players
    let rows: &[f32] = if sheet.side_a.len() == 1 && sheet.side_b.len() == 1 { &[21.0] } else { &[18.0, 24.0] };
    for (side, column) in [(&sheet.side_a, 4.0), (&sheet.side_b, 56.0)] {
        for (player, row) in side.iter().zip(rows) {
            layer.use_text(names[*player].clone(), 11.0, Mm(x + column), Mm(top - row), regular);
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

#[cfg(test)]
mod tests {
    use super::{collect_sheets, sides, Sheet};
    use crate::double::DrawOption;
    use crate::table::Table;
    use crate::Match::{DoubleMatch, SingleMatch};
    use crate::Round;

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
    fn sheets_are_ordered_by_round_and_table() {
        let rounds = vec![Round { round_number: 0, matches: vec![SingleMatch { a: 0, b: 1 }, SingleMatch { a: 2, b: 3 }, SingleMatch { a: 4, b: 5 }] }];
        let tables = vec![vec![
            Table { table_number: 0, occupied_number: 0 },
            Table { table_number: 1, occupied_number: 0 },
            Table { table_number: 0, occupied_number: 1 },
        ]];
        let sheets = collect_sheets(&rounds, &tables, 6, &DrawOption::AllInAction);
        assert_eq!(sheets.len(), 3);
        assert_eq!(sheets[2], Sheet { round_number: 0, sub_round: Some(1), table_number: 0, side_a: vec![4], side_b: vec![5] });
    }
}
