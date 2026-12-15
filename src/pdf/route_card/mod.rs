use printpdf::{Mm, Line, Point, Image, BuiltinFont, PdfDocument, ImageTransform, ImageRotation};
use crate::pdf::language::{get_language_value, Language, LanguageKey};
use crate::pdf::language::LanguageKey::*;
use crate::pdf::playing_cards::get_card_image;
use crate::pdf::text::fit;
use crate::pdf::{get_player_card, has_sub_rounds, is_double_bye, is_dummy_double_player, round_label, Card};
use std::io::Cursor;
use printpdf::image_crate::codecs::jpeg::JpegDecoder;
use std::collections::BTreeMap;
use crate::double::DrawOption;
use crate::table::Table;
use crate::{Round, Match};

/// What one player does in one round.
#[derive(Debug, Clone)]
struct RoundEntry {
    is_bye: bool,
    /// The player and, in a double, the partner.
    me: Vec<usize>,
    opponents: Vec<usize>,
    table: String,
    sub_round: Option<usize>,
}

#[derive(Debug, Clone)]
struct PlayerSheet {
    card: Card,
    /// The given name of the player, if any.
    name: Option<String>,
    rounds: Vec<RoundEntry>,
}

/// The texts of the first page.
struct Intro {
    title: LanguageKey,
    intro: LanguageKey,
    subtitle: LanguageKey,
    implementation: LanguageKey,
    before_round: LanguageKey,
    after_round: LanguageKey,
    alternatives: [LanguageKey; 3],
}

const DOUBLE_INTRO: Intro = Intro {
    title: TITLE_SOCIAL_DOUBLE,
    intro: INTRO_SOCIAL_DOUBLE,
    subtitle: SUBTITLE_SOCIAL_SUM_DOUBLE,
    implementation: IMPL_PROPOSAL_SOCIAL_DOUBLE,
    before_round: SPECIAL_BEFORE_ROUND_CONTENT_SOCIAL_DOUBLE,
    after_round: SPECIAL_AFTER_ROUND_CONTENT_SOCIAL_DOUBLE,
    alternatives: [ALTERNATIVE_ONE_SOCIAL_DOUBLE, ALTERNATIVE_TWO_SOCIAL_DOUBLE, ALTERNATIVE_THREE_SOCIAL_DOUBLE],
};

const SINGLE_INTRO: Intro = Intro {
    title: TITLE_SOCIAL_SINGLE,
    intro: INTRO_SOCIAL_SINGLE,
    subtitle: SUBTITLE_SOCIAL_SUM_SINGLE,
    implementation: IMPL_PROPOSAL_SOCIAL_SINGLE,
    before_round: SPECIAL_BEFORE_ROUND_CONTENT_SOCIAL_SINGLE,
    after_round: SPECIAL_AFTER_ROUND_CONTENT_SOCIAL_SINGLE,
    alternatives: [ALTERNATIVE_ONE_SOCIAL_SINGLE, ALTERNATIVE_TWO_SOCIAL_SINGLE, ALTERNATIVE_THREE_SOCIAL_SINGLE],
};

fn table_of(tables: &[Vec<Table>], round: &Round, position: usize, sub_rounds: bool) -> (String, Option<usize>) {
    let table = &tables[round.round_number][position];
    (format!("{}", table.table_number + 1), if sub_rounds { Some(table.occupied_number) } else { None })
}

fn bye() -> RoundEntry {
    RoundEntry { is_bye: true, me: vec![], opponents: vec![], table: String::new(), sub_round: None }
}

pub(crate) fn create_route_cards_for_double(tournament: &[Round], tables: &[Vec<Table>], number_of_players: usize, draw_option: DrawOption, number_of_tables: usize, names: &[Option<String>], language: Language) -> Vec<u8> {
    let document_name = format!("Double Tournament for {} players on {} tables", number_of_players, number_of_tables);
    let sub_rounds = has_sub_rounds(tables);

    let mut players: BTreeMap<usize, PlayerSheet> = BTreeMap::new();
    let ciel_number_of_players = number_of_players.next_multiple_of(4);

    for i in 0..ciel_number_of_players {
        let card = if is_dummy_double_player(i, number_of_players) {
            Card { name: "-".to_string(), image: &[] }
        } else {
            get_player_card(number_of_players, i, language)
        };
        let rounds = tournament.iter().map(|r| {
            let position = r.matches.iter().position(|m| match m {
                Match::SingleMatch { .. } => false,
                Match::DoubleMatch { double_a, double_b } => {
                    double_a.0 == i || double_a.1 == i || double_b.0 == i || double_b.1 == i
                }
            });
            match position {
                Some(position) if !is_double_bye(number_of_players, &r.matches[position], &draw_option) => {
                    let (me, mate, opponent_a, opponent_b) = get_other_player(number_of_players, i, &r.matches[position]);
                    let (table, sub_round) = table_of(tables, r, position, sub_rounds);
                    RoundEntry { is_bye: false, me: vec![me, mate], opponents: vec![opponent_a, opponent_b], table, sub_round }
                }
                _ => bye(),
            }
        }).collect();
        players.insert(i, PlayerSheet { card, name: names.get(i).cloned().flatten(), rounds });
    }

    create_pdf(document_name, &DOUBLE_INTRO, players, language)
}

