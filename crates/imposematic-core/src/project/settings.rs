// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::config::{BleedMode, Duplex, GridConfig, ImpositionConfig, PaperSize, SheetOffset};
use crate::i18n::texts;
use crate::layout::{
    BindingStyle, DEFAULT_SIGNATURE_SIZE, FoldScheme, GridMode, auto_split_signatures,
};

macro_rules! text_enum {
    ($type:ty { $($variant:path => $text:literal),+ $(,)? }) => {
        impl Serialize for $type {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(match self { $($variant => $text),+ })
            }
        }

        impl<'de> Deserialize<'de> for $type {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = String::deserialize(deserializer)?;
                match text.as_str() {
                    $($text => Ok($variant),)+
                    other => Err(serde::de::Error::unknown_variant(other, &[$($text),+])),
                }
            }
        }
    };
}

text_enum!(BindingStyle { BindingStyle::Saddle => "saddle", BindingStyle::Perfect => "perfect" });
text_enum!(FoldScheme { FoldScheme::Simple => "simple", FoldScheme::Cross => "cross" });
text_enum!(GridMode {
    GridMode::Off => "off",
    GridMode::NUp => "n-up",
    GridMode::CutStack => "cut-stack",
});
text_enum!(Duplex { Duplex::LongEdge => "long-edge", Duplex::ShortEdge => "short-edge" });

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProjectMode {
    Zine,
    #[default]
    Buch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BleedChoice {
    #[default]
    Auto,
    Off,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaperMode {
    #[default]
    Auto,
    Format,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectSettings {
    pub mode: ProjectMode,
    #[serde(rename = "binding")]
    pub book_binding: BindingStyle,
    #[serde(rename = "frontOnly")]
    pub perfect_front_only: bool,
    #[serde(rename = "foldScheme")]
    pub fold_scheme: FoldScheme,

    pub signatures: Vec<usize>,
    #[serde(rename = "signaturesManual")]
    pub signatures_touched: bool,
    #[serde(rename = "splitPenultimate")]
    pub split_penultimate: bool,
    #[serde(rename = "signatureSize")]
    pub signature_size_text: String,

    #[serde(rename = "paper")]
    pub paper_mode: PaperMode,
    #[serde(rename = "paperFormat")]
    pub paper_format_id: String,
    #[serde(rename = "paperName")]
    pub paper_format_name: String,
    #[serde(rename = "paperShort")]
    pub paper_short_mm: f64,
    #[serde(rename = "paperLong")]
    pub paper_long_mm: f64,
    #[serde(rename = "paperWidth")]
    pub paper_width_text: String,
    #[serde(rename = "paperHeight")]
    pub paper_height_text: String,
    #[serde(rename = "thickness")]
    pub thickness_text: String,
    pub duplex: Duplex,
    #[serde(rename = "bleed")]
    pub bleed_choice: BleedChoice,
    #[serde(rename = "manualBleed")]
    pub manual_bleed_text: String,
    #[serde(rename = "headGapAuto")]
    pub head_gap_auto: bool,
    #[serde(rename = "headGap")]
    pub head_gap_text: String,

    #[serde(rename = "cropMarks")]
    pub crop_marks: bool,
    #[serde(rename = "foldMarks")]
    pub fold_marks: bool,
    #[serde(rename = "markOffset")]
    pub mark_offset_text: String,
    #[serde(rename = "markLength")]
    pub mark_length_text: String,
    #[serde(rename = "foldCross")]
    pub fold_cross: bool,
    #[serde(rename = "signatureMarks")]
    pub signature_marks_on: bool,
    #[serde(rename = "signatureMarkOpacity")]
    pub signature_mark_opacity_text: String,
    #[serde(rename = "signatureMarkWidthAuto")]
    pub signature_width_auto: bool,
    #[serde(rename = "signatureMarkWidth")]
    pub signature_width_text: String,

    #[serde(rename = "pageInfo")]
    pub page_info_on: bool,
    #[serde(rename = "infoLine")]
    pub info_line_on: bool,
    #[serde(rename = "pageNumbers")]
    pub page_numbers_on: bool,
    #[serde(rename = "infoOffset")]
    pub info_offset_text: String,
    #[serde(rename = "infoSize")]
    pub info_size_text: String,

    #[serde(rename = "rightToLeft")]
    pub rtl_binding: bool,
    #[serde(rename = "frontOffsetX")]
    pub front_offset_x_text: String,
    #[serde(rename = "frontOffsetY")]
    pub front_offset_y_text: String,
    #[serde(rename = "backOffsetX")]
    pub back_offset_x_text: String,
    #[serde(rename = "backOffsetY")]
    pub back_offset_y_text: String,

    #[serde(rename = "gridMode")]
    pub grid_mode: GridMode,
    #[serde(rename = "gridColumns")]
    pub grid_columns: usize,
    #[serde(rename = "gridRows")]
    pub grid_rows: usize,
    #[serde(rename = "gutterX")]
    pub gutter_x_text: String,
    #[serde(rename = "gutterY")]
    pub gutter_y_text: String,
    #[serde(rename = "unitMarks")]
    pub unit_marks_on: bool,
    #[serde(rename = "gridAuto")]
    pub grid_auto: bool,
}

impl Default for ProjectSettings {
    fn default() -> Self {
        let text = |s: &str| s.to_string();
        ProjectSettings {
            mode: ProjectMode::Buch,
            book_binding: BindingStyle::Saddle,
            perfect_front_only: false,
            fold_scheme: FoldScheme::Simple,
            signatures: Vec::new(),
            signatures_touched: false,
            split_penultimate: false,
            signature_size_text: DEFAULT_SIGNATURE_SIZE.to_string(),
            paper_mode: PaperMode::Auto,
            paper_format_id: String::new(),
            paper_format_name: String::new(),
            paper_short_mm: 0.0,
            paper_long_mm: 0.0,
            paper_width_text: text("320"),
            paper_height_text: text("450"),
            thickness_text: text("0,0"),
            duplex: Duplex::LongEdge,
            bleed_choice: BleedChoice::Auto,
            manual_bleed_text: text("3"),
            head_gap_auto: true,
            head_gap_text: text("6"),
            crop_marks: true,
            fold_marks: true,
            mark_offset_text: text("3"),
            mark_length_text: text("3"),
            fold_cross: true,
            signature_marks_on: false,
            signature_mark_opacity_text: text("70"),
            signature_width_auto: true,
            signature_width_text: text("10"),
            page_info_on: false,
            info_line_on: true,
            page_numbers_on: true,
            info_offset_text: text("5"),
            info_size_text: text("6"),
            rtl_binding: false,
            front_offset_x_text: text("0"),
            front_offset_y_text: text("0"),
            back_offset_x_text: text("0"),
            back_offset_y_text: text("0"),
            grid_mode: GridMode::Off,
            grid_columns: 2,
            grid_rows: 2,
            gutter_x_text: text("5"),
            gutter_y_text: text("5"),
            unit_marks_on: true,
            grid_auto: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsError {
    Thickness,
    MarkDistance,
    MarkLength,
    PaperSize,
    Offset,
    InfoDistance,
    FontSize,
    Opacity,
    SignatureMarkWidth,
    HeadGap,
    ColumnGap,
    RowGap,
    Bleed,
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            SettingsError::Thickness => texts::enter_thickness(),
            SettingsError::MarkDistance => texts::enter_mark_distance(),
            SettingsError::MarkLength => texts::enter_mark_length(),
            SettingsError::PaperSize => texts::enter_paper_size(),
            SettingsError::Offset => texts::enter_offset(),
            SettingsError::InfoDistance => texts::enter_info_distance(),
            SettingsError::FontSize => texts::enter_font_size(),
            SettingsError::Opacity => texts::enter_opacity(),
            SettingsError::SignatureMarkWidth => texts::enter_signature_mark_width(),
            SettingsError::HeadGap => texts::enter_head_gap(),
            SettingsError::ColumnGap => texts::enter_column_gap(),
            SettingsError::RowGap => texts::enter_row_gap(),
            SettingsError::Bleed => texts::enter_bleed(),
        };
        f.write_str(&text)
    }
}

impl std::error::Error for SettingsError {}

const MAX_NUMBER: f64 = 10_000.0;

pub fn parse_decimal(text: &str) -> Option<f64> {
    let value: f64 = text.trim().replace(',', ".").parse().ok()?;
    (value.abs() <= MAX_NUMBER).then_some(value)
}

fn parse_signed_decimal(text: &str) -> Option<f64> {
    let trimmed = text.trim().replace('−', "-");
    if trimmed.is_empty() {
        Some(0.0)
    } else {
        parse_decimal(&trimmed)
    }
}

fn number(
    text: &str,
    check: impl Fn(f64) -> bool,
    error: SettingsError,
) -> Result<f64, SettingsError> {
    parse_decimal(text).filter(|&v| check(v)).ok_or(error)
}

impl ProjectSettings {
    pub fn with_decimal_separator(mut self, separator: char) -> Self {
        let other = if separator == ',' { '.' } else { ',' };
        for text in [
            &mut self.paper_width_text,
            &mut self.paper_height_text,
            &mut self.thickness_text,
            &mut self.manual_bleed_text,
            &mut self.head_gap_text,
            &mut self.mark_offset_text,
            &mut self.mark_length_text,
            &mut self.signature_mark_opacity_text,
            &mut self.signature_width_text,
            &mut self.info_offset_text,
            &mut self.info_size_text,
            &mut self.front_offset_x_text,
            &mut self.front_offset_y_text,
            &mut self.back_offset_x_text,
            &mut self.back_offset_y_text,
            &mut self.gutter_x_text,
            &mut self.gutter_y_text,
        ] {
            if text.contains(other) {
                *text = text.replace(other, &separator.to_string());
            }
        }
        self
    }

    pub fn effective_binding(&self) -> BindingStyle {
        match self.mode {
            ProjectMode::Buch => self.book_binding,
            ProjectMode::Zine => BindingStyle::Saddle,
        }
    }

    fn is_perfect(&self) -> bool {
        self.effective_binding() == BindingStyle::Perfect
    }

    pub fn effective_fold_scheme(&self) -> FoldScheme {
        if self.is_perfect() {
            FoldScheme::Simple
        } else {
            self.fold_scheme
        }
    }

    fn signature_size(&self) -> Option<usize> {
        let size: usize = self.signature_size_text.trim().parse().ok()?;
        let multiple = self.effective_fold_scheme().page_multiple();
        (size > 0 && size.is_multiple_of(multiple)).then_some(size)
    }

    pub fn paper_size(&self) -> Result<PaperSize, SettingsError> {
        match self.paper_mode {
            PaperMode::Auto => Ok(PaperSize::Auto),
            PaperMode::Format
                if [self.paper_short_mm, self.paper_long_mm]
                    .iter()
                    .all(|&mm| mm > 0.0 && mm <= MAX_NUMBER) =>
            {
                Ok(PaperSize::Format {
                    short_mm: self.paper_short_mm,
                    long_mm: self.paper_long_mm,
                })
            }
            PaperMode::Format => Ok(PaperSize::Auto),
            PaperMode::Custom => {
                let side = |text: &str| number(text, |v| v >= 10.0, SettingsError::PaperSize);
                Ok(PaperSize::Custom {
                    width_mm: side(&self.paper_width_text)?,
                    height_mm: side(&self.paper_height_text)?,
                })
            }
        }
    }

    pub fn signatures_for(&self, page_count: usize) -> Vec<usize> {
        if !self.signatures.is_empty() || self.signatures_touched || page_count == 0 {
            return self.signatures.clone();
        }
        let scheme = self.effective_fold_scheme();
        let size = self.signature_size();
        let mut split =
            auto_split_signatures(page_count, size.unwrap_or(DEFAULT_SIGNATURE_SIZE), scheme)
                .unwrap_or_default();
        if self.split_penultimate
            && size.is_some()
            && split.len() >= 2
            && split[split.len() - 1] < split[0]
        {
            let last = split.pop().unwrap_or_default();
            split.insert(split.len() - 1, last);
        }
        split
    }

    pub fn to_config(&self, page_count: usize) -> Result<ImpositionConfig, SettingsError> {
        let perfect = self.is_perfect();
        let scheme = self.effective_fold_scheme();
        let cross = scheme == FoldScheme::Cross;
        let non_negative = |v: f64| v >= 0.0;

        let thickness_mm = if perfect {
            0.0
        } else {
            number(&self.thickness_text, non_negative, SettingsError::Thickness)?
        };
        let mark_offset_mm = number(
            &self.mark_offset_text,
            non_negative,
            SettingsError::MarkDistance,
        )?;
        let mark_length_mm = number(
            &self.mark_length_text,
            non_negative,
            SettingsError::MarkLength,
        )?;
        let paper = self.paper_size()?;
        let offset = |x: &str, y: &str| match (parse_signed_decimal(x), parse_signed_decimal(y)) {
            (Some(x_mm), Some(y_mm)) => Ok(SheetOffset { x_mm, y_mm }),
            _ => Err(SettingsError::Offset),
        };
        let front_offset = offset(&self.front_offset_x_text, &self.front_offset_y_text)?;
        let back_offset = offset(&self.back_offset_x_text, &self.back_offset_y_text)?;
        let info_offset_mm = number(
            &self.info_offset_text,
            non_negative,
            SettingsError::InfoDistance,
        )?;
        let info_font_size_pt = number(&self.info_size_text, |v| v > 0.0, SettingsError::FontSize)?;
        let signature_marks = self.signature_marks_on && cross;
        if signature_marks {
            number(
                &self.signature_mark_opacity_text,
                |v| v > 0.0 && v <= 100.0,
                SettingsError::Opacity,
            )?;
            if !self.signature_width_auto {
                number(
                    &self.signature_width_text,
                    |v| v > 0.0,
                    SettingsError::SignatureMarkWidth,
                )?;
            }
        }
        let head_gap_mm = if self.head_gap_auto {
            None
        } else {
            Some(number(
                &self.head_gap_text,
                non_negative,
                SettingsError::HeadGap,
            )?)
        };
        let grid = if self.grid_mode == GridMode::Off {
            GridConfig::default()
        } else {
            GridConfig {
                mode: self.grid_mode,
                columns: self.grid_columns,
                rows: self.grid_rows,
                gutter_x_mm: number(&self.gutter_x_text, non_negative, SettingsError::ColumnGap)?,
                gutter_y_mm: number(&self.gutter_y_text, non_negative, SettingsError::RowGap)?,
                unit_marks: self.unit_marks_on,
                auto_count: self.grid_auto
                    && self.paper_mode != PaperMode::Auto
                    && paper != PaperSize::Auto,
            }
        };
        let bleed = match self.bleed_choice {
            BleedChoice::Auto => BleedMode::Auto,
            BleedChoice::Off => BleedMode::Off,
            BleedChoice::Manual => BleedMode::Manual(number(
                &self.manual_bleed_text,
                non_negative,
                SettingsError::Bleed,
            )?),
        };
        let zine = self.mode == ProjectMode::Zine;
        Ok(ImpositionConfig {
            single: zine,
            signatures: if zine || perfect {
                Vec::new()
            } else {
                self.signatures_for(page_count)
            },
            thickness_mm,
            duplex: self.duplex,
            bleed,
            crop_marks: self.crop_marks,
            mark_offset_mm,
            mark_length_mm,
            paper,
            front_offset,
            back_offset,
            info_line: self.page_info_on && self.info_line_on,
            page_numbers: self.page_info_on && self.page_numbers_on,
            info_offset_mm,
            info_font_size_pt,
            document_name: None,
            right_to_left: !perfect && self.rtl_binding,
            grid,
            binding: self.effective_binding(),
            fold_scheme: scheme,
            head_gap_mm,
            fold_marks: self.fold_marks,
            fold_cross: self.fold_cross,
            signature_marks,
            signature_mark_width_mm: (!self.signature_width_auto).then(|| {
                parse_decimal(&self.signature_width_text)
                    .unwrap_or(10.0)
                    .max(0.5)
            }),
            signature_mark_opacity: (parse_decimal(&self.signature_mark_opacity_text)
                .unwrap_or(70.0)
                / 100.0)
                .clamp(0.02, 1.0),
            single_sided: perfect && self.perfect_front_only,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn decimal_separator_of_the_fields() {
        let stored = ProjectSettings {
            mark_offset_text: "4,5".into(),
            signature_size_text: "16".into(),
            ..ProjectSettings::default()
        };
        let shown = stored.clone().with_decimal_separator('.');
        assert_eq!(shown.thickness_text, "0.0");
        assert_eq!(shown.mark_offset_text, "4.5");
        assert_eq!(shown.signature_size_text, "16");
        assert_eq!(shown.with_decimal_separator(','), stored);
    }

    use super::*;
    use crate::i18n::Language;
    use crate::i18n::test_support::with_language;

    #[test]
    fn numbers_as_typed() {
        assert_eq!(parse_decimal("0,15"), Some(0.15));
        assert_eq!(parse_decimal(" 3.5 "), Some(3.5));
        assert_eq!(parse_decimal("-2"), Some(-2.0));
        for text in ["x", "", "inf", "NaN"] {
            assert_eq!(parse_decimal(text), None, "{text}");
        }
        assert_eq!(parse_decimal("10000"), Some(10_000.0));
        assert_eq!(parse_decimal("10000,1"), None);
        assert_eq!(parse_decimal(&"9".repeat(24)), None);
        assert_eq!(parse_decimal(&"9".repeat(400)), None);
        let typed = ProjectSettings {
            bleed_choice: BleedChoice::Manual,
            manual_bleed_text: "9".repeat(24),
            ..ProjectSettings::default()
        };
        assert_eq!(typed.to_config(8), Err(SettingsError::Bleed));
    }

    #[test]
    fn defaults_follow_the_mac_version() {
        let s = ProjectSettings::default();
        assert_eq!(s.mode, ProjectMode::Buch);
        assert_eq!(s.signature_size_text, "8");
        assert_eq!(s.thickness_text, "0,0");
        assert_eq!(
            (s.paper_width_text.as_str(), s.paper_height_text.as_str()),
            ("320", "450")
        );
        assert!(s.crop_marks && s.fold_marks && s.fold_cross && s.unit_marks_on);
        assert!(!s.page_info_on && s.info_line_on && s.page_numbers_on);
    }

    #[test]
    fn enum_names_in_the_file() {
        let json = serde_json::to_value(ProjectSettings {
            mode: ProjectMode::Zine,
            book_binding: BindingStyle::Perfect,
            fold_scheme: FoldScheme::Cross,
            duplex: Duplex::ShortEdge,
            bleed_choice: BleedChoice::Manual,
            paper_mode: PaperMode::Custom,
            grid_mode: GridMode::CutStack,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(json["mode"], "zine");
        assert_eq!(json["binding"], "perfect");
        assert_eq!(json["foldScheme"], "cross");
        assert_eq!(json["duplex"], "short-edge");
        assert_eq!(json["bleed"], "manual");
        assert_eq!(json["paper"], "custom");
        assert_eq!(json["gridMode"], "cut-stack");
        assert_eq!(json["signaturesManual"], false);
        assert_eq!(json["signatureMarkWidthAuto"], true);
        assert_eq!(json["rightToLeft"], false);
        assert_eq!(json["thickness"], "0,0");
        assert_eq!(json.as_object().unwrap().len(), 47);
        let unknown: Result<ProjectSettings, _> = serde_json::from_str(r#"{"gridMode":"triple"}"#);
        assert!(unknown.is_err());
    }

    #[test]
    fn default_settings_as_config() {
        let config = ProjectSettings::default().to_config(20).unwrap();
        assert!(!config.single);
        assert_eq!(config.signatures, [8, 8, 4]);
        assert_eq!(config.thickness_mm, 0.0);
        assert_eq!(config.bleed, BleedMode::Auto);
        assert!(config.crop_marks && config.fold_marks && config.fold_cross);
        assert!(!config.info_line && !config.page_numbers);
        assert_eq!(config.paper, PaperSize::Auto);
        assert_eq!(config.grid, GridConfig::default());
        assert_eq!(config.head_gap_mm, None);
        assert!((config.signature_mark_opacity - 0.7).abs() < 1e-12);
        assert_eq!(config.signature_mark_width_mm, None);
    }

    #[test]
    fn comma_numbers_and_derived_values() {
        let s = ProjectSettings {
            thickness_text: "0,12".into(),
            bleed_choice: BleedChoice::Manual,
            manual_bleed_text: " 2,5 ".into(),
            mark_offset_text: "4".into(),
            mark_length_text: "6,5".into(),
            head_gap_auto: false,
            head_gap_text: "7,5".into(),
            fold_scheme: FoldScheme::Cross,
            signatures: vec![16, 8],
            signatures_touched: true,
            signature_marks_on: true,
            signature_mark_opacity_text: "40".into(),
            signature_width_auto: false,
            signature_width_text: "0,2".into(),
            page_info_on: true,
            info_line_on: false,
            info_offset_text: "4,5".into(),
            info_size_text: "7".into(),
            front_offset_x_text: "−1,5".into(),
            front_offset_y_text: "".into(),
            back_offset_x_text: "0,5".into(),
            back_offset_y_text: "-1".into(),
            rtl_binding: true,
            duplex: Duplex::ShortEdge,
            ..Default::default()
        };
        let c = s.to_config(24).unwrap();
        assert_eq!(c.thickness_mm, 0.12);
        assert_eq!(c.bleed, BleedMode::Manual(2.5));
        assert_eq!((c.mark_offset_mm, c.mark_length_mm), (4.0, 6.5));
        assert_eq!(c.head_gap_mm, Some(7.5));
        assert_eq!(c.fold_scheme, FoldScheme::Cross);
        assert_eq!(c.signatures, [16, 8]);
        assert!(c.signature_marks);
        assert!((c.signature_mark_opacity - 0.4).abs() < 1e-12);
        assert_eq!(c.signature_mark_width_mm, Some(0.5));
        assert!(!c.info_line && c.page_numbers);
        assert_eq!((c.info_offset_mm, c.info_font_size_pt), (4.5, 7.0));
        assert_eq!(
            c.front_offset,
            SheetOffset {
                x_mm: -1.5,
                y_mm: 0.0
            }
        );
        assert_eq!(
            c.back_offset,
            SheetOffset {
                x_mm: 0.5,
                y_mm: -1.0
            }
        );
        assert!(c.right_to_left);
        assert_eq!(c.duplex, Duplex::ShortEdge);
    }

    #[test]
    fn binding_modes() {
        let zine = ProjectSettings {
            mode: ProjectMode::Zine,
            book_binding: BindingStyle::Perfect,
            signatures: vec![8],
            ..Default::default()
        }
        .to_config(10)
        .unwrap();
        assert!(zine.single);
        assert!(zine.signatures.is_empty());
        assert_eq!(zine.binding, BindingStyle::Saddle);

        let perfect = ProjectSettings {
            book_binding: BindingStyle::Perfect,
            perfect_front_only: true,
            fold_scheme: FoldScheme::Cross,
            thickness_text: "kaputt".into(),
            rtl_binding: true,
            signature_marks_on: true,
            ..Default::default()
        }
        .to_config(10)
        .unwrap();
        assert_eq!(perfect.binding, BindingStyle::Perfect);
        assert!(perfect.single_sided && perfect.signatures.is_empty());
        assert_eq!(perfect.fold_scheme, FoldScheme::Simple);
        assert_eq!(perfect.thickness_mm, 0.0);
        assert!(!perfect.right_to_left && !perfect.signature_marks);
    }

    #[test]
    fn signatures_follow_the_page_count_until_touched() {
        let auto = ProjectSettings {
            signature_size_text: "12".into(),
            ..Default::default()
        };
        assert_eq!(auto.signatures_for(30), [12, 12, 8]);
        let penultimate = ProjectSettings {
            split_penultimate: true,
            ..auto.clone()
        };
        assert_eq!(penultimate.signatures_for(30), [12, 8, 12]);
        let odd = ProjectSettings {
            signature_size_text: "6".into(),
            split_penultimate: true,
            ..Default::default()
        };
        assert_eq!(odd.signatures_for(20), [8, 8, 4]);
        let cross = ProjectSettings {
            fold_scheme: FoldScheme::Cross,
            ..Default::default()
        };
        assert_eq!(cross.signatures_for(20), [8, 8, 8]);
        assert_eq!(cross.signatures_for(17), [8, 8, 8]);
        let touched = ProjectSettings {
            signatures_touched: true,
            ..Default::default()
        };
        assert!(touched.signatures_for(20).is_empty());
        let stored = ProjectSettings {
            signatures: vec![4, 16],
            ..Default::default()
        };
        assert_eq!(stored.signatures_for(200), [4, 16]);
    }

    #[test]
    fn paper_sizes() {
        let format = ProjectSettings {
            paper_mode: PaperMode::Format,
            paper_format_id: "a3".into(),
            paper_short_mm: 297.0,
            paper_long_mm: 420.0,
            grid_mode: GridMode::NUp,
            grid_auto: true,
            ..Default::default()
        };
        let c = format.to_config(8).unwrap();
        assert_eq!(
            c.paper,
            PaperSize::Format {
                short_mm: 297.0,
                long_mm: 420.0
            }
        );
        assert!(c.grid.auto_count);
        let broken = ProjectSettings {
            paper_short_mm: 0.0,
            ..format.clone()
        };
        let c = broken.to_config(8).unwrap();
        assert_eq!(c.paper, PaperSize::Auto);
        assert!(!c.grid.auto_count);
        let custom = ProjectSettings {
            paper_mode: PaperMode::Custom,
            paper_width_text: "320,5".into(),
            ..Default::default()
        };
        assert_eq!(
            custom.paper_size(),
            Ok(PaperSize::Custom {
                width_mm: 320.5,
                height_mm: 450.0
            })
        );
        let tiny = ProjectSettings {
            paper_height_text: "9".into(),
            ..custom
        };
        assert_eq!(tiny.to_config(8), Err(SettingsError::PaperSize));
    }

    #[test]
    fn invalid_fields_are_named() {
        let check = |s: ProjectSettings, error: SettingsError| {
            assert_eq!(s.to_config(8), Err(error), "{s:?}");
        };
        let base = ProjectSettings::default;
        check(
            ProjectSettings {
                thickness_text: "-0,1".into(),
                ..base()
            },
            SettingsError::Thickness,
        );
        check(
            ProjectSettings {
                mark_offset_text: "x".into(),
                ..base()
            },
            SettingsError::MarkDistance,
        );
        check(
            ProjectSettings {
                mark_length_text: "".into(),
                ..base()
            },
            SettingsError::MarkLength,
        );
        check(
            ProjectSettings {
                back_offset_y_text: "1,2,3".into(),
                ..base()
            },
            SettingsError::Offset,
        );
        check(
            ProjectSettings {
                info_offset_text: "-1".into(),
                ..base()
            },
            SettingsError::InfoDistance,
        );
        check(
            ProjectSettings {
                info_size_text: "0".into(),
                ..base()
            },
            SettingsError::FontSize,
        );
        check(
            ProjectSettings {
                head_gap_auto: false,
                head_gap_text: "-2".into(),
                ..base()
            },
            SettingsError::HeadGap,
        );
        check(
            ProjectSettings {
                bleed_choice: BleedChoice::Manual,
                manual_bleed_text: "drei".into(),
                ..base()
            },
            SettingsError::Bleed,
        );
        let grid = || ProjectSettings {
            grid_mode: GridMode::NUp,
            ..base()
        };
        check(
            ProjectSettings {
                gutter_x_text: "-5".into(),
                ..grid()
            },
            SettingsError::ColumnGap,
        );
        check(
            ProjectSettings {
                gutter_y_text: "?".into(),
                ..grid()
            },
            SettingsError::RowGap,
        );
        assert!(
            ProjectSettings {
                gutter_x_text: "-5".into(),
                ..base()
            }
            .to_config(8)
            .is_ok()
        );
        let marks = || ProjectSettings {
            fold_scheme: FoldScheme::Cross,
            signature_marks_on: true,
            ..base()
        };
        check(
            ProjectSettings {
                signature_mark_opacity_text: "101".into(),
                ..marks()
            },
            SettingsError::Opacity,
        );
        check(
            ProjectSettings {
                signature_width_auto: false,
                signature_width_text: "0".into(),
                ..marks()
            },
            SettingsError::SignatureMarkWidth,
        );
        assert!(
            ProjectSettings {
                signature_mark_opacity_text: "101".into(),
                signature_marks_on: true,
                ..base()
            }
            .to_config(8)
            .is_ok()
        );
    }

    #[test]
    fn input_errors_in_three_languages() {
        let all = [
            SettingsError::Thickness,
            SettingsError::MarkDistance,
            SettingsError::MarkLength,
            SettingsError::PaperSize,
            SettingsError::Offset,
            SettingsError::InfoDistance,
            SettingsError::FontSize,
            SettingsError::Opacity,
            SettingsError::SignatureMarkWidth,
            SettingsError::HeadGap,
            SettingsError::ColumnGap,
            SettingsError::RowGap,
            SettingsError::Bleed,
        ];
        let mut per_language = Vec::new();
        for language in Language::ALL {
            let _g = with_language(language);
            let texts: Vec<String> = all.iter().map(|e| e.to_string()).collect();
            assert!(texts.iter().all(|t| !t.is_empty()));
            let distinct: std::collections::HashSet<_> = texts.iter().collect();
            assert_eq!(distinct.len(), all.len(), "{language:?}: doppelte Texte");
            per_language.push(texts);
        }
        for ((de, en), ja) in per_language[0]
            .iter()
            .zip(&per_language[1])
            .zip(&per_language[2])
        {
            assert!(de != en && en != ja && de != ja, "{de} / {en} / {ja}");
        }
        let _g = with_language(Language::De);
        assert_eq!(
            SettingsError::Thickness.to_string(),
            "Gültige Papierdicke (mm) eingeben"
        );
    }
}
