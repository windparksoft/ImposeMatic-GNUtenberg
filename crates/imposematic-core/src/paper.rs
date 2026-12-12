// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::sync::OnceLock;

use crate::i18n::{self, texts};

#[derive(Debug, Clone, PartialEq)]
pub struct PaperFormat {
    pub id: String,
    pub name: String,
    pub short_mm: f64,
    pub long_mm: f64,
}

impl PaperFormat {
    fn named(id: &str, name: &str, short_mm: f64, long_mm: f64) -> Self {
        PaperFormat {
            id: id.to_string(),
            name: name.to_string(),
            short_mm,
            long_mm,
        }
    }

    pub fn area_mm2(&self) -> f64 {
        self.short_mm * self.long_mm
    }

    pub fn sized(prefix: &str, a_mm: f64, b_mm: f64) -> Self {
        let short = a_mm.min(b_mm);
        let long = a_mm.max(b_mm);
        let id_text = |v: f64| {
            if v == v.round() {
                format!("{}", v as i64)
            } else {
                format!("{v:.1}")
            }
        };
        PaperFormat {
            id: format!("{prefix}.{}x{}", id_text(short), id_text(long)),
            name: format!(
                "{} × {}",
                i18n::short_decimal(short),
                i18n::short_decimal(long)
            ),
            short_mm: short,
            long_mm: long,
        }
    }

