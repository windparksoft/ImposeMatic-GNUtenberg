// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Stroke, emath::GuiRounding, pos2, vec2};
use imposematic_core::i18n::texts;
use imposematic_core::layout::Face;
use imposematic_core::{DocumentInfo, Duplex, FoldScheme, MM_TO_PT, SheetMetrics};

use crate::state::{SchemeFace, Settings, preview_scheme};
use crate::texts as t;
use crate::theme::{self, sheet};
use crate::widgets;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxPt {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl BoxPt {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> BoxPt {
        BoxPt { x, y, w, h }
    }

    fn offset(self, dx: f64, dy: f64) -> BoxPt {
        BoxPt::new(self.x + dx, self.y + dy, self.w, self.h)
    }

    pub fn union(self, other: BoxPt) -> BoxPt {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        let right = (self.x + self.w).max(other.x + other.w);
        let top = (self.y + self.h).max(other.y + other.h);
        BoxPt::new(x, y, right - x, top - y)
    }
}

pub type LinePt = [(f64, f64); 2];

#[derive(Debug, Clone, PartialEq)]
pub struct PageField {
    pub trim: BoxPt,
    pub page: Option<usize>,
    pub rotated: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct FaceGeometry {
    pub paper: Option<BoxPt>,
    pub content: Option<BoxPt>,
    pub blocks: Vec<BoxPt>,
    pub pages: Vec<PageField>,
    pub folds: Vec<LinePt>,
    pub marks: Vec<LinePt>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Drawing {
    pub metrics: SheetMetrics,
    pub mark_gap: f64,
    pub crop_marks: bool,
    pub fold_marks: bool,
    pub fold_cross: bool,
    pub short_edge: bool,
    pub sheets: Vec<(SchemeFace, SchemeFace)>,
}

impl Drawing {
    pub fn new(info: &DocumentInfo, settings: &Settings) -> Option<Drawing> {
        let config = settings.config(info.page_count).ok()?;
        let metrics = SheetMetrics::from_info(info, &config);
        let cross = metrics.scheme == FoldScheme::Cross && !metrics.perfect;
        Some(Drawing {
            metrics,
            mark_gap: config.mark_offset_mm * MM_TO_PT,
            crop_marks: config.crop_marks,
            fold_marks: config.fold_marks && !metrics.perfect,
            fold_cross: config.fold_cross && cross,
            short_edge: config.duplex == Duplex::ShortEdge,
            sheets: preview_scheme(info.page_count, settings, usize::MAX),
        })
    }

    pub fn bounds(&self) -> BoxPt {
        let m = &self.metrics;
        [Face::Front, Face::Back]
            .into_iter()
            .map(|face| self.content(face))
            .fold(BoxPt::new(0.0, 0.0, m.print_w, m.print_h), BoxPt::union)
    }

    fn content(&self, face: Face) -> BoxPt {
        let m = &self.metrics;
        let o = m.content_origin(face);
        let content = BoxPt::new(o.x, o.y, m.content_w, m.content_h);
        if self.rotates(face) {
            BoxPt::new(
                m.print_w - content.x - content.w,
                m.print_h - content.y - content.h,
                content.w,
                content.h,
            )
        } else {
            content
        }
    }

    fn rotates(&self, face: Face) -> bool {
        self.short_edge && face == Face::Back
    }

    pub fn face(&self, print_sheet: usize, face: Face) -> FaceGeometry {
        let m = &self.metrics;
        let mut g = FaceGeometry {
            paper: Some(BoxPt::new(0.0, 0.0, m.print_w, m.print_h)),
            ..FaceGeometry::default()
        };
        let origin = m.content_origin(face);
        let unit = m.cell_origin(0);
        let (ox, oy) = (origin.x + unit.x, origin.y + unit.y);
        g.content = Some(BoxPt::new(origin.x, origin.y, m.content_w, m.content_h));

        let cells = self
            .sheets
            .get(print_sheet)
            .map(|(front, back)| match face {
                Face::Front => front,
                Face::Back => back,
            });
        let rows = m.panel_rows();
        let columns = if m.perfect { 1 } else { 2 };
        for row in 0..rows {
            let block = if m.perfect {
                BoxPt::new(m.margin, m.margin, m.trim_w, m.trim_h)
            } else {
                let first = m.panel_trim_rect(row, 0);
                BoxPt::new(first.min_x(), first.min_y(), 2.0 * m.trim_w, m.trim_h)
            };
            g.blocks.push(block.offset(ox, oy));
            if !m.perfect {
                let x = ox + m.spine_x();
                g.folds
                    .push([(x, oy + block.y), (x, oy + block.y + block.h)]);
            }
            for column in 0..columns {
                let trim = if m.perfect {
                    block
                } else {
                    let r = m.panel_trim_rect(row, column);
                    BoxPt::new(r.min_x(), r.min_y(), r.width, r.height)
                };
                let (page, rotated) = cells
                    .and_then(|c| c.cells.get(row * columns + column).copied())
                    .unwrap_or((None, false));
                g.pages.push(PageField {
                    trim: trim.offset(ox, oy),
                    page,
                    rotated,
                });
            }
        }
        if m.scheme == FoldScheme::Cross && !m.perfect {
            let y = oy + m.fold_y();
            g.folds
                .push([(ox + m.margin, y), (ox + m.unit_w - m.margin, y)]);
            g.marks = cross_marks(m, self, ox, oy);
        } else {
            g.marks = marks(m, self, ox, oy);
        }
        if self.rotates(face) {
            g = rotate(g, m.print_w, m.print_h);
        }
        g
    }
}

fn marks(m: &SheetMetrics, d: &Drawing, ox: f64, oy: f64) -> Vec<LinePt> {
    let (gap, len) = (d.mark_gap, m.mark_length);
    let mut lines = Vec::new();
    if (!d.crop_marks && !d.fold_marks) || m.margin < gap + len - 0.5 {
        return lines;
    }
    let (x0, x1) = (m.margin, m.unit_w - m.margin);
    let (y0, y1) = (m.margin, m.unit_h - m.margin);
    if d.crop_marks {
        for (cx, dx) in [(x0, -1.0), (x1, 1.0)] {
            for (cy, dy) in [(y0, -1.0), (y1, 1.0)] {
                lines.push([(cx + dx * gap, cy), (cx + dx * (gap + len), cy)]);
                lines.push([(cx, cy + dy * gap), (cx, cy + dy * (gap + len))]);
            }
        }
    }
    if d.fold_marks {
        let x = m.spine_x();
        lines.push([(x, y1 + gap), (x, y1 + gap + len)]);
        lines.push([(x, y0 - gap), (x, y0 - gap - len)]);
    }
    shift(lines, ox, oy)
}

fn cross_marks(m: &SheetMetrics, d: &Drawing, ox: f64, oy: f64) -> Vec<LinePt> {
    let (gap, len) = (d.mark_gap, m.mark_length);
    let mut lines = Vec::new();
    let (x0, x1) = (m.margin, m.unit_w - m.margin);
    let y_foot_low = m.margin;
    let y_head_low = m.margin + m.trim_h;
    let y_head_high = m.unit_h - m.margin - m.trim_h;
    let y_foot_high = m.unit_h - m.margin;
    let free_in_gap = m.head_gap - 2.0 * gap;
    let outer_fits = m.margin >= gap + len - 0.5;
    if d.crop_marks && free_in_gap > 0.3 {
        let (lower, upper) = (y_head_low + gap, y_head_high - gap);
        for x in [x0, x1] {
            if free_in_gap >= 2.0 * len {
                lines.push([(x, lower), (x, lower + len)]);
                lines.push([(x, upper - len), (x, upper)]);
            } else {
                lines.push([(x, lower), (x, upper)]);
            }
        }
    }
    if d.crop_marks && outer_fits {
        let ys = if m.head_gap < 0.5 {
            vec![y_foot_low, y_head_low, y_foot_high]
        } else {
            vec![y_foot_low, y_head_low, y_head_high, y_foot_high]
        };
        for y in ys {
            lines.push([(x0 - gap, y), (x0 - gap - len, y)]);
            lines.push([(x1 + gap, y), (x1 + gap + len, y)]);
        }
        for x in [x0, x1] {
            lines.push([(x, y_foot_low - gap), (x, y_foot_low - gap - len)]);
            lines.push([(x, y_foot_high + gap), (x, y_foot_high + gap + len)]);
        }
    }
    if d.fold_marks && outer_fits {
        let (fold_y, spine_x) = (m.fold_y(), m.spine_x());
        lines.push([(x0 - gap, fold_y), (x0 - gap - len, fold_y)]);
        lines.push([(x1 + gap, fold_y), (x1 + gap + len, fold_y)]);
        lines.push([
            (spine_x, y_foot_low - gap),
            (spine_x, y_foot_low - gap - len),
        ]);
        lines.push([
            (spine_x, y_foot_high + gap),
            (spine_x, y_foot_high + gap + len),
        ]);
    }
    if d.fold_cross && free_in_gap > 0.6 {
        let cross = 3.0 * MM_TO_PT;
        let vertical = cross.min(free_in_gap / 2.0);
        let (spine_x, fold_y) = (m.spine_x(), m.fold_y());
        lines.push([(spine_x - cross, fold_y), (spine_x + cross, fold_y)]);
        lines.push([(spine_x, fold_y - vertical), (spine_x, fold_y + vertical)]);
    }
    shift(lines, ox, oy)
}

fn shift(lines: Vec<LinePt>, dx: f64, dy: f64) -> Vec<LinePt> {
    lines
        .into_iter()
        .map(|[(x0, y0), (x1, y1)]| [(x0 + dx, y0 + dy), (x1 + dx, y1 + dy)])
        .collect()
}

fn rotate(g: FaceGeometry, w: f64, h: f64) -> FaceGeometry {
    let r = |b: BoxPt| BoxPt::new(w - b.x - b.w, h - b.y - b.h, b.w, b.h);
    let l = |[(x0, y0), (x1, y1)]: LinePt| [(w - x0, h - y0), (w - x1, h - y1)];
    FaceGeometry {
        paper: g.paper,
        content: g.content.map(r),
        blocks: g.blocks.into_iter().map(r).collect(),
        pages: g
            .pages
            .into_iter()
            .map(|p| PageField {
                trim: r(p.trim),
                page: p.page,
                rotated: !p.rotated,
            })
            .collect(),
        folds: g.folds.into_iter().map(l).collect(),
        marks: g.marks.into_iter().map(l).collect(),
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Mapping {
    pub rect: Rect,
    pub bounds: BoxPt,
}

impl Mapping {
    fn scale(&self) -> f32 {
        self.rect.width() / self.bounds.w.max(1.0) as f32
    }

    pub fn pos(&self, x: f64, y: f64) -> Pos2 {
        let s = self.scale();
        pos2(
            self.rect.left() + (x - self.bounds.x) as f32 * s,
            self.rect.top() + (self.bounds.y + self.bounds.h - y) as f32 * s,
        )
    }

    pub fn rect(&self, b: BoxPt) -> Rect {
        Rect::from_two_pos(self.pos(b.x, b.y), self.pos(b.x + b.w, b.y + b.h))
    }
}

pub fn paint_paper(painter: &egui::Painter, map: &Mapping, g: &FaceGeometry) {
    if let Some(paper) = g.paper {
        painter.rect_filled(on_pixels(painter, map.rect(paper)), 0.0, sheet::PAPER);
    }
}

pub fn paint_face(painter: &egui::Painter, map: &Mapping, g: &FaceGeometry) {
    let Some(paper) = g.paper else {
        return;
    };
    let painter = painter.with_clip_rect(painter.clip_rect().intersect(map.rect(paper)));
    let edge = Stroke::new(1.0, sheet::PAGE_EDGE);
    for block in &g.blocks {
        painter.rect_stroke(
            on_pixels(&painter, map.rect(*block)),
            0.0,
            edge,
            egui::StrokeKind::Inside,
        );
    }
    let spine = Stroke::new(1.0, sheet::SPINE);
    for [(x0, y0), (x1, y1)] in &g.folds {
        let (a, b) = (map.pos(*x0, *y0), map.pos(*x1, *y1));
        let (a, b) = (snap(&painter, a), snap(&painter, b));
        painter.extend(egui::Shape::dashed_line(&[a, b], spine, 3.0, 3.0));
    }
    let font = egui::FontId::proportional(theme::PAGE_NUMBER_SIZE);
    for field in &g.pages {
        let label = match field.page {
            Some(page) => t::page_label(page),
            None => texts::blank(),
        };
        let galley = painter.layout_no_wrap(label, font.clone(), sheet::PAGE_NUMBER);
        let angle = if field.rotated {
            std::f32::consts::PI
        } else {
            0.0
        };
        painter.add(
            egui::epaint::TextShape::new(map.rect(field.trim).center(), galley, sheet::PAGE_NUMBER)
                .with_angle_and_anchor(angle, Align2::CENTER_CENTER),
        );
    }
    let ink = Stroke::new(1.0, sheet::MARKS);
    for [(x0, y0), (x1, y1)] in &g.marks {
        let (a, b) = (map.pos(*x0, *y0), map.pos(*x1, *y1));
        painter.line_segment([snap(&painter, a), snap(&painter, b)], ink);
    }
}

pub fn paint_overflow(painter: &egui::Painter, map: &Mapping, g: &FaceGeometry, color: Color32) {
    if let Some(content) = g.content {
        let rect = on_pixels(painter, map.rect(content));
        widgets::dashed_rect(painter, rect, Stroke::new(1.0, color), 3.0, 2.0);
    }
}

fn on_pixels(painter: &egui::Painter, rect: Rect) -> Rect {
    rect.round_to_pixels(painter.pixels_per_point())
}

fn snap(painter: &egui::Painter, p: Pos2) -> Pos2 {
    pos2(
        painter.round_to_pixel_center(p.x),
        painter.round_to_pixel_center(p.y),
    )
}

pub fn size_px(bounds: BoxPt, px_per_mm: f32) -> egui::Vec2 {
    vec2(
        (bounds.w / MM_TO_PT) as f32 * px_per_mm,
        (bounds.h / MM_TO_PT) as f32 * px_per_mm,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Mode;
    use imposematic_core::paper;

    fn a5(pages: usize, bleed_mm: f64) -> DocumentInfo {
        DocumentInfo {
            page_count: pages,
            detected_bleed_mm: bleed_mm,
            trim_size_mm: (148.0, 210.0),
        }
    }

    fn zine() -> Settings {
        let mut settings = Settings::default();
        settings.set_mode(Mode::Zine, 0);
        settings
    }

    fn mm(pt: f64) -> f64 {
        (pt / MM_TO_PT * 100.0).round() / 100.0
    }

    #[test]
    fn simple_fold() {
        let settings = zine();
        let drawing = Drawing::new(&a5(8, 3.0), &settings).unwrap();
        let bounds = drawing.bounds();
        assert_eq!((mm(bounds.w), mm(bounds.h)), (308.0, 222.0));
        let g = drawing.face(0, Face::Front);
        assert_eq!(g.pages.len(), 2);
        assert_eq!(g.pages[0].page, Some(8));
        assert_eq!(g.pages[1].page, Some(1));
        assert_eq!(mm(g.pages[0].trim.x), 6.0);
        assert_eq!(mm(g.pages[1].trim.x), 154.0);
        assert_eq!(g.blocks.len(), 1);
        assert_eq!(mm(g.blocks[0].w), 296.0);
        assert_eq!(mm(g.folds[0][0].0), 154.0);
        assert_eq!(g.marks.len(), 10);
        let first = g.marks[0];
        assert_eq!((mm(first[0].0), mm(first[1].0)), (3.0, 0.0));
        assert_eq!(mm(first[0].1), 6.0);
        let back = drawing.face(0, Face::Back);
        assert_eq!((back.pages[0].page, back.pages[1].page), (Some(2), Some(7)));
    }

    #[test]
    fn short_edge_rotates_back() {
        let mut settings = zine();
        settings.duplex = Duplex::ShortEdge;
        let drawing = Drawing::new(&a5(8, 0.0), &settings).unwrap();
        let front = drawing.face(0, Face::Front);
        let back = drawing.face(0, Face::Back);
        assert!(!front.pages[0].rotated);
        assert!(back.pages[0].rotated);
        assert!(back.pages[0].trim.x > back.pages[1].trim.x);
    }

    #[test]
    fn cross_fold() {
        let mut settings = zine();
        settings.fold_scheme = FoldScheme::Cross;
        let drawing = Drawing::new(&a5(8, 3.0), &settings).unwrap();
        let g = drawing.face(0, Face::Front);
        assert_eq!(g.pages.len(), 4);
        assert_eq!(g.blocks.len(), 2);
        assert!(g.pages[2].rotated && !g.pages[0].rotated);
        assert!(g.pages[2].trim.y > g.pages[0].trim.y);
        assert_eq!(g.folds.len(), 3);
    }

    #[test]
    fn overflow_bounds() {
        let mut settings = zine();
        settings.set_paper(
            paper::groups()
                .iter()
                .flat_map(|g| g.formats.iter())
                .find(|f| f.name == "A4"),
        );
        let drawing = Drawing::new(&a5(8, 3.0), &settings).unwrap();
        assert!(drawing.metrics.overflows);
        let bounds = drawing.bounds();
        assert_eq!((mm(bounds.w), mm(bounds.h)), (308.0, 222.0));
        let g = drawing.face(0, Face::Front);
        let paper = g.paper.unwrap();
        assert_eq!((mm(paper.w), mm(paper.h)), (297.0, 210.0));
        assert_eq!(mm(g.content.unwrap().x), -5.5);
    }

    #[test]
    fn mapping() {
        let map = Mapping {
            rect: Rect::from_min_size(pos2(10.0, 20.0), vec2(100.0, 50.0)),
            bounds: BoxPt::new(0.0, 0.0, 200.0, 100.0),
        };
        assert_eq!(map.pos(0.0, 0.0), pos2(10.0, 70.0));
        assert_eq!(map.pos(200.0, 100.0), pos2(110.0, 20.0));
    }
}
