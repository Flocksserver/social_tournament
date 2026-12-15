//! Text of the built-in Helvetica fonts: the characters they can print and the width of a text,
//! to fit player names into their space.

/// Widths of the characters 32 to 126 in Helvetica, in thousandths of the font size.
const REGULAR: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, // space to /
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, // 0 to ?
    1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, // @ to O
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, // P to _
    333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, // ` to o
    556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584, // p to ~
];

/// Widths of the characters 32 to 126 in Helvetica Bold, in thousandths of the font size.
const BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, // space to /
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, // 0 to ?
    975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778, // @ to O
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556, // P to _
    333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611, // ` to o
    611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584, // p to ~
];

const ELLIPSIS: char = '…';
const POINT_IN_MM: f32 = 25.4 / 72.0;

/// The text with the characters the built-in fonts can not print (they only know the Windows
/// code page 1252) replaced by similar ones, for example "Ł" by "L". Others become "?".
pub(crate) fn printable(text: &str) -> String {
    text.chars().map(|c| {
        if is_printable(c) {
            return c;
        }
        match c {
            'Ā' | 'Ă' | 'Ą' => 'A',
            'ā' | 'ă' | 'ą' => 'a',
            'Ć' | 'Ĉ' | 'Ċ' | 'Č' => 'C',
            'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
            'Ď' | 'Đ' => 'D',
            'ď' | 'đ' => 'd',
            'Ē' | 'Ĕ' | 'Ė' | 'Ę' | 'Ě' => 'E',
            'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
            'Ĝ' | 'Ğ' | 'Ġ' | 'Ģ' => 'G',
            'ĝ' | 'ğ' | 'ġ' | 'ģ' => 'g',
            'Ĥ' | 'Ħ' => 'H',
            'ĥ' | 'ħ' => 'h',
            'Ĩ' | 'Ī' | 'Ĭ' | 'Į' | 'İ' => 'I',
            'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => 'i',
            'Ĵ' => 'J',
            'ĵ' => 'j',
            'Ķ' => 'K',
            'ķ' => 'k',
            'Ĺ' | 'Ļ' | 'Ľ' | 'Ŀ' | 'Ł' => 'L',
            'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => 'l',
            'Ń' | 'Ņ' | 'Ň' => 'N',
            'ń' | 'ņ' | 'ň' => 'n',
            'Ō' | 'Ŏ' | 'Ő' => 'O',
            'ō' | 'ŏ' | 'ő' => 'o',
            'Ŕ' | 'Ŗ' | 'Ř' => 'R',
            'ŕ' | 'ŗ' | 'ř' => 'r',
            'Ś' | 'Ŝ' | 'Ş' | 'Ș' => 'S',
            'ś' | 'ŝ' | 'ş' | 'ș' => 's',
            'Ţ' | 'Ť' | 'Ŧ' | 'Ț' => 'T',
            'ţ' | 'ť' | 'ŧ' | 'ț' => 't',
            'Ũ' | 'Ū' | 'Ŭ' | 'Ů' | 'Ű' | 'Ų' => 'U',
            'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
            'Ŵ' => 'W',
            'ŵ' => 'w',
            'Ŷ' => 'Y',
            'ŷ' => 'y',
            'Ź' | 'Ż' => 'Z',
            'ź' | 'ż' => 'z',
            '\t' | '\n' | '\r' => ' ',
            _ => '?',
        }
    }).collect()
}

/// Whether the built-in fonts can print the character (Windows code page 1252).
fn is_printable(c: char) -> bool {
    matches!(c, ' '..='~' | '\u{A0}'..='ÿ')
        || "€‚ƒ„…†‡ˆ‰Š‹ŒŽ‘’“”•–—˜™š›œžŸ".contains(c)
}

/// Width of a character in thousandths of the font size. Characters beyond ASCII are
/// estimated by their kind.
fn char_width(c: char, bold: bool) -> u16 {
    let table = if bold { &BOLD } else { &REGULAR };
    match c {
        ' '..='~' => table[c as usize - 32],
        ELLIPSIS => 1000,
        'ß' => 611,
        c if c.is_uppercase() => 722,
        c if c.is_lowercase() => if bold { 611 } else { 556 },
        _ => 584,
    }
}

/// Width of a printable text in mm.
pub(crate) fn text_width(text: &str, size: f32, bold: bool) -> f32 {
    let units: u32 = text.chars().map(|c| u32::from(char_width(c, bold))).sum();
    units as f32 / 1000.0 * size * POINT_IN_MM
}

/// The printable text and the font size to fit it into `max_width` mm: the font gets smaller
/// down to `min_size`, then the text is shortened with "…".
pub(crate) fn fit(text: &str, size: f32, min_size: f32, max_width: f32, bold: bool) -> (String, f32) {
    let text = printable(text.trim());
    let width = text_width(&text, size, bold);
    if width <= max_width {
        return (text, size);
    }
    let smaller = size * max_width / width;
    if smaller >= min_size {
        return (text, smaller);
    }
    let mut short: Vec<char> = text.chars().collect();
    while !short.is_empty() {
        short.pop();
        let candidate: String = short.iter().collect::<String>().trim_end().to_string() + "…";
        if text_width(&candidate, min_size, bold) <= max_width {
            return (candidate, min_size);
        }
    }
    (String::new(), min_size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_the_fonts_do_not_know_are_replaced() {
        assert_eq!(printable("Łukasz Müller-Šimić"), "Lukasz Müller-Šimic");
        assert_eq!(printable("Zoë 李"), "Zoë ?");
    }

    #[test]
    fn widths_follow_the_font_metrics() {
        // "W" is 944, "i" 222 thousandths of the size; 10 pt are 3.53 mm
        assert!((text_width("W", 10.0, false) - 3.33).abs() < 0.01);
        assert!(text_width("iiii", 10.0, false) < text_width("WW", 10.0, false));
        assert!(text_width("Name", 10.0, true) > text_width("Name", 10.0, false));
    }

    #[test]
    fn long_texts_get_smaller_then_shorter() {
        assert_eq!(fit("Anna", 10.0, 7.0, 30.0, false), ("Anna".to_string(), 10.0));
        let (text, size) = fit("Annegret Müller", 10.0, 7.0, 20.0, false);
        assert_eq!(text, "Annegret Müller", "{size}");
        assert!((7.0..10.0).contains(&size), "{size}");
        assert!(text_width(&text, size, false) <= 20.0 + 1e-3);
        let (text, size) = fit("Annegret Müller-Lüdenscheidt von Hohenzollern", 10.0, 7.0, 25.0, false);
        assert!(text.ends_with('…'));
        assert_eq!(size, 7.0);
        assert!(text_width(&text, size, false) <= 25.0);
    }
}