pub(crate) fn create_route_cards_for_single(tournament: &[Round], tables: &[Vec<Table>], number_of_players: usize, number_of_tables: usize, names: &[Option<String>], language: Language) -> Vec<u8> {
    let document_name = format!("Single Tournament for {} players on {} tables", number_of_players, number_of_tables);
    let sub_rounds = has_sub_rounds(tables);

    let players = (0..number_of_players).map(|i| {
        let rounds = tournament.iter().map(|r| {
            let found = r.matches.iter().enumerate().find_map(|(position, m)| match m {
                Match::SingleMatch { a, b } if *a == i => Some((position, *b)),
                Match::SingleMatch { a, b } if *b == i => Some((position, *a)),
                _ => None,
            });
            match found {
                Some((position, opponent)) if opponent < number_of_players => {
                    let (table, sub_round) = table_of(tables, r, position, sub_rounds);
                    RoundEntry { is_bye: false, me: vec![i], opponents: vec![opponent], table, sub_round }
                }
                _ => bye(),
            }
        }).collect();
        (i, PlayerSheet { card: get_player_card(number_of_players, i, language), name: names.get(i).cloned().flatten(), rounds })
    }).collect();

    create_pdf(document_name, &SINGLE_INTRO, players, language)
}

fn get_other_player(number_of_players: usize, i: usize, p: &Match) -> (usize, usize, usize, usize) {
    match p {
        Match::DoubleMatch { double_a, double_b } => {
            let players = if double_a.0 == i {
                (i, double_a.1, double_b.0, double_b.1)
            } else if double_a.1 == i {
                (i, double_a.0, double_b.0, double_b.1)
            } else if double_b.0 == i {
                (i, double_b.1, double_a.0, double_a.1)
            } else {
                (i, double_b.0, double_a.0, double_a.1)
            };
            if !is_dummy_double_player(players.0, number_of_players) && !is_dummy_double_player(players.1, number_of_players) &&
                is_dummy_double_player(players.2, number_of_players) && is_dummy_double_player(players.3, number_of_players) {
                (players.0, players.2, players.1, players.3)
            } else {
                players
            }
        }
        _ => {(0,0,0,0)}
    }
}

