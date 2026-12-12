// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use crate::layout::{BindingStyle, FoldScheme, GridMode};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum BleedMode {
    #[default]
    Auto,
    Off,
    Manual(f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Duplex {
    #[default]
    LongEdge,
    ShortEdge,
}

impl Duplex {
    pub fn parse(text: &str) -> Option<Duplex> {
        match text {
            "long-edge" => Some(Duplex::LongEdge),
            "short-edge" => Some(Duplex::ShortEdge),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridConfig {
    pub mode: GridMode,
    pub columns: usize,
    pub rows: usize,
    pub gutter_x_mm: f64,
    pub gutter_y_mm: f64,
    pub unit_marks: bool,
    pub auto_count: bool,
}

impl Default for GridConfig {
    fn default() -> Self {
        GridConfig {
            mode: GridMode::Off,
            columns: 2,
            rows: 2,
            gutter_x_mm: 5.0,
            gutter_y_mm: 5.0,
            unit_marks: true,
            auto_count: false,
        }
    }
}

impl GridConfig {
    pub fn is_active(&self) -> bool {
        self.mode != GridMode::Off
    }

    pub fn cell_count(&self) -> usize {
        (self.columns * self.rows).max(1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum PaperSize {
    #[default]
    Auto,
    Format {
        short_mm: f64,
        long_mm: f64,
    },
    Custom {
        width_mm: f64,
        height_mm: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SheetOffset {
    pub x_mm: f64,
    pub y_mm: f64,
}

impl SheetOffset {
    pub fn is_zero(&self) -> bool {
        self.x_mm == 0.0 && self.y_mm == 0.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImpositionConfig {
    pub single: bool,
    pub signatures: Vec<usize>,
    pub thickness_mm: f64,
    pub duplex: Duplex,
    pub bleed: BleedMode,
    pub crop_marks: bool,
    pub mark_offset_mm: f64,
    pub mark_length_mm: f64,
    pub paper: PaperSize,
    pub front_offset: SheetOffset,
    pub back_offset: SheetOffset,
    pub info_line: bool,
    pub page_numbers: bool,
    pub info_offset_mm: f64,
    pub info_font_size_pt: f64,
    pub document_name: Option<String>,
    pub right_to_left: bool,
    pub grid: GridConfig,
    pub binding: BindingStyle,
    pub fold_scheme: FoldScheme,
    pub head_gap_mm: Option<f64>,
    pub fold_marks: bool,
    pub fold_cross: bool,
    pub signature_marks: bool,
    pub signature_mark_width_mm: Option<f64>,
    pub signature_mark_opacity: f64,
    pub single_sided: bool,
}

impl Default for ImpositionConfig {
    fn default() -> Self {
        ImpositionConfig {
            single: false,
            signatures: Vec::new(),
            thickness_mm: 0.1,
            duplex: Duplex::LongEdge,
            bleed: BleedMode::Auto,
            crop_marks: true,
            mark_offset_mm: 3.0,
            mark_length_mm: 3.0,
            paper: PaperSize::Auto,
            front_offset: SheetOffset::default(),
            back_offset: SheetOffset::default(),
            info_line: false,
            page_numbers: false,
            info_offset_mm: 5.0,
            info_font_size_pt: 6.0,
            document_name: None,
            right_to_left: false,
            grid: GridConfig::default(),
            binding: BindingStyle::Saddle,
            fold_scheme: FoldScheme::Simple,
            head_gap_mm: None,
            fold_marks: true,
            fold_cross: true,
            signature_marks: false,
            signature_mark_width_mm: None,
            signature_mark_opacity: 0.7,
            single_sided: false,
        }
    }
}

impl ImpositionConfig {
    pub fn without_marks(mut self) -> Self {
        self.crop_marks = false;
        self.fold_marks = false;
        self.fold_cross = false;
        self
    }
}
