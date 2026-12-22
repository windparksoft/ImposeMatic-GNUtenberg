// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use crate::MM_TO_PT;
use crate::config::{BleedMode, ImpositionConfig, PaperSize};
use crate::geometry::{Point, Rect};
use crate::layout::{BindingStyle, Face, FoldScheme, MAX_GRID};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DocumentInfo {
    pub page_count: usize,
    pub detected_bleed_mm: f64,
    pub trim_size_mm: (f64, f64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SheetMetrics {
    pub margin: f64,
    pub unit_w: f64,
    pub unit_h: f64,
    pub columns: usize,
    pub rows: usize,
    pub gutter_x: f64,
    pub gutter_y: f64,
    pub content_w: f64,
    pub content_h: f64,
    pub print_w: f64,
    pub print_h: f64,
    pub footer_h: f64,
    pub trim_w: f64,
    pub trim_h: f64,
    pub head_gap: f64,
    pub scheme: FoldScheme,
    pub perfect: bool,
    pub mark_length: f64,
    pub front_origin: Point,
    pub back_origin: Point,
    pub overflows: bool,
}

impl SheetMetrics {
    pub const FIT_TOLERANCE: f64 = 0.3 * MM_TO_PT;

    pub fn new(trim_w: f64, trim_h: f64, bleed_pt: f64, config: &ImpositionConfig) -> Self {
        let mark_gap = config.mark_offset_mm * MM_TO_PT;
        let mark_len = config.mark_length_mm.max(0.0) * MM_TO_PT;
        let perfect = config.binding == BindingStyle::Perfect;
        let fold_marks_need = config.fold_marks && !perfect;
        let marks_need = if config.crop_marks || fold_marks_need {
            mark_gap + mark_len
        } else {
            0.0
        };
        let info_font = config.info_font_size_pt.max(1.0);
        let info_need = if config.info_line || config.page_numbers {
            config.info_offset_mm * MM_TO_PT + info_font + 2.0
        } else {
            0.0
        };
        let margin = bleed_pt.max(marks_need).max(info_need);
        let scheme = if perfect {
            FoldScheme::Simple
        } else {
            config.fold_scheme
        };
        let head_gap = if scheme == FoldScheme::Cross {
            config
                .head_gap_mm
                .map(|mm| mm * MM_TO_PT)
                .unwrap_or(2.0 * bleed_pt)
                .max(0.0)
        } else {
            0.0
        };
        let content_unit_w = if perfect { trim_w } else { 2.0 * trim_w };
        let content_unit_h = if scheme == FoldScheme::Cross {
            2.0 * trim_h + head_gap
        } else {
            trim_h
        };
        let unit_w = content_unit_w + 2.0 * margin;
        let unit_h = content_unit_h + 2.0 * margin;

        let active = config.grid.is_active();
        let gutter_x = if active {
            config.grid.gutter_x_mm.max(0.0) * MM_TO_PT
        } else {
            0.0
        };
        let gutter_y = if active {
            config.grid.gutter_y_mm.max(0.0) * MM_TO_PT
        } else {
            0.0
        };
        let footer_h = if active && config.info_line {
            info_font + 8.0
        } else {
            0.0
        };

        let front = Point::new(
            config.front_offset.x_mm * MM_TO_PT,
            config.front_offset.y_mm * MM_TO_PT,
        );
        let back = Point::new(
            config.back_offset.x_mm * MM_TO_PT,
            config.back_offset.y_mm * MM_TO_PT,
        );
        let shift_x = front.x.abs().max(back.x.abs());
        let shift_y = front.y.abs().max(back.y.abs());

        let papers: Vec<(f64, f64)> = match config.paper {
            PaperSize::Auto => Vec::new(),
            PaperSize::Format { short_mm, long_mm } => vec![
                (long_mm * MM_TO_PT, short_mm * MM_TO_PT),
                (short_mm * MM_TO_PT, long_mm * MM_TO_PT),
            ],
            PaperSize::Custom {
                width_mm,
                height_mm,
            } => vec![(width_mm * MM_TO_PT, height_mm * MM_TO_PT)],
        };

        let (mut columns, mut rows) = if active {
            (
                config.grid.columns.clamp(1, MAX_GRID),
                config.grid.rows.clamp(1, MAX_GRID),
            )
        } else {
            (1, 1)
        };
        if active && config.grid.auto_count && !papers.is_empty() {
            let count = |available: f64, unit: f64, gutter: f64| -> usize {
                let fitting =
                    ((available + gutter + Self::FIT_TOLERANCE) / (unit + gutter)).floor();
                (fitting.max(0.0) as usize).clamp(1, MAX_GRID)
            };
            let mut best = (1, 1);
            for (index, &(pw, ph)) in papers.iter().enumerate() {
                let candidate = (
                    count(pw - 2.0 * shift_x, unit_w, gutter_x),
                    count(ph - 2.0 * shift_y - footer_h, unit_h, gutter_y),
                );
                if index == 0 || candidate.0 * candidate.1 > best.0 * best.1 {
                    best = candidate;
                }
            }
            (columns, rows) = best;
        }

        let content_w = columns as f64 * unit_w + (columns - 1) as f64 * gutter_x;
        let content_h = rows as f64 * unit_h + (rows - 1) as f64 * gutter_y + footer_h;

        let (print_w, print_h) = match config.paper {
            PaperSize::Auto => (content_w + 2.0 * shift_x, content_h + 2.0 * shift_y),
            PaperSize::Format { .. } => {
                if content_w >= content_h {
                    papers[0]
                } else {
                    papers[1]
                }
            }
            PaperSize::Custom { .. } => papers[0],
        };

        let center = Point::new((print_w - content_w) / 2.0, (print_h - content_h) / 2.0);
        let front_origin = Point::new(center.x + front.x, center.y + front.y);
        let back_origin = Point::new(center.x + back.x, center.y + back.y);
        let tolerance = Self::FIT_TOLERANCE;
        let overflows = [front_origin, back_origin].iter().any(|o| {
            o.x < -tolerance
                || o.y < -tolerance
                || o.x + content_w > print_w + tolerance
                || o.y + content_h > print_h + tolerance
        });

        SheetMetrics {
            margin,
            unit_w,
            unit_h,
            columns,
            rows,
            gutter_x,
            gutter_y,
            content_w,
            content_h,
            print_w,
            print_h,
            footer_h,
            trim_w,
            trim_h,
            head_gap,
            scheme,
            perfect,
            mark_length: mark_len,
            front_origin,
            back_origin,
            overflows,
        }
    }

    pub fn from_info(info: &DocumentInfo, config: &ImpositionConfig) -> Self {
        let bleed_mm = match config.bleed {
            BleedMode::Auto => info.detected_bleed_mm,
            BleedMode::Off => 0.0,
            BleedMode::Manual(mm) => mm.max(0.0),
        };
        SheetMetrics::new(
            info.trim_size_mm.0 * MM_TO_PT,
            info.trim_size_mm.1 * MM_TO_PT,
            bleed_mm * MM_TO_PT,
            config,
        )
    }

    pub fn spine_x(&self) -> f64 {
        self.unit_w / 2.0
    }

    pub fn fold_y(&self) -> f64 {
        self.unit_h / 2.0
    }

    pub fn panel_rows(&self) -> usize {
        if self.scheme == FoldScheme::Cross {
            2
        } else {
            1
        }
    }

    pub fn panel_trim_rect(&self, row: usize, column: usize) -> Rect {
        Rect::new(
            self.margin + column as f64 * self.trim_w,
            if row == 1 {
                self.unit_h - self.margin - self.trim_h
            } else {
                self.margin
            },
            self.trim_w,
            self.trim_h,
        )
    }

    pub fn panel_clip_rect(&self, row: usize, column: usize) -> Rect {
        let x = if self.perfect || column == 0 {
            0.0
        } else {
            self.spine_x()
        };
        let w = if self.perfect {
            self.unit_w
        } else {
            self.unit_w - self.spine_x()
        };
        if self.scheme != FoldScheme::Cross {
            return Rect::new(x, 0.0, w, self.unit_h);
        }
        Rect::new(
            x,
            if row == 1 { self.fold_y() } else { 0.0 },
            w,
            self.fold_y(),
        )
    }

    pub fn cell_origin(&self, cell: usize) -> Point {
        let row = cell / self.columns;
        let col = cell % self.columns;
        Point::new(
            col as f64 * (self.unit_w + self.gutter_x),
            self.content_h - self.unit_h - row as f64 * (self.unit_h + self.gutter_y),
        )
    }

    pub fn content_origin(&self, face: Face) -> Point {
        match face {
            Face::Front => self.front_origin,
            Face::Back => self.back_origin,
        }
    }

    pub fn content_size_mm(&self) -> (f64, f64) {
        (self.content_w / MM_TO_PT, self.content_h / MM_TO_PT)
    }

    pub fn print_size_mm(&self) -> (f64, f64) {
        (self.print_w / MM_TO_PT, self.print_h / MM_TO_PT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{GridConfig, SheetOffset};
    use crate::layout::GridMode;

    const A5: (f64, f64) = (148.0 * MM_TO_PT, 210.0 * MM_TO_PT);

    fn near(value_pt: f64, mm: f64) -> bool {
        (value_pt / MM_TO_PT - mm).abs() < 0.01
    }

    fn metrics(change: impl FnOnce(&mut ImpositionConfig)) -> SheetMetrics {
        let mut config = ImpositionConfig {
            single: true,
            ..Default::default()
        };
        change(&mut config);
        SheetMetrics::new(A5.0, A5.1, 0.0, &config)
    }

    #[test]
    fn test_sheet_metrics() {
        let single = SheetMetrics::new(A5.0, A5.1, 0.0, &ImpositionConfig::default());
        let (w, h) = single.print_size_mm();
        assert!((w - 308.0).abs() < 0.01 && (h - 222.0).abs() < 0.01);

        let config = ImpositionConfig {
            grid: GridConfig {
                mode: GridMode::CutStack,
                columns: 2,
                rows: 2,
                gutter_x_mm: 5.0,
                gutter_y_mm: 5.0,
                unit_marks: true,
                auto_count: false,
            },
            ..Default::default()
        };
        let grid = SheetMetrics::new(A5.0, A5.1, 0.0, &config);
        let (w, h) = grid.print_size_mm();
        assert!((w - 621.0).abs() < 0.01 && (h - 449.0).abs() < 0.01);
        assert_eq!(
            grid.cell_origin(0),
            Point::new(0.0, grid.print_h - grid.unit_h)
        );
        assert_eq!(
            grid.cell_origin(3),
            Point::new(grid.unit_w + grid.gutter_x, 0.0)
        );
    }

    #[test]
    fn test_cross_metrics() {
        let mut config = ImpositionConfig {
            fold_scheme: FoldScheme::Cross,
            ..Default::default()
        };
        let dry = SheetMetrics::new(A5.0, A5.1, 0.0, &config);
        assert_eq!(dry.head_gap, 0.0);
        assert!(near(dry.print_w, 308.0) && near(dry.print_h, 432.0));
        assert!((dry.fold_y() - dry.unit_h / 2.0).abs() < 1e-9);
        assert!((dry.fold_y() - (dry.margin + A5.1)).abs() < 1e-9);

        let wet = SheetMetrics::new(A5.0, A5.1, 3.0 * MM_TO_PT, &config);
        assert!(near(wet.head_gap, 6.0));
        assert!((wet.print_size_mm().1 - (2.0 * 210.0 + 6.0 + 2.0 * 6.0)).abs() < 0.01);

        config.head_gap_mm = Some(10.0);
        let manual = SheetMetrics::new(A5.0, A5.1, 3.0 * MM_TO_PT, &config);
        assert!(near(manual.head_gap, 10.0));
        let top = manual.panel_trim_rect(1, 0);
        let bottom = manual.panel_trim_rect(0, 1);
        assert!((top.max_y() - (manual.unit_h - manual.margin)).abs() < 1e-9);
        assert!((bottom.min_x() - manual.spine_x()).abs() < 1e-9);
        assert!(((top.min_y() - (bottom.min_y() + manual.trim_h)) - manual.head_gap).abs() < 1e-9);

        config.binding = BindingStyle::Perfect;
        let glued = SheetMetrics::new(A5.0, A5.1, 0.0, &config);
        assert_eq!(glued.scheme, FoldScheme::Simple);
        assert_eq!(glued.head_gap, 0.0);
    }

    #[test]
    fn test_paper_size() {
        let auto = metrics(|_| {});
        assert!(near(auto.print_w, 308.0) && near(auto.print_h, 222.0));
        assert!(near(auto.content_w, 308.0));
        assert_eq!(auto.front_origin, Point::ZERO);
        assert!(!auto.overflows);

        let a3 = metrics(|c| {
            c.paper = PaperSize::Format {
                short_mm: 297.0,
                long_mm: 420.0,
            }
        });
        assert!(near(a3.print_w, 420.0) && near(a3.print_h, 297.0));
        assert!(near(a3.front_origin.x, 56.0) && near(a3.front_origin.y, 37.5));
        assert_eq!(a3.back_origin, a3.front_origin);
        assert!(!a3.overflows);

        let glued = metrics(|c| {
            c.binding = BindingStyle::Perfect;
            c.paper = PaperSize::Format {
                short_mm: 210.0,
                long_mm: 297.0,
            };
        });
        assert!(near(glued.print_w, 210.0) && near(glued.print_h, 297.0));

        let custom = metrics(|c| {
            c.paper = PaperSize::Custom {
                width_mm: 200.0,
                height_mm: 150.0,
            }
        });
        assert!(near(custom.print_w, 200.0) && near(custom.print_h, 150.0));
        assert!(custom.overflows);

        let shifted = metrics(|c| {
            c.front_offset = SheetOffset {
                x_mm: 2.0,
                y_mm: 1.0,
            };
            c.back_offset = SheetOffset {
                x_mm: -3.0,
                y_mm: 0.0,
            };
        });
        assert!(near(shifted.print_w, 314.0) && near(shifted.print_h, 224.0));
        assert!(!shifted.overflows);
        assert!(near(shifted.front_origin.x, 5.0) && near(shifted.front_origin.y, 2.0));
        assert!(near(shifted.back_origin.x, 0.0) && near(shifted.back_origin.y, 1.0));

        let shifted_a3 = metrics(|c| {
            c.paper = PaperSize::Format {
                short_mm: 297.0,
                long_mm: 420.0,
            };
            c.back_offset = SheetOffset {
                x_mm: 4.0,
                y_mm: -2.0,
            };
        });
        assert!(near(shifted_a3.print_w, 420.0));
        assert!(near(shifted_a3.back_origin.x, 60.0) && near(shifted_a3.back_origin.y, 35.5));
        assert!(near(shifted_a3.front_origin.x, 56.0));

        let long_marks = metrics(|c| c.mark_length_mm = 6.0);
        assert!(near(long_marks.margin, 9.0));
        assert!(near(long_marks.print_w, 314.0) && near(long_marks.print_h, 228.0));

        let fitted = metrics(|c| {
            c.binding = BindingStyle::Perfect;
            c.grid = GridConfig {
                mode: GridMode::NUp,
                columns: 1,
                rows: 1,
                gutter_x_mm: 0.0,
                gutter_y_mm: 0.0,
                unit_marks: true,
                auto_count: true,
            };
            c.paper = PaperSize::Format {
                short_mm: 320.0,
                long_mm: 450.0,
            };
        });
        assert_eq!((fitted.columns, fitted.rows), (2, 2));
        assert!(near(fitted.print_w, 320.0) && near(fitted.print_h, 450.0));
        assert!(!fitted.overflows);

        let unfitted = metrics(|c| {
            c.binding = BindingStyle::Perfect;
            c.grid = GridConfig {
                mode: GridMode::NUp,
                columns: 3,
                rows: 1,
                auto_count: true,
                ..Default::default()
            };
        });
        assert_eq!((unfitted.columns, unfitted.rows), (3, 1));
    }
}