fn create_pdf(title: String, texts: &Intro, players: BTreeMap<usize, PlayerSheet>, language: Language) -> Vec<u8> {
    let page_width = 297.0;
    let page_height = 210.0;

    let (doc, page1, layer1) = PdfDocument::new(&title, Mm(page_height), Mm(page_width), "Layer 1");
    let helvetica_regular = doc.add_builtin_font(BuiltinFont::Helvetica).unwrap();
    let helvetica_bold = doc.add_builtin_font(BuiltinFont::HelveticaBold).unwrap();

    let p1_layer = doc.get_page(page1).get_layer(layer1);
    // Header
    p1_layer.begin_text_section();
    p1_layer.set_font(&helvetica_bold, 30.0);
    p1_layer.set_line_height(34.0);
    p1_layer.set_text_cursor(Mm(20.0), Mm(275.0));
    p1_layer.write_text(get_language_value(language, texts.title), &helvetica_bold);
    p1_layer.add_line_break();
    // Opening
    p1_layer.set_font(&helvetica_regular, 10.0);
    p1_layer.set_line_height(12.0);
    let text_source_multiline = get_language_value(language, texts.intro);
    for line in text_source_multiline.lines() {
        p1_layer.write_text(line, &helvetica_regular);
        p1_layer.add_line_break();
    }

    // SubHead
    p1_layer.set_font(&helvetica_bold, 18.0);
    p1_layer.set_line_height(22.0);
    p1_layer.add_line_break();
    p1_layer.set_line_height(18.0);
    p1_layer.write_text(get_language_value(language, texts.subtitle), &helvetica_bold);
    p1_layer.set_line_height(22.0);
    p1_layer.add_line_break();

    // Option
    p1_layer.set_font(&helvetica_bold, 10.0);
    p1_layer.set_line_height(12.0);
    p1_layer.write_text(get_language_value(language, IMPL_PROPOSAL), &helvetica_bold);
    p1_layer.set_font(&helvetica_regular, 10.0);
    let text_source_multiline = get_language_value(language, texts.implementation);
    for line in text_source_multiline.lines() {
        p1_layer.write_text(line, &helvetica_regular);
        p1_layer.add_line_break();
    }

    // Benefits
    p1_layer.add_line_break();
    p1_layer.write_text(get_language_value(language, BENEFITS_TITLE_SOCIAL_DOUBLE), &helvetica_regular);
    p1_layer.add_line_break();
    let text_source_multiline = get_language_value(language, BENEFITS_CONTENT_SOCIAL_DOUBLE);
    for line in text_source_multiline.lines() {
        p1_layer.write_text("    + ", &helvetica_regular);
        p1_layer.write_text(line, &helvetica_regular);
        p1_layer.add_line_break();
    }
    // Additions
    p1_layer.add_line_break();
    let text_source_multiline = get_language_value(language, FUN_CONTENT_SOCIAL_DOUBLE);
    for line in text_source_multiline.lines() {
        p1_layer.write_text(line, &helvetica_regular);
        p1_layer.add_line_break();
    }
    // Before Round
    p1_layer.add_line_break();
    p1_layer.write_text(get_language_value(language, SPECIAL_BEFORE_ROUND_TITLE_SOCIAL_DOUBLE), &helvetica_regular);
    p1_layer.add_line_break();
    let text_source_multiline = get_language_value(language, texts.before_round);
    for line in text_source_multiline.lines() {
        p1_layer.write_text("    + ", &helvetica_regular);
        p1_layer.write_text(line, &helvetica_regular);
        p1_layer.add_line_break();
    }
    // After Round
    p1_layer.add_line_break();
    p1_layer.write_text(get_language_value(language, SPECIAL_AFTER_ROUND_TITLE_SOCIAL_DOUBLE), &helvetica_regular);
    p1_layer.add_line_break();
    let text_source_multiline = get_language_value(language, texts.after_round);
    for line in text_source_multiline.lines() {
        p1_layer.write_text("    + ", &helvetica_regular);
        p1_layer.write_text(line, &helvetica_regular);
        p1_layer.add_line_break();
    }
    // Alternative I
    p1_layer.add_line_break();
    p1_layer.set_font(&helvetica_bold, 10.0);
    p1_layer.write_text(get_language_value(language, ALTERNATIVE), &helvetica_bold);
    p1_layer.set_font(&helvetica_regular, 10.0);
    let text_source_multiline = get_language_value(language, texts.alternatives[0]);
    for line in text_source_multiline.lines() {
        p1_layer.write_text(line, &helvetica_regular);
        p1_layer.add_line_break();
    }
    // Alternative II
    p1_layer.set_font(&helvetica_bold, 10.0);
    p1_layer.write_text(get_language_value(language, ALTERNATIVE), &helvetica_bold);
    p1_layer.set_font(&helvetica_regular, 10.0);
    let text_source_multiline = get_language_value(language, texts.alternatives[1]);
    for line in text_source_multiline.lines() {
        p1_layer.write_text(line, &helvetica_regular);
        p1_layer.add_line_break();
    }
    // Alternative III
    p1_layer.set_font(&helvetica_bold, 10.0);
    p1_layer.write_text(get_language_value(language, ALTERNATIVE), &helvetica_bold);
    p1_layer.set_font(&helvetica_regular, 10.0);
    let text_source_multiline = get_language_value(language, texts.alternatives[2]);
    for line in text_source_multiline.lines() {
        p1_layer.write_text(line, &helvetica_regular);
        p1_layer.add_line_break();
    }
    // Hint Sum Up
    p1_layer.add_line_break();
    p1_layer.set_font(&helvetica_bold, 10.0);
    p1_layer.write_text(get_language_value(language, HINT_TITLE_SUM_SOCIAL_DOUBLE), &helvetica_bold);
    p1_layer.set_font(&helvetica_regular, 10.0);
    let text_source_multiline = get_language_value(language, HINT_CONTENT_SUM_SOCIAL_DOUBLE);
    for line in text_source_multiline.lines() {
        p1_layer.write_text(line, &helvetica_regular);
        p1_layer.add_line_break();
    }
    p1_layer.write_text("    + ", &helvetica_regular);
    p1_layer.write_text(get_language_value(language, HINT_CONTENT_SUM_EXAMPLE_ONE_SOCIAL_DOUBLE), &helvetica_regular);
    p1_layer.add_line_break();
    p1_layer.write_text("    + ", &helvetica_regular);
    p1_layer.write_text(get_language_value(language, HINT_CONTENT_SUM_EXAMPLE_TWO_SOCIAL_DOUBLE), &helvetica_regular);
    p1_layer.add_line_break();
    // Hint Print
    p1_layer.add_line_break();
    p1_layer.set_font(&helvetica_bold, 10.0);
    p1_layer.write_text(get_language_value(language, HINT_TITLE_PRINT_SOCIAL_DOUBLE), &helvetica_bold);
    p1_layer.set_font(&helvetica_regular, 10.0);
    let text_source_multiline = get_language_value(language, HINT_CONTENT_PRINT_SOCIAL_DOUBLE);
    for line in text_source_multiline.lines() {
        p1_layer.write_text(line, &helvetica_regular);
        p1_layer.add_line_break();
    }

    p1_layer.add_line_break();
    p1_layer.write_text(get_language_value(language, GREETING), &helvetica_regular);
    p1_layer.add_line_break();
    p1_layer.add_line_break();
    p1_layer.set_font(&helvetica_bold, 10.0);
    p1_layer.write_text("Marcel Kaufmann", &helvetica_regular);

    p1_layer.end_text_section();

    players.iter().filter(|pf| pf.1.card.name != "-").for_each(|p| {
        let (current_page, current_page_layer1) = doc.add_page(Mm(page_width), Mm(page_height), "Page, Layer 1");

        // the joker is the fallback if a card can not be decoded
        let decoder = JpegDecoder::new(Cursor::new(p.1.card.image))
            .unwrap_or_else(|_| JpegDecoder::new(Cursor::new(get_card_image(usize::MAX))).unwrap());

        let image = Image::try_from(decoder).unwrap();

        let mut current_layer = doc.get_page(current_page).get_layer(current_page_layer1);
        image.add_to_layer(current_layer.clone(), ImageTransform {
            translate_x: Some(Mm(2.0 * 58.5)),
            translate_y: Some(Mm(210.0 - 2.0 * 41.5)),
            rotate: Some(ImageRotation { angle_ccw_degrees: 90.0, ..Default::default() }),
            scale_x: Some(2.0),
            scale_y: Some(2.0),
            dpi: Some(300.0),
        });


        // Card Name
        current_layer.use_text(p.1.card.name.clone(), if language == Language::DE { 65.0 } else { 50.0 }, Mm(122.0), Mm(186.0), &helvetica_bold);

        // Player Name
        match &p.1.name {
            Some(name) => {
                let (name, size) = fit(&format!("Name: {}", name), 40.0, 16.0, page_width - 122.0 - 8.0, false);
                current_layer.use_text(name, size, Mm(122.0), Mm(128.0), &helvetica_regular);
            }
            None => current_layer.use_text("Name: _______________", 40.0, Mm(122.0), Mm(128.0), &helvetica_regular),
        }


        let rounds_per_page = 4;
        let padding_x = 5.0;
        let mut padding_y = page_height * 0.59;
        let padding_y_row = 4.0;
        let mut available_row_on_page = 3;
        let mut magic_row_break_addition = 0;

        let width_one_round_table = page_width * 0.228;
        let height_one_round_table = page_height * 0.17;


        for r in p.1.rounds.iter().enumerate() {
            //for r in 0..70{
            let i = r.0;
            current_layer = if i >= 12 && (i - 12) % 20 == 0 {
                let (current_page, current_page_layer1) = doc.add_page(Mm(page_width), Mm(page_height), "Page, Layer 1");
                padding_y = page_height * 0.98;
                available_row_on_page = 5;
                magic_row_break_addition = 2;
                doc.get_page(current_page).get_layer(current_page_layer1)
            } else {
                current_layer
            };

            let p1_x = ((i % rounds_per_page) as f32 + 1.0) * padding_x + ((i % rounds_per_page) as f32) * width_one_round_table;
            let p1_y = padding_y - (((i / rounds_per_page + magic_row_break_addition) % available_row_on_page) as f32 + 1.0) * padding_y_row - ((i / rounds_per_page + magic_row_break_addition) % available_row_on_page) as f32 * height_one_round_table;

            let p2_x = ((i % rounds_per_page) as f32 + 1.0) * padding_x + ((i % rounds_per_page) as f32 + 1.0) * width_one_round_table;
            let p2_y = p1_y;

            let p3_x = p2_x;
            let p3_y = padding_y - height_one_round_table - (((i / rounds_per_page + magic_row_break_addition) % available_row_on_page) as f32 + 1.0) * padding_y_row - ((i / rounds_per_page + magic_row_break_addition) % available_row_on_page) as f32 * height_one_round_table;

            let p4_x = p1_x;
            let p4_y = p3_y;

            let points = vec![
                (Point::new(Mm(p1_x), Mm(p1_y)), false),
                (Point::new(Mm(p2_x), Mm(p2_y)), false),
                (Point::new(Mm(p3_x), Mm(p3_y)), false),
                (Point::new(Mm(p4_x), Mm(p4_y)), false),
            ];

            let line = Line {
                points,
                is_closed: true,
            };

            current_layer.add_line(line);
            let label = round_label(&get_language_value(language, ROUND), r.0, r.1.sub_round);
            current_layer.use_text(label, 18.0, Mm(p1_x + if r.1.sub_round.is_some() { 2.0 } else { 5.0 }), Mm(p1_y - 6.0), &helvetica_bold);
            if !r.1.is_bye {
                current_layer.use_text(format!("{} {}", get_language_value(language, TABLE), r.1.table), 18.0, Mm(p1_x + 37.0), Mm(p1_y - 6.0), &helvetica_bold);
            }
            let line2 = Line {
                points: vec![
                    (Point::new(Mm(p1_x), Mm(p1_y - 8.0)), false),
                    (Point::new(Mm(p2_x), Mm(p2_y - 8.0)), false),
                ],
                is_closed: true,
            };
            current_layer.add_line(line2);

            let column_width = width_one_round_table / 2.0 - 8.0;
            let name = |id: Option<&usize>| -> (String, f32) {
                let name = id.and_then(|id| players.get(id)).map_or("-".to_string(), |p| p.name.clone().unwrap_or_else(|| p.card.name.clone()));
                fit(&name, 10.0, 6.5, column_width, false)
            };
            let write = |id: Option<&usize>, x: f32, y: f32| {
                let (name, size) = name(id);
                current_layer.use_text(name, size, Mm(x), Mm(y), &helvetica_regular);
            };
            let left_x = p1_x + 2.0;
            let right_x = p1_x + width_one_round_table / 2.0 + 6.0;
            let pos_vs = (p1_x + width_one_round_table / 2.0 - 3.0, p1_y - 17.0);

            if r.1.is_bye {
                current_layer.use_text(get_language_value(language, BYE), 18.0, Mm(p1_x + 5.0), Mm(pos_vs.1), &helvetica_bold);
            } else {
                if r.1.me.len() == 1 {
                    // single match: one name on each side, centered vertically
                    write(r.1.me.first(), left_x, pos_vs.1);
                    write(r.1.opponents.first(), right_x, pos_vs.1);
                } else {
                    write(r.1.me.first(), left_x, p1_y - 14.0);
                    write(r.1.me.get(1), left_x, p1_y - 19.0);
                    write(r.1.opponents.first(), right_x, p1_y - 14.0);
                    write(r.1.opponents.get(1), right_x, p1_y - 19.0);
                }
                current_layer.use_text("vs.", 12.0, Mm(pos_vs.0), Mm(pos_vs.1), &helvetica_bold);
            }


            let line3 = Line {
                points: vec![
                    (Point::new(Mm(p1_x), Mm(p1_y - 23.0)), false),
                    (Point::new(Mm(p2_x), Mm(p2_y - 23.0)), false),
                ],
                is_closed: true,
            };
            current_layer.add_line(line3);

            current_layer.use_text(":", 18.0, Mm(p1_x + width_one_round_table / 2.0 - 1.5), Mm(p1_y - 30.5), &helvetica_bold);
        }
    });


    //let (page2, _p2_layer1) = doc.add_page(Mm(297.0), Mm(210.0),"Page 2, Layer 1");
    //let _ = doc.get_page(page2).add_layer("Layer 3");

    doc.save_to_bytes().unwrap()
}


