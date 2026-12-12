// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use crate::i18n::texts;
use crate::layout::Face;

pub fn roman_numeral(number: i64) -> String {
    if number <= 0 {
        return number.to_string();
    }
    const SYMBOLS: [(i64, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut rest = number;
    let mut result = String::new();
    for (value, symbol) in SYMBOLS {
        while rest >= value {
            result.push_str(symbol);
            rest -= value;
        }
    }
    result
}

pub fn print_sheet_label(number: usize, total: usize) -> String {
    texts::print_sheet(number, total)
}

pub fn signature_sheet_label(signature: Option<usize>, sheet: usize, total: usize) -> String {
    let bogen =
        texts::sheet_in_signature(&roman_numeral(sheet as i64), &roman_numeral(total as i64));
    match signature {
        Some(number) => format!("{} · {bogen}", texts::signature(number)),
        None => bogen,
    }
}

pub fn leaf_label(number: usize, total: usize) -> String {
    texts::leaf(number, total)
}

pub fn face_label(face: Face) -> String {
    match face {
        Face::Front => texts::front(),
        Face::Back => texts::back(),
    }
}

pub fn sheet_face_label(
    print_sheet: Option<&str>,
    binding: Option<&str>,
    face: Option<Face>,
) -> String {
    let face_name = face.map(face_label);
    let parts: Vec<Option<&str>> = if print_sheet.is_some() {
        vec![print_sheet, face_name.as_deref(), binding]
    } else {
        vec![binding, face_name.as_deref()]
    };
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Language;
    use crate::i18n::test_support::with_language;

    #[test]
    fn test_roman_numerals() {
        let first: Vec<String> = (1..=10).map(roman_numeral).collect();
        assert_eq!(
            first,
            ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"]
        );
        let more: Vec<String> = [14, 40, 49, 90].into_iter().map(roman_numeral).collect();
        assert_eq!(more, ["XIV", "XL", "XLIX", "XC"]);
        assert_eq!(roman_numeral(0), "0");
    }

    #[test]
    fn test_sheet_labels() {
        let _g = with_language(Language::De);
        assert_eq!(
            sheet_face_label(
                Some(&print_sheet_label(7, 10)),
                Some(&signature_sheet_label(Some(2), 3, 4)),
                Some(Face::Front)
            ),
            "Druckbogen 7 von 10 · Vorderseite · Signatur 2 · Bogen III von IV"
        );
        assert_eq!(
            sheet_face_label(Some(&print_sheet_label(3, 5)), None, Some(Face::Back)),
            "Druckbogen 3 von 5 · Rückseite"
        );
        assert_eq!(
            sheet_face_label(Some(&print_sheet_label(7, 40)), None, None),
            "Druckbogen 7 von 40"
        );
        assert_eq!(
            sheet_face_label(
                None,
                Some(&signature_sheet_label(Some(2), 3, 4)),
                Some(Face::Back)
            ),
            "Signatur 2 · Bogen III von IV · Rückseite"
        );
        assert_eq!(
            sheet_face_label(
                None,
                Some(&signature_sheet_label(None, 3, 5)),
                Some(Face::Front)
            ),
            "Bogen III von V · Vorderseite"
        );
        assert_eq!(
            sheet_face_label(None, Some(&leaf_label(7, 40)), Some(Face::Front)),
            "Blatt 7 von 40 · Vorderseite"
        );
    }

    #[test]
    fn test_sheet_labels_translated() {
        let _g = with_language(Language::En);
        assert_eq!(
            sheet_face_label(
                Some(&print_sheet_label(7, 10)),
                Some(&signature_sheet_label(Some(2), 3, 4)),
                Some(Face::Front)
            ),
            "Press sheet 7 of 10 · Front · Signature 2 · Sheet III of IV"
        );
        drop(_g);
        let _g = with_language(Language::Ja);
        assert_eq!(
            sheet_face_label(
                Some(&print_sheet_label(7, 10)),
                Some(&signature_sheet_label(Some(2), 3, 4)),
                Some(Face::Front)
            ),
            "印刷用紙 7 / 10 · 表面 · 折丁 2 · シート III / IV"
        );
    }
}