    pub fn sized_from_id(id: &str) -> Option<Self> {
        let (prefix, sizes) = id.split_once('.')?;
        let (a, b) = sizes.split_once('x')?;
        let a: f64 = a.parse().ok()?;
        let b: f64 = b.parse().ok()?;
        (a > 0.0 && b > 0.0).then(|| PaperFormat::sized(prefix, a, b))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PaperFormatGroup {
    pub id: &'static str,
    pub formats: Vec<PaperFormat>,
}

impl PaperFormatGroup {
    pub fn title(&self) -> String {
        texts::format_group(self.id)
    }
}

pub const OTHER_GROUP_ID: &str = "other";
pub const CUSTOM_PREFIX: &str = "custom";
pub const FACTORY_SELECTION: [&str; 5] = ["din.a6", "din.a5", "din.a4", "din.a3", "din.sra3"];

pub fn groups() -> &'static [PaperFormatGroup] {
    static GROUPS: OnceLock<Vec<PaperFormatGroup>> = OnceLock::new();
    GROUPS.get_or_init(|| {
        let f = PaperFormat::named;
        vec![
            PaperFormatGroup {
                id: "din",
                formats: vec![
                    f("din.a6", "A6", 105.0, 148.0),
                    f("din.a5", "A5", 148.0, 210.0),
                    f("din.a4", "A4", 210.0, 297.0),
                    f("din.a3", "A3", 297.0, 420.0),
                    f("din.sra3", "SRA3", 320.0, 450.0),
                    f("din.a2", "A2", 420.0, 594.0),
                    f("din.a1", "A1", 594.0, 841.0),
                ],
            },
            PaperFormatGroup {
                id: "iso-b",
                formats: vec![
                    f("iso.b6", "B6", 125.0, 176.0),
                    f("iso.b5", "B5", 176.0, 250.0),
                    f("iso.b4", "B4", 250.0, 353.0),
                    f("iso.b3", "B3", 353.0, 500.0),
                    f("iso.b2", "B2", 500.0, 707.0),
                    f("iso.b1", "B1", 707.0, 1000.0),
                ],
            },
            PaperFormatGroup {
                id: "jis",
                formats: vec![
                    f("jis.b6", "JIS B6", 128.0, 182.0),
                    f("jis.b5", "JIS B5", 182.0, 257.0),
                    f("jis.b4", "JIS B4", 257.0, 364.0),
                    f("jis.b3", "JIS B3", 364.0, 515.0),
                    f("jis.b2", "JIS B2", 515.0, 728.0),
                    f("jis.b1", "JIS B1", 728.0, 1030.0),
                    f("jis.kiku5", "Kiku 5", 151.0, 227.0),
                    f("jis.kiku4", "Kiku 4", 227.0, 306.0),
                ],
            },
            PaperFormatGroup {
                id: "us",
                formats: vec![
                    f("us.letter", "Letter", 215.9, 279.4),
                    f("us.legal", "Legal", 215.9, 355.6),
                    f("us.ledger", "Ledger", 279.4, 431.8),
                ],
            },
            PaperFormatGroup {
                id: OTHER_GROUP_ID,
                formats: [
                    (350.0, 500.0),
                    (500.0, 700.0),
                    (630.0, 880.0),
                    (640.0, 900.0),
                    (700.0, 1000.0),
                ]
                .into_iter()
                .map(|(s, l)| PaperFormat::sized(OTHER_GROUP_ID, s, l))
                .collect(),
            },
        ]
    })
}

pub fn all() -> Vec<PaperFormat> {
    groups().iter().flat_map(|g| g.formats.clone()).collect()
}

pub fn factory_formats() -> Vec<PaperFormat> {
    all()
        .into_iter()
        .filter(|f| FACTORY_SELECTION.contains(&f.id.as_str()))
        .collect()
}

pub fn find(name: &str) -> Option<PaperFormat> {
    let wanted = name.trim().to_lowercase();
    all()
        .into_iter()
        .find(|f| f.name.to_lowercase() == wanted || f.id == wanted)
}

#[derive(Debug, Clone, PartialEq)]
pub enum SheetFit {
    Exact(PaperFormat),
    Within(PaperFormat),
    TooLarge(PaperFormat),
}

impl SheetFit {
    pub fn check(
        width_mm: f64,
        height_mm: f64,
        formats: &[PaperFormat],
        tolerance_mm: f64,
    ) -> Option<SheetFit> {
        let short = width_mm.min(height_mm);
        let long = width_mm.max(height_mm);
        let mut by_size: Vec<&PaperFormat> = formats.iter().collect();
        by_size.sort_by(|a, b| {
            (a.area_mm2(), a.long_mm)
                .partial_cmp(&(b.area_mm2(), b.long_mm))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let largest = *by_size.last()?;
        let Some(fit) = by_size
            .iter()
            .find(|f| short <= f.short_mm + tolerance_mm && long <= f.long_mm + tolerance_mm)
        else {
            return Some(SheetFit::TooLarge(largest.clone()));
        };
        let exact = (short - fit.short_mm).abs() <= tolerance_mm
            && (long - fit.long_mm).abs() <= tolerance_mm;
        Some(if exact {
            SheetFit::Exact((*fit).clone())
        } else {
            SheetFit::Within((*fit).clone())
        })
    }

    pub fn hint(&self) -> String {
        match self {
            SheetFit::Exact(f) => f.name.clone(),
            SheetFit::Within(f) => format!("< {}", f.name),
            SheetFit::TooLarge(f) => format!("> {}", f.name),
        }
    }

    pub fn is_too_large(&self) -> bool {
        matches!(self, SheetFit::TooLarge(_))
    }
}

pub const FIT_TOLERANCE_MM: f64 = 0.5;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Language;
    use crate::i18n::test_support::with_language;

    fn formats(ids: &[&str]) -> Vec<PaperFormat> {
        all()
            .into_iter()
            .filter(|f| ids.contains(&f.id.as_str()))
            .collect()
    }

    fn hint(w: f64, h: f64, formats: &[PaperFormat]) -> Option<String> {
        SheetFit::check(w, h, formats, FIT_TOLERANCE_MM).map(|f| f.hint())
    }

    #[test]
    fn test_paper_formats() {
        let _g = with_language(Language::De);
        let ids: Vec<&str> = groups().iter().map(|g| g.id).collect();
        assert_eq!(ids, ["din", "iso-b", "jis", "us", "other"]);
        let titles: Vec<String> = groups().iter().map(|g| g.title()).collect();
        assert_eq!(titles, ["DIN A", "DIN B", "JIS B", "USA", "Sonstige"]);
        let names: Vec<Vec<String>> = groups()
            .iter()
            .map(|g| g.formats.iter().map(|f| f.name.clone()).collect())
            .collect();
        assert_eq!(
            names,
            vec![
                vec!["A6", "A5", "A4", "A3", "SRA3", "A2", "A1"],
                vec!["B6", "B5", "B4", "B3", "B2", "B1"],
                vec![
                    "JIS B6", "JIS B5", "JIS B4", "JIS B3", "JIS B2", "JIS B1", "Kiku 5", "Kiku 4"
                ],
                vec!["Letter", "Legal", "Ledger"],
                vec![
                    "350 × 500",
                    "500 × 700",
                    "630 × 880",
                    "640 × 900",
                    "700 × 1000"
                ],
            ]
        );
        assert_eq!(
            PaperFormat::sized("custom", 280.0, 210.0).id,
            "custom.210x280"
        );
        assert_eq!(
            PaperFormat::sized_from_id("custom.210x280"),
            Some(PaperFormat::sized("custom", 210.0, 280.0))
        );
        assert_eq!(
            PaperFormat::sized("custom", 215.9, 279.4).name,
            "215,9 × 279,4"
        );
        assert_eq!(
            PaperFormat::sized_from_id("custom.215.9x279.4").map(|f| f.long_mm),
            Some(279.4)
        );
        assert_eq!(PaperFormat::sized_from_id("custom"), None);
        assert_eq!(PaperFormat::sized_from_id("custom.0x10"), None);

        let all = all();
        let mut ids: Vec<&str> = all.iter().map(|f| f.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all.len(), "Kennungen eindeutig");
        assert!(all.iter().all(|f| f.short_mm < f.long_mm));
        let factory = factory_formats();
        assert_eq!(
            factory.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
            ["A6", "A5", "A4", "A3", "SRA3"]
        );
        assert_eq!(find("a3").map(|f| f.short_mm), Some(297.0));
        assert_eq!(find("jis b5").map(|f| f.long_mm), Some(257.0));
    }

    #[test]
    fn test_sheet_fit() {
        let factory = factory_formats();
        assert_eq!(hint(210.0, 297.0, &factory).as_deref(), Some("A4"));
        assert_eq!(hint(297.0, 210.0, &factory).as_deref(), Some("A4"));
        assert_eq!(hint(210.4, 297.4, &factory).as_deref(), Some("A4"));
        assert_eq!(hint(200.0, 290.0, &factory).as_deref(), Some("< A4"));
        assert_eq!(hint(211.0, 297.0, &factory).as_deref(), Some("< A3"));
        assert_eq!(hint(310.0, 430.0, &factory).as_deref(), Some("< SRA3"));
        assert_eq!(hint(449.0, 621.0, &factory).as_deref(), Some("> SRA3"));
        assert_eq!(hint(100.0, 460.0, &factory).as_deref(), Some("> SRA3"));
        assert!(
            SheetFit::check(449.0, 621.0, &factory, FIT_TOLERANCE_MM)
                .unwrap()
                .is_too_large()
        );
        assert_eq!(hint(210.0, 297.0, &[]), None);

        let mixed = formats(&["din.a3", "jis.kiku4", "us.legal"]);
        assert_eq!(hint(220.0, 300.0, &mixed).as_deref(), Some("< Kiku 4"));
        assert_eq!(hint(216.0, 350.0, &mixed).as_deref(), Some("< Legal"));
        assert_eq!(hint(400.0, 500.0, &mixed).as_deref(), Some("> A3"));
        let reversed: Vec<PaperFormat> = mixed.iter().rev().cloned().collect();
        assert_eq!(hint(220.0, 300.0, &reversed).as_deref(), Some("< Kiku 4"));
        assert_eq!(
            hint(255.0, 360.0, &formats(&["iso.b4"])).as_deref(),
            Some("> B4")
        );
        assert_eq!(
            hint(255.0, 360.0, &formats(&["jis.b4"])).as_deref(),
            Some("< JIS B4")
        );
    }
}
