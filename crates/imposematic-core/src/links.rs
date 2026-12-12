// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::MM_TO_PT;
use crate::config::BleedMode;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PageLink {
    Page { path: PathBuf, page: usize },
    Blank,
}

impl PageLink {
    pub fn path(&self) -> Option<&Path> {
        match self {
            PageLink::Page { path, .. } => Some(path),
            PageLink::Blank => None,
        }
    }

    pub fn source_page(&self) -> Option<usize> {
        match self {
            PageLink::Page { page, .. } => Some(*page),
            PageLink::Blank => None,
        }
    }

    pub fn is_blank(&self) -> bool {
        matches!(self, PageLink::Blank)
    }

    pub fn all_pages(path: &Path, count: usize) -> Vec<PageLink> {
        (1..=count)
            .map(|page| PageLink::Page {
                path: path.to_path_buf(),
                page,
            })
            .collect()
    }
}

pub fn linked_files(links: &[PageLink]) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = Vec::new();
    for path in links.iter().filter_map(PageLink::path) {
        if !files.iter().any(|f| f == path) {
            files.push(path.to_path_buf());
        }
    }
    files
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageInfo {
    pub trim_width_pt: f64,
    pub trim_height_pt: f64,
    pub bleed_pt: f64,
    pub min_bleed_pt: f64,
}

impl PageInfo {
    pub fn width_mm(&self) -> f64 {
        self.trim_width_pt / MM_TO_PT
    }
    pub fn height_mm(&self) -> f64 {
        self.trim_height_pt / MM_TO_PT
    }
    pub fn bleed_mm(&self) -> f64 {
        self.bleed_pt / MM_TO_PT
    }
}

pub const FORMAT_TOLERANCE_MM: f64 = 0.2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReferenceGeometry {
    pub trim_width_pt: f64,
    pub trim_height_pt: f64,
    pub auto_bleed_pt: f64,
}

impl ReferenceGeometry {
    pub fn bleed_pt(&self, mode: BleedMode) -> f64 {
        match mode {
            BleedMode::Auto => self.auto_bleed_pt,
            BleedMode::Off => 0.0,
            BleedMode::Manual(mm) => (mm * MM_TO_PT).max(0.0),
        }
    }

    pub fn trim_size_mm(&self) -> (f64, f64) {
        (
            self.trim_width_pt / MM_TO_PT,
            self.trim_height_pt / MM_TO_PT,
        )
    }

    pub fn auto_bleed_mm(&self) -> f64 {
        self.auto_bleed_pt / MM_TO_PT
    }

    pub fn fit_scale(&self, page: &PageInfo) -> f64 {
        if page.trim_width_pt <= 0.0 || page.trim_height_pt <= 0.0 {
            return 1.0;
        }
        (self.trim_width_pt / page.trim_width_pt).min(self.trim_height_pt / page.trim_height_pt)
    }

    pub fn format_differs(&self, page: &PageInfo) -> bool {
        let tolerance = FORMAT_TOLERANCE_MM * MM_TO_PT;
        (page.trim_width_pt - self.trim_width_pt).abs() > tolerance
            || (page.trim_height_pt - self.trim_height_pt).abs() > tolerance
    }
}

