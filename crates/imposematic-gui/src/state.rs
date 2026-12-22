// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::ops::{Deref, DerefMut};

use imposematic_core::i18n::{self, texts};
use imposematic_core::layout::{
    DEFAULT_SIGNATURE_SIZE, GridMode, auto_split_signatures, build_cross_fold_layout,
    build_preview_sheets, grid_assignments, pad_to_multiple_of_eight, pad_to_scheme,
    resolve_signatures,
};
use imposematic_core::paper::{self, FIT_TOLERANCE_MM, PaperFormat, SheetFit};
use imposematic_core::project::{PaperMode, ProjectMode, ProjectSettings, parse_decimal};
use imposematic_core::{BindingStyle, DocumentInfo, FoldScheme, ImpositionConfig, SheetMetrics};

pub use imposematic_core::layout::MAX_GRID;
pub use imposematic_core::project::BleedChoice;

use crate::texts as t;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Zine,
    Sewn,
    Perfect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaperChoice {
    Auto,
    Format(String),
    Custom,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Settings(pub ProjectSettings);

impl Deref for Settings {
    type Target = ProjectSettings;
    fn deref(&self) -> &ProjectSettings {
        &self.0
    }
}

impl DerefMut for Settings {
    fn deref_mut(&mut self) -> &mut ProjectSettings {
        &mut self.0
    }
}

impl Settings {
    pub fn shown(settings: ProjectSettings) -> Self {
        Settings(settings.with_decimal_separator(i18n::decimal_separator()))
    }

    pub fn stored(&self) -> ProjectSettings {
        self.0.clone().with_decimal_separator(',')
    }

    pub fn follow_language(&mut self) {
        self.0 = std::mem::take(&mut self.0).with_decimal_separator(i18n::decimal_separator());
    }
}

pub fn find_format(id: &str) -> Option<PaperFormat> {
    paper::find(id).or_else(|| {
        id.strip_prefix(paper::CUSTOM_PREFIX)
            .filter(|rest| rest.starts_with('.'))
            .and_then(|_| PaperFormat::sized_from_id(id))
    })
}

pub fn paper_choices(settings: &Settings, selected: &[PaperFormat]) -> Vec<PaperFormat> {
    let mut formats = selected.to_vec();
    if let Some(current) = settings.paper_format()
        && !formats.iter().any(|f| f.id == current.id)
    {
        formats.push(current);
    }
    formats
}

impl Settings {
    pub fn mode(&self) -> Mode {
        match (self.0.mode, self.0.book_binding) {
            (ProjectMode::Zine, _) => Mode::Zine,
            (ProjectMode::Buch, BindingStyle::Perfect) => Mode::Perfect,
            (ProjectMode::Buch, _) => Mode::Sewn,
        }
    }

    pub fn set_mode(&mut self, mode: Mode, page_count: usize) {
        if self.mode() == mode {
            return;
        }
        match mode {
            Mode::Zine => self.0.mode = ProjectMode::Zine,
            Mode::Sewn => {
                self.0.mode = ProjectMode::Buch;
                self.0.book_binding = BindingStyle::Saddle;
            }
            Mode::Perfect => {
                self.0.mode = ProjectMode::Buch;
                self.0.book_binding = BindingStyle::Perfect;
            }
        }
        self.fit_signatures_to_scheme(page_count);
    }

    fn fit_signatures_to_scheme(&mut self, page_count: usize) {
        let multiple = self.page_multiple();
        if self.signatures.iter().all(|s| s.is_multiple_of(multiple)) {
            return;
        }
        if self.signatures_touched {
            let scheme = self.effective_fold_scheme();
            for size in &mut self.signatures {
                *size = pad_to_scheme(*size, scheme);
            }
        } else {
            self.auto_split(page_count);
        }
    }

    pub fn follow_new_document(&mut self, page_count: usize) {
        self.signatures_touched = false;
        self.split_penultimate = false;
        self.auto_split(page_count);
    }

    pub fn bleed_mode(&self) -> imposematic_core::BleedMode {
        use imposematic_core::BleedMode;
        match self.bleed_choice {
            BleedChoice::Auto => BleedMode::Auto,
            BleedChoice::Off => BleedMode::Off,
            BleedChoice::Manual => parse_decimal(&self.manual_bleed_text)
                .filter(|v| *v >= 0.0)
                .map_or(BleedMode::Auto, BleedMode::Manual),
        }
    }

    pub fn paper_format(&self) -> Option<PaperFormat> {
        if self.paper_mode != PaperMode::Format {
            return None;
        }
        find_format(&self.paper_format_id).or_else(|| {
            (self.paper_short_mm > 0.0 && self.paper_long_mm > 0.0).then(|| PaperFormat {
                id: self.paper_format_id.clone(),
                name: self.paper_format_name.clone(),
                short_mm: self.paper_short_mm,
                long_mm: self.paper_long_mm,
            })
        })
    }

    pub fn set_paper(&mut self, format: Option<&PaperFormat>) {
        match format {
            Some(format) => {
                self.paper_mode = PaperMode::Format;
                self.paper_format_id = format.id.clone();
                self.paper_format_name = format.name.clone();
                self.paper_short_mm = format.short_mm;
                self.paper_long_mm = format.long_mm;
            }
            None => self.paper_mode = PaperMode::Auto,
        }
    }

    pub fn paper_choice(&self) -> PaperChoice {
        match self.paper_mode {
            PaperMode::Auto => PaperChoice::Auto,
            PaperMode::Format => PaperChoice::Format(self.paper_format_id.clone()),
            PaperMode::Custom => PaperChoice::Custom,
        }
    }

    pub fn set_paper_choice(&mut self, choice: &PaperChoice) {
        match choice {
            PaperChoice::Auto => self.set_paper(None),
            PaperChoice::Format(id) => {
                if let Some(format) = find_format(id) {
                    self.set_paper(Some(&format));
                }
            }
            PaperChoice::Custom => self.paper_mode = PaperMode::Custom,
        }
    }

    pub fn grid_auto_available(&self) -> bool {
        self.paper_mode != PaperMode::Auto
    }

    pub fn grid_counts_itself(&self) -> bool {
        self.grid_mode != GridMode::Off && self.grid_auto && self.grid_auto_available()
    }

    pub fn set_grid(&mut self, columns: usize, rows: usize) {
        self.grid_columns = columns.clamp(1, MAX_GRID);
        self.grid_rows = rows.clamp(1, MAX_GRID);
    }

    pub fn signature_size(&self) -> usize {
        self.signature_size_text
            .trim()
            .parse()
            .ok()
            .filter(|v| *v > 0)
            .unwrap_or(DEFAULT_SIGNATURE_SIZE)
    }

    pub fn set_signature_size(&mut self, size: usize) {
        self.signature_size_text = size.to_string();
    }

    pub fn auto_split(&mut self, page_count: usize) {
        if page_count == 0 {
            if let Ok(list) =
                auto_split_signatures(page_count, self.signature_size(), self.fold_scheme)
            {
                self.signatures = list;
                self.signatures_touched = false;
            }
            return;
        }
        let mut fresh = self.0.clone();
        fresh.signatures.clear();
        fresh.signatures_touched = false;
        self.signatures = fresh.signatures_for(page_count);
        self.signatures_touched = false;
    }

    pub fn auto_split_button(&mut self, page_count: usize) {
        let multiple = self.page_multiple();
        if !self.signature_size().is_multiple_of(multiple) {
            self.set_signature_size(multiple);
        }
        self.split_penultimate = true;
        self.auto_split(page_count);
    }

    pub fn set_fold_scheme(&mut self, scheme: FoldScheme, page_count: Option<usize>) {
        if self.fold_scheme == scheme {
            return;
        }
        self.fold_scheme = scheme;
        if let Some(pages) = page_count
            && !self.signatures_touched
        {
            self.auto_split(pages);
        }
    }

    pub fn prints_marks(&self) -> bool {
        let perfect = self.mode() == Mode::Perfect;
        self.crop_marks || (self.fold_marks && !perfect) || (self.fold_cross && self.has_head_gap())
    }

    pub fn has_head_gap(&self) -> bool {
        self.effective_fold_scheme() == FoldScheme::Cross
    }

    pub fn page_multiple(&self) -> usize {
        self.effective_fold_scheme().page_multiple()
    }

    pub fn add_signature(&mut self) {
        let size = self.page_multiple();
        self.signatures.push(size);
        self.signatures_touched = true;
    }

    pub fn remove_signature(&mut self, index: usize) {
        if index < self.signatures.len() {
            self.signatures.remove(index);
            self.signatures_touched = true;
        }
    }

    pub fn set_signature(&mut self, index: usize, size: usize) {
        if let Some(slot) = self.signatures.get_mut(index)
            && *slot != size
        {
            *slot = size;
            self.signatures_touched = true;
        }
    }

    pub fn move_signature(&mut self, from: usize, to: usize) {
        if from >= self.signatures.len() || to > self.signatures.len() || from == to {
            return;
        }
        let value = self.signatures.remove(from);
        let to = if to > from { to - 1 } else { to };
        let to = to.min(self.signatures.len());
        self.signatures.insert(to, value);
        self.signatures_touched = true;
    }

    fn reference_signature(&self) -> Option<usize> {
        let mut counts = std::collections::BTreeMap::new();
        for &size in &self.signatures {
            *counts.entry(size).or_insert(0usize) += 1;
        }
        let most = counts.values().copied().max()?;
        counts
            .into_iter()
            .filter(|(_, count)| *count == most)
            .map(|(size, _)| size)
            .max()
    }

    pub fn signature_deviates(&self, index: usize) -> bool {
        match (self.signatures.get(index), self.reference_signature()) {
            (Some(&size), Some(reference)) => size.abs_diff(reference) > self.page_multiple(),
            _ => false,
        }
    }

    pub fn config(&self, page_count: usize) -> Result<ImpositionConfig, String> {
        self.0.to_config(page_count).map_err(|e| e.to_string())
    }
}

pub fn document_summary(info: &DocumentInfo) -> (String, String) {
    let (w, h) = info.trim_size_mm;
    let first = format!(
        "{} · {} × {} mm",
        texts::pages(info.page_count),
        i18n::decimal(w, 0),
        i18n::decimal(h, 0)
    );
    let second = if info.detected_bleed_mm > 0.05 {
        t::bleed_amount(&crate::links::mm_text(info.detected_bleed_mm))
    } else {
        t::no_bleed()
    };
    (first, second)
}

pub fn sheet_size(
    metrics: &SheetMetrics,
    settings: &Settings,
    formats: Option<&[PaperFormat]>,
) -> SheetSize {
    let (w, h) = metrics.print_size_mm();
    let mut text = format!("{} × {} mm", i18n::decimal(w, 0), i18n::decimal(h, 0));
    let mut size = SheetSize {
        text: String::new(),
        content_too_large: false,
        does_not_fit: None,
    };
    let fixed = match settings.paper_mode {
        PaperMode::Auto => None,
        PaperMode::Format => settings.paper_format().map(Some),
        PaperMode::Custom => Some(None),
    };
    match fixed {
        Some(format) => {
            if let Some(format) = format {
                text.push_str(&texts::parenthesized(&format.name));
            }
            size.content_too_large = metrics.overflows;
        }
        None => match formats.and_then(|f| SheetFit::check(w, h, f, FIT_TOLERANCE_MM)) {
            Some(SheetFit::TooLarge(largest)) => size.does_not_fit = Some(largest.name),
            Some(fit) => text.push_str(&texts::parenthesized(&fit.hint())),
            None => {}
        },
    }
    size.text = text;
    size
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetSize {
    pub text: String,
    pub content_too_large: bool,
    pub does_not_fit: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusLine {
    pub text: String,
    pub content_too_large: bool,
    pub does_not_fit: Option<String>,
}

pub fn status_line(
    info: &DocumentInfo,
    settings: &Settings,
    formats: Option<&[PaperFormat]>,
) -> Result<StatusLine, String> {
    let config = settings.config(info.page_count)?;
    let pages = info.page_count;
    let mut parts = vec![texts::pages(pages)];
    let padded;
    let units;
    let perfect = settings.mode() == Mode::Perfect;
    if perfect {
        let leaves = if settings.perfect_front_only {
            pages
        } else {
            pages.div_ceil(2)
        };
        padded = if settings.perfect_front_only {
            pages
        } else {
            leaves * 2
        };
        units = leaves;
        parts.push(format!(
            "{} · {}",
            texts::leaves(leaves),
            t::perfect_binding_part()
        ));
    } else {
        let signatures =
            resolve_signatures(pages, config.single, &config.signatures, config.fold_scheme)
                .map_err(|e| match e {
                    imposematic_core::LayoutError::InsufficientCapacity { total, needed } => {
                        t::assigned(total, needed)
                    }
                    other => other.to_string(),
                })?;
        padded = match config.fold_scheme {
            FoldScheme::Cross => signatures
                .iter()
                .map(|&s| pad_to_multiple_of_eight(s))
                .sum(),
            FoldScheme::Simple => signatures.iter().sum(),
        };
        units = padded / config.fold_scheme.pages_per_sheet();
        parts.push(texts::sheets(units));
        if config.fold_scheme == FoldScheme::Cross {
            parts.push(t::cross_fold_part());
        }
    }
    let front_only = perfect && settings.perfect_front_only;
    if front_only {
        parts.push(t::single_sided());
    }
    let metrics = SheetMetrics::from_info(info, &config);
    let grid = format!("{}×{}", metrics.columns, metrics.rows);
    let cells = (metrics.columns * metrics.rows).max(1);
    let print_sheets = || grid_assignments(units, config.grid.mode, cells).len();
    match config.grid.mode {
        GridMode::Off => {
            if !perfect {
                parts.push(t::double_sided());
            }
        }
        GridMode::NUp => {
            parts.push(format!("{} {grid}", t::n_up()));
            parts.push(texts::print_sheets(print_sheets()));
            parts.push(t::copies(cells));
        }
        GridMode::CutStack => {
            parts.push(format!("{} {grid}", t::cut_and_stack()));
            parts.push(texts::print_sheets(print_sheets()));
        }
    }
    if padded > pages && !front_only {
        parts.push(t::blanks(padded - pages));
    }
    let size = sheet_size(&metrics, settings, formats);
    parts.push(size.text);
    Ok(StatusLine {
        text: parts.join(" · "),
        content_too_large: size.content_too_large,
        does_not_fit: size.does_not_fit,
    })
}

pub fn grid_size(info: &DocumentInfo, settings: &Settings) -> Option<(usize, usize)> {
    if settings.grid_mode == GridMode::Off {
        return None;
    }
    let config = settings.config(info.page_count).ok()?;
    let metrics = SheetMetrics::from_info(info, &config);
    Some((metrics.columns, metrics.rows))
}

pub fn content_too_large(info: &DocumentInfo, settings: &Settings) -> bool {
    settings
        .config(info.page_count)
        .is_ok_and(|config| SheetMetrics::from_info(info, &config).overflows)
}

pub fn no_head_gap(info: Option<&DocumentInfo>, settings: &Settings) -> bool {
    if !settings.has_head_gap() {
        return false;
    }
    match info.and_then(|info| Some((info, settings.config(info.page_count).ok()?))) {
        Some((info, config)) => {
            SheetMetrics::from_info(info, &config).head_gap < 0.05 * imposematic_core::MM_TO_PT
        }
        None => {
            !settings.head_gap_auto && parse_decimal(&settings.head_gap_text).unwrap_or(0.0) < 0.05
        }
    }
}

pub fn binding_note(page_count: usize, settings: &Settings) -> Option<String> {
    (settings.mode() == Mode::Perfect && !settings.perfect_front_only && page_count % 2 == 1)
        .then(t::odd_page_count)
}

pub fn signature_notes(page_count: Option<usize>, settings: &Settings) -> Vec<String> {
    if settings.mode() != Mode::Sewn {
        return Vec::new();
    }
    let multiple = settings.page_multiple();
    let mut notes = Vec::new();
    if !settings.signature_size().is_multiple_of(multiple) {
        notes.push(t::per_signature_invalid(multiple));
    }
    let fits_scheme = settings
        .signatures
        .iter()
        .all(|size| size.is_multiple_of(multiple));
    if !fits_scheme {
        notes.push(t::cross_needs_eight());
    }
    let allocated = settings
        .signatures
        .iter()
        .fold(0usize, |sum, &size| sum.saturating_add(size));
    if let Some(pages) = page_count.filter(|p| *p > 0)
        && fits_scheme
        && allocated >= pages
    {
        let needed = pages.next_multiple_of(multiple);
        let pad = needed - pages;
        let extra = allocated.saturating_sub(needed);
        let mut parts = Vec::new();
        if pad > 0 {
            parts.push(t::blanks_for_multiple(pad, pages, multiple));
        }
        if extra > 0 {
            parts.push(t::blanks_for_capacity(extra, allocated));
        }
        if !parts.is_empty() {
            let separator = if i18n::language() == i18n::Language::Ja {
                ""
            } else {
                " "
            };
            notes.push(parts.join(separator));
        }
    }
    if (0..settings.signatures.len()).any(|i| settings.signature_deviates(i)) {
        notes.push(t::uneven_signatures(multiple));
    }
    notes
}

#[derive(Debug, Clone, PartialEq)]
pub struct SchemeFace {
    pub rows: usize,
    pub columns: usize,
    pub cells: Vec<(Option<usize>, bool)>,
}

pub fn preview_scheme(
    page_count: usize,
    settings: &Settings,
    limit: usize,
) -> Vec<(SchemeFace, SchemeFace)> {
    let Ok(config) = settings.config(page_count) else {
        return Vec::new();
    };
    match settings.mode() {
        Mode::Perfect => {
            let face = |p| SchemeFace {
                rows: 1,
                columns: 1,
                cells: vec![(p, false)],
            };
            let page = |p: usize| (p <= page_count).then_some(p);
            if settings.perfect_front_only {
                (1..=page_count.min(limit))
                    .map(|p| (face(Some(p)), face(None)))
                    .collect()
            } else {
                (0..page_count.div_ceil(2).min(limit))
                    .map(|j| (face(page(2 * j + 1)), face(page(2 * j + 2))))
                    .collect()
            }
        }
        Mode::Zine | Mode::Sewn => {
            let Ok(signatures) = resolve_signatures(
                page_count,
                config.single,
                &config.signatures,
                config.fold_scheme,
            ) else {
                return Vec::new();
            };
            match config.fold_scheme {
                FoldScheme::Simple => {
                    build_preview_sheets(&signatures, page_count, config.right_to_left)
                        .into_iter()
                        .take(limit)
                        .map(|s| {
                            let face = |l, r| SchemeFace {
                                rows: 1,
                                columns: 2,
                                cells: vec![(l, false), (r, false)],
                            };
                            (
                                face(s.front_left, s.front_right),
                                face(s.back_left, s.back_right),
                            )
                        })
                        .collect()
                }
                FoldScheme::Cross => {
                    build_cross_fold_layout(&signatures, page_count, config.right_to_left)
                        .into_iter()
                        .take(limit)
                        .map(|s| {
                            let face =
                                |cells: [imposematic_core::layout::CrossCell; 4]| SchemeFace {
                                    rows: 2,
                                    columns: 2,
                                    cells: cells.iter().map(|c| (c.page, c.rotated())).collect(),
                                };
                            (face(s.front), face(s.back))
                        })
                        .collect()
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use imposematic_core::i18n::{Language, with_language_override};

    fn with_mode(mode: Mode) -> Settings {
        let mut settings = Settings::default();
        settings.set_mode(mode, 0);
        settings
    }

    fn a5(pages: usize) -> DocumentInfo {
        DocumentInfo {
            page_count: pages,
            detected_bleed_mm: 0.0,
            trim_size_mm: (148.0, 210.0),
        }
    }

    #[test]
    fn numbers_in_the_language_stored_with_comma() {
        with_language_override(Language::En, || {
            let mut settings = Settings::shown(ProjectSettings::default());
            assert_eq!(settings.thickness_text, "0.0");
            assert_eq!(settings.stored(), ProjectSettings::default());
            settings.thickness_text = "0.15".to_string();
            assert_eq!(settings.config(16).unwrap().thickness_mm, 0.15);
            assert_eq!(settings.stored().thickness_text, "0,15");
            with_language_override(Language::De, || {
                settings.follow_language();
                assert_eq!(settings.thickness_text, "0,15");
            });
        });
    }

    #[test]
    fn settings_and_status() {
        with_language_override(Language::De, || {
            let factory = paper::factory_formats();
            let mut settings = with_mode(Mode::Zine);
            let config = settings.config(14).unwrap();
            assert!(config.single);
            assert_eq!(config.thickness_mm, 0.0);
            assert_eq!(
                status_line(&a5(14), &settings, Some(&factory))
                    .unwrap()
                    .text,
                "14 Seiten · 4 Bögen · doppelseitig · 2 leer · 308 × 222 mm (< A3)"
            );
            settings.fold_scheme = FoldScheme::Cross;
            settings.set_paper(paper::find("din.a3").as_ref());
            assert_eq!(
                status_line(&a5(16), &settings, Some(&factory)).unwrap(),
                StatusLine {
                    text: "16 Seiten · 2 Bögen · Kreuzfalz · doppelseitig · 297 × 420 mm (A3)"
                        .to_string(),
                    content_too_large: true,
                    does_not_fit: None,
                }
            );
            assert!(content_too_large(&a5(16), &settings));
            settings = with_mode(Mode::Sewn);
            settings.signatures = vec![8, 8];
            assert_eq!(
                status_line(&a5(20), &settings, Some(&factory)).unwrap_err(),
                "16 von 20 Seiten zugewiesen, 4 fehlen"
            );
            settings.auto_split(20);
            assert_eq!(settings.signatures, [8, 8, 4]);
            assert_eq!(settings.config(20).unwrap().signatures, [8, 8, 4]);
            assert!(signature_notes(Some(20), &settings).is_empty());
            settings = with_mode(Mode::Perfect);
            assert_eq!(
                status_line(&a5(5), &settings, Some(&factory)).unwrap().text,
                "5 Seiten · 3 Blätter · Klebebindung · 1 leer · 160 × 222 mm (< A4)"
            );
            assert_eq!(
                binding_note(5, &settings).as_deref(),
                Some("1 Leerseite wird ergänzt, weil die Anzahl der Seiten ungerade ist.")
            );
            assert_eq!(binding_note(6, &settings), None);
            settings.thickness_text = "x".to_string();
            assert!(settings.config(6).is_ok());
            settings.set_mode(Mode::Sewn, 8);
            assert_eq!(
                settings.config(6).unwrap_err(),
                "Gültige Papierdicke (mm) eingeben"
            );

            with_language_override(Language::En, || {
                let mut settings = Settings::default();
                settings.auto_split(8);
                assert_eq!(
                    status_line(&a5(8), &settings, Some(&factory)).unwrap().text,
                    "8 pages · 2 sheets · double-sided · 308 × 222 mm (< A3)"
                );
                assert_eq!(
                    document_summary(&a5(8)),
                    ("8 pages · 148 × 210 mm".to_string(), "no bleed".to_string())
                );
            });
        })
    }

    #[test]
    fn format_check_and_grid() {
        imposematic_core::i18n::with_language_override(Language::De, || {
            let mut settings = with_mode(Mode::Zine);
            let a4 = vec![paper::find("din.a4").unwrap()];
            let line = status_line(&a5(8), &settings, Some(&a4)).unwrap();
            assert_eq!(
                line.text,
                "8 Seiten · 2 Bögen · doppelseitig · 308 × 222 mm"
            );
            assert_eq!(line.does_not_fit.as_deref(), Some("A4"));
            assert_eq!(t::does_not_fit("A4"), "passt nicht auf A4");
            for formats in [None, Some(&[][..])] {
                let line = status_line(&a5(8), &settings, formats).unwrap();
                assert_eq!(
                    line.text,
                    "8 Seiten · 2 Bögen · doppelseitig · 308 × 222 mm"
                );
                assert_eq!(line.does_not_fit, None);
            }
            let mut values = crate::preferences::Values::default();
            assert!(values.add_custom_format(320.0, 230.0));
            let line = status_line(&a5(8), &settings, Some(&values.selected_formats())).unwrap();
            assert_eq!(
                line.text,
                "8 Seiten · 2 Bögen · doppelseitig · 308 × 222 mm (< 230 × 320)"
            );
            settings.set_paper(paper::find("din.a3").as_ref());
            settings.grid_mode = GridMode::NUp;
            settings.grid_auto = false;
            settings.set_grid(1, 2);
            assert_eq!(
                status_line(&a5(8), &settings, Some(&a4)).unwrap().text,
                "8 Seiten · 2 Bögen · N-Up 1×2 · 2 Druckbögen · 2 Exemplare · 297 × 420 mm (A3)"
            );
            settings.grid_mode = GridMode::CutStack;
            assert_eq!(
                status_line(&a5(8), &settings, Some(&a4)).unwrap().text,
                "8 Seiten · 2 Bögen · Cut & Stack 1×2 · 1 Druckbogen · 297 × 420 mm (A3)"
            );
        });
    }

    #[test]
    fn signature_list() {
        with_language_override(Language::De, || {
            let mut settings = Settings(ProjectSettings {
                signatures: vec![8, 8, 4],
                ..Default::default()
            });
            settings.add_signature();
            assert_eq!(settings.signatures, [8, 8, 4, 4]);
            settings.move_signature(3, 0);
            assert_eq!(settings.signatures, [4, 8, 8, 4]);
            settings.move_signature(0, 4);
            assert_eq!(settings.signatures, [8, 8, 4, 4]);
            settings.remove_signature(3);
            assert_eq!(settings.signatures, [8, 8, 4]);
            assert_eq!(
                signature_notes(Some(18), &settings),
                [
                    "2 Leerseiten werden ergänzt, weil die Anzahl der Seiten (18) nicht durch 4 teilbar ist."
                ]
            );
            settings.signatures = vec![16, 16, 4];
            assert!(settings.signature_deviates(2));
            assert!(!settings.signature_deviates(0));
            assert!(
                signature_notes(Some(36), &settings)
                    .last()
                    .unwrap()
                    .starts_with("Signaturen sollten sich idealerweise")
            );
            settings.fold_scheme = FoldScheme::Cross;
            settings.set_signature_size(12);
            settings.signatures = vec![8, 12];
            let notes = signature_notes(Some(20), &settings);
            assert_eq!(
            notes[..2],
            [
                "Die Seiten je Signatur müssen ein Vielfaches von 8 sein.".to_string(),
                "Beim Kreuzfalz trägt ein Bogen 8 Seiten, jede Signatur muss ein Vielfaches von 8 sein."
                    .to_string()
            ]
        );
        })
    }

    #[test]
    fn auto_split_penultimate() {
        let mut settings = with_mode(Mode::Sewn);
        settings.auto_split(20);
        assert_eq!(settings.signatures, [8, 8, 4]);
        settings.auto_split_button(20);
        assert!(settings.split_penultimate);
        assert!(!settings.signatures_touched);
        assert_eq!(settings.signatures, [8, 4, 8]);
        settings.auto_split(28);
        assert_eq!(settings.signatures, [8, 8, 4, 8]);
        settings.auto_split(24);
        assert_eq!(settings.signatures, [8, 8, 8]);
        settings.fold_scheme = FoldScheme::Cross;
        settings.set_signature_size(12);
        settings.auto_split_button(20);
        assert_eq!(settings.signature_size(), 8);
        assert_eq!(settings.signatures, [8, 8, 8]);
    }

    #[test]
    fn fold_scheme_follows() {
        let mut settings = with_mode(Mode::Sewn);
        settings.auto_split(20);
        settings.set_fold_scheme(FoldScheme::Cross, Some(20));
        assert_eq!(settings.signatures, [8, 8, 8]);
        assert!(settings.has_head_gap());
        settings.set_fold_scheme(FoldScheme::Simple, Some(20));
        assert_eq!(settings.signatures, [8, 8, 4]);
        assert!(!settings.has_head_gap());
        settings.set_signature(2, 8);
        settings.set_fold_scheme(FoldScheme::Cross, Some(20));
        assert_eq!(settings.signatures, [8, 8, 8]);
        settings.set_signature(0, 16);
        settings.set_fold_scheme(FoldScheme::Simple, Some(20));
        assert_eq!(settings.signatures, [16, 8, 8]);
        settings.fold_scheme = FoldScheme::Cross;
        settings.set_mode(Mode::Perfect, 0);
        assert!(!settings.has_head_gap());
    }

    #[test]
    fn signatures_fit_after_changing_the_binding() {
        let exports = |s: &Settings| status_line(&a5(20), s, None).is_ok();
        let mut settings = with_mode(Mode::Sewn);
        settings.auto_split(20);
        settings.set_mode(Mode::Zine, 20);
        settings.set_fold_scheme(FoldScheme::Cross, Some(20));
        settings.set_mode(Mode::Sewn, 20);
        assert_eq!(settings.signatures, [8, 8, 8]);
        assert!(exports(&settings));
        let mut settings = with_mode(Mode::Sewn);
        settings.set_fold_scheme(FoldScheme::Cross, None);
        settings.set_mode(Mode::Perfect, 0);
        settings.follow_new_document(20);
        settings.set_mode(Mode::Sewn, 20);
        assert_eq!(settings.signatures, [8, 8, 8]);
        assert!(exports(&settings));
        let mut settings = with_mode(Mode::Sewn);
        settings.auto_split(20);
        settings.set_signature(0, 12);
        settings.set_mode(Mode::Zine, 20);
        settings.set_fold_scheme(FoldScheme::Cross, Some(20));
        settings.set_mode(Mode::Sewn, 20);
        assert_eq!(settings.signatures, [16, 8, 8]);
        assert!(settings.signatures_touched && exports(&settings));
        let mut settings = with_mode(Mode::Sewn);
        settings.auto_split(20);
        settings.set_mode(Mode::Zine, 20);
        settings.set_mode(Mode::Sewn, 20);
        assert_eq!(settings.signatures, [8, 8, 4]);
        settings.set_signature(0, 6);
        settings.set_mode(Mode::Sewn, 20);
        assert_eq!(settings.signatures, [6, 8, 4]);
    }

    #[test]
    fn marks_need_distance() {
        let mut settings = with_mode(Mode::Sewn);
        assert!(settings.prints_marks());
        settings.crop_marks = false;
        assert!(settings.prints_marks());
        settings.fold_marks = false;
        assert!(!settings.prints_marks());
        settings.fold_scheme = FoldScheme::Cross;
        assert!(settings.prints_marks());
        settings.fold_cross = false;
        assert!(!settings.prints_marks());
        settings.fold_marks = true;
        settings.fold_cross = true;
        settings.set_mode(Mode::Perfect, 0);
        assert!(!settings.prints_marks());
    }

    #[test]
    fn paper_choice() {
        with_language_override(Language::De, || {
            let factory = paper::factory_formats();
            let mut settings = with_mode(Mode::Zine);
            assert_eq!(settings.paper_choice(), PaperChoice::Auto);
            settings.set_paper_choice(&PaperChoice::Format("din.a3".to_string()));
            assert_eq!(
                settings.paper_choice(),
                PaperChoice::Format("din.a3".to_string())
            );
            assert_eq!(settings.paper_short_mm, 297.0);
            settings.set_paper_choice(&PaperChoice::Format("gibt.es.nicht".to_string()));
            assert_eq!(settings.paper_format_id, "din.a3");
            settings.set_paper_choice(&PaperChoice::Custom);
            assert_eq!(settings.paper_mode, PaperMode::Custom);
            assert_eq!(settings.paper_format(), None);
            assert_eq!(
                status_line(&a5(8), &settings, Some(&factory)).unwrap().text,
                "8 Seiten · 2 Bögen · doppelseitig · 320 × 450 mm"
            );
            settings.paper_width_text = "5".to_string();
            assert_eq!(
                settings.config(8).unwrap_err(),
                "Gültiges Papierformat (mm) eingeben"
            );
            settings.set_paper_choice(&PaperChoice::Auto);
            assert_eq!(settings.paper_mode, PaperMode::Auto);
        })
    }

    #[test]
    fn grid() {
        let mut settings = with_mode(Mode::Perfect);
        assert_eq!(grid_size(&a5(8), &settings), None);
        settings.grid_mode = GridMode::NUp;
        settings.set_grid(3, 0);
        assert_eq!((settings.grid_columns, settings.grid_rows), (3, 1));
        settings.set_grid(80, 2);
        assert_eq!((settings.grid_columns, settings.grid_rows), (MAX_GRID, 2));
        settings.set_grid(2, 2);
        assert_eq!(grid_size(&a5(8), &settings), Some((2, 2)));
        settings.grid_auto = true;
        assert!(!settings.grid_auto_available());
        assert!(!settings.grid_counts_itself());
        assert_eq!(grid_size(&a5(8), &settings), Some((2, 2)));
        settings.set_paper_choice(&PaperChoice::Format("din.sra3".to_string()));
        settings.gutter_x_text = "0".to_string();
        settings.gutter_y_text = "0".to_string();
        assert!(settings.grid_counts_itself());
        assert!(grid_size(&a5(8), &settings).is_some_and(|(c, r)| c * r >= 4));
        settings.grid_mode = GridMode::Off;
        assert!(!settings.grid_counts_itself());
    }

    #[test]
    fn scheme() {
        let settings = with_mode(Mode::Zine);
        let scheme = preview_scheme(8, &settings, 10);
        assert_eq!(scheme.len(), 2);
        assert_eq!(scheme[0].0.cells, [(Some(8), false), (Some(1), false)]);
        let mut cross = with_mode(Mode::Zine);
        cross.fold_scheme = FoldScheme::Cross;
        let mut fronts = with_mode(Mode::Perfect);
        fronts.perfect_front_only = true;
        let scheme = preview_scheme(3, &fronts, 10);
        assert_eq!(scheme.len(), 3);
        assert_eq!(scheme[2].0.cells, [(Some(3), false)]);
        assert_eq!(scheme[2].1.cells, [(None, false)]);
        let scheme = preview_scheme(8, &cross, 10);
        assert_eq!(
            scheme[0].0.cells,
            [
                (Some(8), false),
                (Some(1), false),
                (Some(5), true),
                (Some(4), true)
            ]
        );
    }
}