pub fn reference_geometry(pages: &[PageInfo]) -> Option<ReferenceGeometry> {
    if pages.is_empty() {
        return None;
    }
    let tolerance = FORMAT_TOLERANCE_MM * MM_TO_PT;
    let mut formats: Vec<(f64, f64, usize)> = Vec::new();
    for page in pages {
        if let Some(entry) = formats.iter_mut().find(|(w, h, _)| {
            (w - page.trim_width_pt).abs() <= tolerance
                && (h - page.trim_height_pt).abs() <= tolerance
        }) {
            entry.2 += 1;
        } else {
            formats.push((page.trim_width_pt, page.trim_height_pt, 1));
        }
    }
    let mut format = formats[0];
    for candidate in &formats[1..] {
        if candidate.2 > format.2 {
            format = *candidate;
        }
    }
    let fitted = ReferenceGeometry {
        trim_width_pt: format.0,
        trim_height_pt: format.1,
        auto_bleed_pt: 0.0,
    };
    let bleed = pages
        .iter()
        .map(|p| p.bleed_pt * fitted.fit_scale(p))
        .fold(0.0_f64, f64::max);
    Some(ReferenceGeometry {
        auto_bleed_pt: bleed,
        ..fitted
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PageDeviation {
    Format { scale: f64 },
    BleedMissing { have_mm: f64, need_mm: f64 },
}

pub fn deviations(
    page: &PageInfo,
    reference: &ReferenceGeometry,
    mode: BleedMode,
) -> Vec<PageDeviation> {
    let mut result = Vec::new();
    let scale = reference.fit_scale(page);
    if reference.format_differs(page) {
        result.push(PageDeviation::Format { scale });
    }
    let sheet_bleed = reference.bleed_pt(mode);
    let own = page.bleed_pt * scale;
    if mode != BleedMode::Off && own < sheet_bleed - 0.1 * MM_TO_PT {
        result.push(PageDeviation::BleedMissing {
            have_mm: own / MM_TO_PT,
            need_mm: sheet_bleed / MM_TO_PT,
        });
    }
    result
}

pub fn moving_elements<T: Clone>(list: &[T], indices: &[usize], destination: usize) -> Vec<T> {
    let valid: BTreeSet<usize> = indices
        .iter()
        .copied()
        .filter(|&i| i < list.len())
        .collect();
    if valid.is_empty() {
        return list.to_vec();
    }
    let moved: Vec<T> = valid.iter().map(|&i| list[i].clone()).collect();
    let target = destination.min(list.len());
    let insert_at = target - valid.iter().filter(|&&i| i < target).count();
    let mut rest: Vec<T> = list
        .iter()
        .enumerate()
        .filter(|(i, _)| !valid.contains(i))
        .map(|(_, v)| v.clone())
        .collect();
    rest.splice(insert_at..insert_at, moved);
    rest
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputSpec {
    Blank,
    File {
        path: PathBuf,
        range: Option<String>,
    },
}

pub fn parse_input(text: &str, exists: impl Fn(&Path) -> bool) -> InputSpec {
    if text == "leer" || text == "blank" {
        return InputSpec::Blank;
    }
    let whole = || InputSpec::File {
        path: PathBuf::from(text),
        range: None,
    };
    if exists(Path::new(text)) {
        return whole();
    }
    let Some((path, range)) = text.rsplit_once(':') else {
        return whole();
    };
    if range.is_empty() || !range.chars().all(|c| c.is_ascii_digit() || c == '-') {
        return whole();
    }
    InputSpec::File {
        path: PathBuf::from(path),
        range: Some(range.to_string()),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RangeError {
    Unreadable,
    OutOfBounds { page_count: usize },
}

impl fmt::Display for RangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RangeError::Unreadable => f.write_str("Seitenbereich nicht lesbar"),
            RangeError::OutOfBounds { page_count } => {
                write!(f, "Seitenbereich außerhalb der Datei ({page_count} Seiten)")
            }
        }
    }
}

pub fn page_numbers(range: &str, page_count: usize) -> Result<Vec<usize>, RangeError> {
    let parts: Vec<&str> = range.split('-').collect();
    if parts.len() > 2 {
        return Err(RangeError::Unreadable);
    }
    let first: usize = parts[0].parse().map_err(|_| RangeError::Unreadable)?;
    let last: usize = match parts.get(1) {
        None => first,
        Some(&"") => page_count,
        Some(text) => text.parse().map_err(|_| RangeError::Unreadable)?,
    };
    if first < 1 || last < 1 || first > page_count || last > page_count {
        return Err(RangeError::OutOfBounds { page_count });
    }
    Ok(if first <= last {
        (first..=last).collect()
    } else {
        (last..=first).rev().collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(w: f64, h: f64, bleed: f64) -> PageInfo {
        PageInfo {
            trim_width_pt: w * MM_TO_PT,
            trim_height_pt: h * MM_TO_PT,
            bleed_pt: bleed * MM_TO_PT,
            min_bleed_pt: bleed * MM_TO_PT,
        }
    }

    #[test]
    fn test_moving_elements() {
        let list = ["a", "b", "c", "d", "e"];
        assert_eq!(moving_elements(&list, &[1], 4), ["a", "c", "d", "b", "e"]);
        assert_eq!(moving_elements(&list, &[3], 0), ["d", "a", "b", "c", "e"]);
        assert_eq!(moving_elements(&list, &[0], 5), ["b", "c", "d", "e", "a"]);
        assert_eq!(moving_elements(&list, &[2], 2), list);
        assert_eq!(moving_elements(&list, &[2], 3), list);
        assert_eq!(
            moving_elements(&list, &[0, 3], 2),
            ["b", "a", "d", "c", "e"]
        );
        assert_eq!(moving_elements(&list, &[9], 1), list);
        assert_eq!(moving_elements(&list, &[0], 99), ["b", "c", "d", "e", "a"]);
    }

    #[test]
    fn test_reference_geometry() {
        let a5 = info(148.0, 210.0, 3.0);
        let a4 = info(210.0, 297.0, 3.0);
        assert_eq!(reference_geometry(&[]), None);
        let uniform = reference_geometry(&[a5, a5, a5]).unwrap();
        assert_eq!(uniform.trim_width_pt, a5.trim_width_pt);
        assert_eq!(uniform.trim_height_pt, a5.trim_height_pt);
        assert_eq!(uniform.auto_bleed_pt, a5.bleed_pt);
        let majority = reference_geometry(&[a4, a5, a5]).unwrap();
        assert!((majority.trim_size_mm().0 - 148.0).abs() < 0.01);
        let tie = reference_geometry(&[a4, a5]).unwrap();
        assert!((tie.trim_size_mm().0 - 210.0).abs() < 0.01);
        let near =
            reference_geometry(&[a4, info(148.0, 210.0, 0.0), info(148.1, 210.1, 0.0)]).unwrap();
        assert!((near.trim_size_mm().0 - 148.0).abs() < 0.01);
        assert_eq!(near.trim_width_pt, 148.0 * MM_TO_PT);
        let bleeds = reference_geometry(&[
            info(148.0, 210.0, 3.0),
            info(148.0, 210.0, 0.0),
            info(148.0, 210.0, 0.0),
        ])
        .unwrap();
        assert!((bleeds.auto_bleed_mm() - 3.0).abs() < 1e-9);
        let fitted =
            reference_geometry(&[info(148.0, 210.0, 0.0), info(148.0, 210.0, 0.0), a4]).unwrap();
        assert!((fitted.auto_bleed_mm() - 3.0 * 148.0 / 210.0).abs() < 1e-6);

        let reference = reference_geometry(&[a5, a5, a4]).unwrap();
        assert_eq!(reference.bleed_pt(BleedMode::Off), 0.0);
        assert!((reference.bleed_pt(BleedMode::Manual(5.0)) - 5.0 * MM_TO_PT).abs() < 1e-9);
        assert_eq!(reference.bleed_pt(BleedMode::Auto), a5.bleed_pt);
        assert!(deviations(&a5, &reference, BleedMode::Auto).is_empty());
        let scaled = deviations(&a4, &reference, BleedMode::Auto);
        assert_eq!(scaled.len(), 2);
        match scaled[0] {
            PageDeviation::Format { scale } => assert!((scale - 148.0 / 210.0).abs() < 1e-6),
            _ => panic!("Formatabweichung erwartet"),
        }
        match scaled[1] {
            PageDeviation::BleedMissing { have_mm, need_mm } => {
                assert!((have_mm - 3.0 * 148.0 / 210.0).abs() < 0.01);
                assert!((need_mm - 3.0).abs() < 0.01);
            }
            _ => panic!("fehlender Anschnitt erwartet"),
        }
        let none = info(148.0, 210.0, 0.0);
        let missing = deviations(&none, &reference, BleedMode::Auto);
        assert_eq!(missing.len(), 1);
        assert!(matches!(
            missing[0],
            PageDeviation::BleedMissing { have_mm, need_mm }
                if have_mm == 0.0 && (need_mm - 3.0).abs() < 1e-9
        ));
        assert!(deviations(&none, &reference, BleedMode::Off).is_empty());
        let generous = info(148.0, 210.0, 5.0);
        assert!(deviations(&generous, &reference, BleedMode::Manual(3.0)).is_empty());
        let grown = reference_geometry(&[a5, a5, generous]).unwrap();
        assert!((grown.auto_bleed_mm() - 5.0).abs() < 1e-9);
    }

    #[test]
    fn test_parse_input() {
        let none = |_: &Path| false;
        assert_eq!(parse_input("leer", none), InputSpec::Blank);
        assert_eq!(parse_input("blank", none), InputSpec::Blank);
        assert_eq!(
            parse_input("buch.pdf", none),
            InputSpec::File {
                path: "buch.pdf".into(),
                range: None
            }
        );
        assert_eq!(
            parse_input("buch.pdf:3-10", none),
            InputSpec::File {
                path: "buch.pdf".into(),
                range: Some("3-10".into())
            }
        );
        assert_eq!(
            parse_input("buch.pdf:5-", none),
            InputSpec::File {
                path: "buch.pdf".into(),
                range: Some("5-".into())
            }
        );
        assert_eq!(
            parse_input(r"C:\druck\buch.pdf", none),
            InputSpec::File {
                path: r"C:\druck\buch.pdf".into(),
                range: None
            }
        );
        assert_eq!(
            parse_input(r"C:\druck\buch.pdf:2", none),
            InputSpec::File {
                path: r"C:\druck\buch.pdf".into(),
                range: Some("2".into())
            }
        );
        assert_eq!(
            parse_input("datei:3", |p: &Path| p == Path::new("datei:3")),
            InputSpec::File {
                path: "datei:3".into(),
                range: None
            }
        );
    }

    #[test]
    fn test_page_numbers() {
        assert_eq!(page_numbers("3", 10), Ok(vec![3]));
        assert_eq!(page_numbers("3-6", 10), Ok(vec![3, 4, 5, 6]));
        assert_eq!(page_numbers("6-3", 10), Ok(vec![6, 5, 4, 3]));
        assert_eq!(page_numbers("8-", 10), Ok(vec![8, 9, 10]));
        assert_eq!(
            page_numbers("0-3", 10),
            Err(RangeError::OutOfBounds { page_count: 10 })
        );
        assert_eq!(
            page_numbers("3-11", 10),
            Err(RangeError::OutOfBounds { page_count: 10 })
        );
        assert_eq!(page_numbers("-3", 10), Err(RangeError::Unreadable));
        assert_eq!(page_numbers("1-2-3", 10), Err(RangeError::Unreadable));
    }
}
