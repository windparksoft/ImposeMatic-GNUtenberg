// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use lopdf::{Dictionary, Document, Object, ObjectId, Stream, StringFormat};

use super::copy::Copier;
use super::font::{FONT_COUNT, FontSet};
use super::inks::{Inks, MarkColor, scan_pages};
use super::layers;
use super::painter::{MARK_SPACE, Painter, TextAlign};
use super::pdfx::{self, PdfxClaim, XmpFields};
use super::source::{OutputIntentInfo, SourceDocument};
use super::{ExportOptions, ImposeError, OutputProfile, RenderError};
use crate::MM_TO_PT;
use crate::config::{BleedMode, Duplex, ImpositionConfig};
use crate::geometry::{Affine, Point, Rect};
use crate::i18n::{self, texts};
use crate::labels::{leaf_label, print_sheet_label, sheet_face_label, signature_sheet_label};
use crate::layout::{
    BindingStyle, CrossFoldSheet, Face, FoldScheme, GridMode, LayoutError, OutputSheet,
    PerfectSheet, build_cross_fold_layout, build_layout, build_perfect_layout,
    cross_packets_per_signature, grid_assignments, mirrored_cell_index, pad_to_multiple_of_two,
    resolve_signatures,
};
use crate::links::{PageInfo, PageLink, reference_geometry};
use crate::metrics::SheetMetrics;
use crate::output::write_whole;

#[derive(Debug, Clone, PartialEq)]
pub struct ImpositionOutcome {
    pub output_path: PathBuf,
    pub original_pages: usize,
    pub padded_pages: usize,
    pub signatures: Vec<usize>,
    pub output_pages: usize,
    pub bleed_mm: f64,
    pub print_sheets: usize,
    pub sheet_size_mm: (f64, f64),
    pub overflows_paper: bool,
    pub output_intent: Option<String>,
    pub pdfx: Option<PdfxClaim>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetFace {
    pub print_sheet: usize,
    pub face: Face,
    pub group: usize,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewGrouping {
    Signature,
    PrintSheet,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImposedPdf {
    pub bytes: Vec<u8>,
    pub outcome: ImpositionOutcome,
    pub faces: Vec<SheetFace>,
    pub grouping: PreviewGrouping,
    pub groups: usize,
    pub sheet_size_pt: (f64, f64),
}

pub fn default_output_path(source: &Path) -> PathBuf {
    let stem = source
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "output".to_string());
    source.with_file_name(format!("{stem}_imposed.pdf"))
}

pub fn impose_file(
    source: &Path,
    config: &ImpositionConfig,
    options: &ExportOptions,
    output: Option<&Path>,
) -> Result<ImpositionOutcome, ImposeError> {
    validate(config)?;
    let count = SourceDocument::open(source)?.page_count();
    impose(&PageLink::all_pages(source, count), config, options, output)
}

fn validate(config: &ImpositionConfig) -> Result<(), RenderError> {
    if config.thickness_mm < 0.0 {
        return Err(RenderError::NegativeThickness);
    }
    if let BleedMode::Manual(mm) = config.bleed
        && mm < 0.0
    {
        return Err(RenderError::InvalidBleed);
    }
    Ok(())
}

struct Resolver {
    links: Vec<PageLink>,
    docs: Vec<SourceDocument>,
    targets: Vec<Option<(usize, usize)>>,
    primary: usize,
}

impl Resolver {
    fn new(links: &[PageLink]) -> Result<Self, RenderError> {
        let mut docs: Vec<SourceDocument> = Vec::new();
        let mut by_path: HashMap<PathBuf, usize> = HashMap::new();
        let mut targets = Vec::with_capacity(links.len());
        for link in links {
            let PageLink::Page { path, page } = link else {
                targets.push(None);
                continue;
            };
            let index = match by_path.get(path) {
                Some(&index) => index,
                None => {
                    docs.push(SourceDocument::open(path)?);
                    by_path.insert(path.clone(), docs.len() - 1);
                    docs.len() - 1
                }
            };
            let available = docs[index].page_count();
            if *page < 1 || *page > available {
                return Err(RenderError::MissingPage {
                    path: path.clone(),
                    page: *page,
                    available,
                });
            }
            targets.push(Some((index, *page)));
        }
        let primary = targets
            .iter()
            .flatten()
            .map(|(index, _)| *index)
            .next()
            .ok_or(RenderError::NoLinkedPages)?;
        Ok(Resolver {
            links: links.to_vec(),
            docs,
            targets,
            primary,
        })
    }

    fn target(&self, position: Option<usize>) -> Option<(usize, usize)> {
        let index = position?.checked_sub(1)?;
        self.targets.get(index).copied().flatten()
    }

    fn label(&self, position: Option<usize>) -> String {
        let Some(link) = position
            .and_then(|p| p.checked_sub(1))
            .and_then(|i| self.links.get(i))
        else {
            return texts::added_blank();
        };
        let position = position.unwrap_or_default();
        if link.is_blank() {
            texts::inserted_blank(position)
        } else {
            position.to_string()
        }
    }

    fn page_infos(&self) -> Vec<PageInfo> {
        self.targets
            .iter()
            .flatten()
            .map(|&(doc, page)| self.docs[doc].page_info(page))
            .collect()
    }

    fn primary_path(&self) -> &Path {
        &self.docs[self.primary].path
    }
}

struct Session<'a> {
    resolver: &'a Resolver,
    config: &'a ImpositionConfig,
    metrics: SheetMetrics,
    target: Document,
    copier: Copier,
    sheet_bleed: f64,
    signatures: Vec<usize>,
    doc_name: String,
    date: String,
    thickness_pt: f64,
    mark_gap: f64,
    mark_len: f64,
    fonts: FontSet,
    page_inks: HashMap<(usize, usize), Inks>,
    separations: String,
}

impl Session<'_> {
    fn face_inks(&self, positions: &[Option<usize>]) -> Inks {
        let mut inks = Inks::default();
        for &position in positions {
            if let Some(page) = self.resolver.target(position)
                && let Some(own) = self.page_inks.get(&page)
            {
                inks.add(own);
            }
        }
        inks
    }

    fn font_size(&self) -> f64 {
        self.config.info_font_size_pt
    }

    fn info_offset(&self) -> f64 {
        self.config.info_offset_mm * MM_TO_PT
    }

    fn place(
        &mut self,
        painter: &mut Painter,
        position: Option<usize>,
        trim_target: Rect,
        clip: Rect,
        rotated: bool,
    ) -> Result<(), RenderError> {
        let Some((doc_index, page)) = self.resolver.target(position) else {
            return Ok(());
        };
        let source = &self.resolver.docs[doc_index];
        let form = self
            .copier
            .page_form(&mut self.target, doc_index, source, page)
            .map_err(|_| RenderError::UnreadablePage(position.unwrap_or_default()))?;
        let geo = source.geometry(page, self.config.bleed);
        let (shown_w, shown_h) = geo.trim_displayed;
        if shown_w <= 0.0 || shown_h <= 0.0 {
            return Err(RenderError::UnreadablePage(position.unwrap_or_default()));
        }
        let scale = (trim_target.width / shown_w).min(trim_target.height / shown_h);

        let clip_bleed = match self.config.bleed {
            BleedMode::Auto => (geo.bleed_pt * scale).min(self.sheet_bleed),
            BleedMode::Off => 0.0,
            BleedMode::Manual(_) => self.sheet_bleed,
        };
        let Some(visible) = clip.intersection(&trim_target.inset_by(-clip_bleed, -clip_bleed))
        else {
            return Ok(());
        };

        let mid = Point::new(geo.trim_content.mid_x(), geo.trim_content.mid_y());
        let mut transform = Affine::translate(-mid.x, -mid.y)
            .then(&Affine::rotate(-(geo.rotation as f64).to_radians()))
            .then(&Affine::scale(scale, scale));
        if rotated {
            transform = transform.then(&Affine::rotate(std::f64::consts::PI));
        }
        transform = transform.then(&Affine::translate(trim_target.mid_x(), trim_target.mid_y()));

        painter.save();
        painter.clip(&visible);
        painter.concat(&transform);
        painter.draw_form(form);
        painter.restore();
        Ok(())
    }

    fn info_label(
        &self,
        signature: usize,
        sheet_in_signature: usize,
        sheets_in_signature: impl Fn(usize) -> usize,
        unit_number: usize,
        unit_total: usize,
        face: Face,
    ) -> String {
        let is_unit = self.config.grid.is_active();
        let binding =
            (signature < self.signatures.len() && (!self.config.single || is_unit)).then(|| {
                signature_sheet_label(
                    (!self.config.single).then_some(signature + 1),
                    sheet_in_signature + 1,
                    sheets_in_signature(self.signatures[signature]),
                )
            });
        let print_sheet = (!is_unit).then(|| print_sheet_label(unit_number, unit_total));
        sheet_face_label(print_sheet.as_deref(), binding.as_deref(), Some(face))
    }

    fn sheet_face(
        &self,
        units: &Units,
        cells: &[Option<usize>],
        print_index: usize,
        print_total: usize,
        face: Face,
    ) -> SheetFace {
        let shown_face = (!(self.config.single_sided && self.metrics.perfect)).then_some(face);
        let print_sheet = || {
            sheet_face_label(
                Some(&print_sheet_label(print_index + 1, print_total)),
                None,
                shown_face,
            )
        };
        let unit = cells.first().copied().flatten();
        let (group, label) = match (unit, units) {
            (Some(unit), Units::Simple(layout)) if !self.config.grid.is_active() => {
                let sheet = layout[2 * unit + usize::from(face == Face::Back)];
                let label = self.info_label(
                    sheet.signature,
                    sheet.sheet,
                    |s| (s / 4).max(1),
                    unit + 1,
                    units.count(),
                    face,
                );
                (sheet.signature, label)
            }
            (Some(unit), Units::Cross(sheets)) if !self.config.grid.is_active() => {
                let sheet = sheets[unit];
                let label = self.info_label(
                    sheet.signature,
                    sheet.packet,
                    cross_packets_per_signature,
                    unit + 1,
                    units.count(),
                    face,
                );
                (sheet.signature, label)
            }
            _ => (print_index, print_sheet()),
        };
        SheetFace {
            print_sheet: print_index,
            face,
            group,
            label,
        }
    }

    fn info_text(&self, label: &str) -> String {
        format!(
            "{} · {} · {label} · {}",
            self.doc_name, self.date, self.separations
        )
    }

    fn draw_text(
        &mut self,
        painter: &mut Painter,
        text: &str,
        x: f64,
        y: f64,
        align: TextAlign,
        rotated: bool,
    ) {
        let size = self.font_size();
        painter.draw_text(&mut self.fonts, text, x, y, size, align, 0.6, rotated);
    }

    fn draw_unit_face(
        &mut self,
        painter: &mut Painter,
        sheet: &OutputSheet,
        unit_number: usize,
        unit_total: usize,
    ) -> Result<(), RenderError> {
        let m = self.metrics;
        let spine_x = m.spine_x();
        let d = sheet.left.creep as f64 * self.thickness_pt;
        let left_trim = Rect::new(m.margin + d, m.margin, m.trim_w, m.trim_h);
        let left_clip = Rect::new(0.0, 0.0, spine_x, m.unit_h);
        let right_trim = Rect::new(spine_x - d, m.margin, m.trim_w, m.trim_h);
        let right_clip = Rect::new(spine_x, 0.0, m.unit_w - spine_x, m.unit_h);
        self.place(painter, sheet.left.page, left_trim, left_clip, false)?;
        self.place(painter, sheet.right.page, right_trim, right_clip, false)?;

        draw_marks(
            painter,
            m.unit_w,
            m.unit_h,
            m.margin,
            Some(spine_x),
            self.mark_gap,
            self.mark_len,
            self.config.crop_marks,
            self.config.fold_marks,
        );

        if self.config.info_line {
            let label = self.info_label(
                sheet.signature,
                sheet.sheet,
                |s| (s / 4).max(1),
                unit_number,
                unit_total,
                sheet.face,
            );
            let y = (m.margin - self.info_offset() - self.font_size()).max(2.0);
            let text = self.info_text(&label);
            self.draw_text(painter, &text, m.margin, y, TextAlign::Left, false);
        }
        if self.config.page_numbers {
            let y = m.margin + m.trim_h + self.info_offset();
            let left = self.resolver.label(sheet.left.page);
            let right = self.resolver.label(sheet.right.page);
            self.draw_text(
                painter,
                &left,
                m.margin + m.trim_w / 2.0,
                y,
                TextAlign::Center,
                false,
            );
            self.draw_text(
                painter,
                &right,
                spine_x + m.trim_w / 2.0,
                y,
                TextAlign::Center,
                false,
            );
        }
        Ok(())
    }

    fn draw_perfect_face(
        &mut self,
        painter: &mut Painter,
        page: Option<usize>,
        face: Face,
        sheet_number: usize,
        sheet_total: usize,
    ) -> Result<(), RenderError> {
        let m = self.metrics;
        let trim = Rect::new(m.margin, m.margin, m.trim_w, m.trim_h);
        let clip = Rect::new(0.0, 0.0, m.unit_w, m.unit_h);
        self.place(painter, page, trim, clip, false)?;
        draw_marks(
            painter,
            m.unit_w,
            m.unit_h,
            m.margin,
            None,
            self.mark_gap,
            self.mark_len,
            self.config.crop_marks,
            false,
        );
        if self.config.info_line {
            let shown_face = (!self.config.single_sided).then_some(face);
            let label = if self.config.grid.is_active() {
                sheet_face_label(
                    None,
                    Some(&leaf_label(sheet_number, sheet_total)),
                    shown_face,
                )
            } else {
                sheet_face_label(
                    Some(&print_sheet_label(sheet_number, sheet_total)),
                    None,
                    shown_face,
                )
            };
            let y = (m.margin - self.info_offset() - self.font_size()).max(2.0);
            let text = self.info_text(&label);
            self.draw_text(painter, &text, m.margin, y, TextAlign::Left, false);
        }
        if self.config.page_numbers {
            let label = self.resolver.label(page);
            let y = m.margin + m.trim_h + self.info_offset();
            self.draw_text(
                painter,
                &label,
                m.margin + m.trim_w / 2.0,
                y,
                TextAlign::Center,
                false,
            );
        }
        Ok(())
    }

    fn draw_cross_unit_face(
        &mut self,
        painter: &mut Painter,
        sheet: &CrossFoldSheet,
        face: Face,
        unit_number: usize,
        unit_total: usize,
    ) -> Result<(), RenderError> {
        let m = self.metrics;
        let cells = match face {
            Face::Front => sheet.front,
            Face::Back => sheet.back,
        };
        for cell in &cells {
            let direction = if cell.column == 0 { 1.0 } else { -1.0 };
            let d = cell.creep as f64 * self.thickness_pt * direction;
            let target = m.panel_trim_rect(cell.row, cell.column).offset_by(d, 0.0);
            let clip = m.panel_clip_rect(cell.row, cell.column);
            self.place(painter, cell.page, target, clip, cell.rotated())?;
        }
        if self.config.signature_marks && face == Face::Front {
            draw_signature_mark(painter, &m, self.config, unit_number - 1, unit_total);
        }
        draw_cross_marks(painter, &m, self.config, self.mark_gap, self.mark_len);

        if self.config.info_line {
            let label = self.info_label(
                sheet.signature,
                sheet.packet,
                cross_packets_per_signature,
                unit_number,
                unit_total,
                face,
            );
            let y = (m.margin - self.info_offset() - self.font_size()).max(2.0);
            let text = self.info_text(&label);
            self.draw_text(painter, &text, m.margin, y, TextAlign::Left, false);
        }
        if self.config.page_numbers {
            for cell in &cells {
                let rect = m.panel_trim_rect(cell.row, cell.column);
                let y = if cell.row == 1 {
                    rect.max_y() + self.info_offset()
                } else {
                    (rect.min_y() - self.info_offset() - self.font_size()).max(2.0)
                };
                let label = self.resolver.label(cell.page);
                self.draw_text(
                    painter,
                    &label,
                    rect.mid_x(),
                    y,
                    TextAlign::Center,
                    cell.rotated(),
                );
            }
        }
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_marks(
    painter: &mut Painter,
    sheet_w: f64,
    sheet_h: f64,
    margin: f64,
    spine_x: Option<f64>,
    gap: f64,
    len: f64,
    crop_marks: bool,
    fold_marks: bool,
) {
    if !crop_marks && !fold_marks {
        return;
    }
    if margin < gap + len - 0.5 {
        return;
    }
    let (x0, x1) = (margin, sheet_w - margin);
    let (y0, y1) = (margin, sheet_h - margin);
    painter.save();
    painter.set_line_width(0.4);
    if crop_marks {
        for (cx, dir_x) in [(x0, -1.0), (x1, 1.0)] {
            for (cy, dir_y) in [(y0, -1.0), (y1, 1.0)] {
                painter.move_to(Point::new(cx + dir_x * gap, cy));
                painter.line_to(Point::new(cx + dir_x * (gap + len), cy));
                painter.move_to(Point::new(cx, cy + dir_y * gap));
                painter.line_to(Point::new(cx, cy + dir_y * (gap + len)));
            }
        }
        painter.stroke();
    }
    if fold_marks && let Some(spine_x) = spine_x {
        painter.set_line_dash(0.0, &[1.6, 1.6]);
        painter.move_to(Point::new(spine_x, y1 + gap));
        painter.line_to(Point::new(spine_x, y1 + gap + len));
        painter.move_to(Point::new(spine_x, y0 - gap));
        painter.line_to(Point::new(spine_x, y0 - gap - len));
        painter.stroke();
    }
    painter.restore();
}

fn draw_cross_marks(
    painter: &mut Painter,
    m: &SheetMetrics,
    config: &ImpositionConfig,
    gap: f64,
    len: f64,
) {
    if !config.crop_marks && !config.fold_marks && !config.fold_cross {
        return;
    }
    let (x0, x1) = (m.margin, m.unit_w - m.margin);
    let y_foot_low = m.margin;
    let y_head_low = m.margin + m.trim_h;
    let y_head_high = m.unit_h - m.margin - m.trim_h;
    let y_foot_high = m.unit_h - m.margin;
    let free_in_gap = m.head_gap - 2.0 * gap;
    let outer_fits = m.margin >= gap + len - 0.5;

    painter.save();
    painter.set_line_width(0.4);

    if config.crop_marks && free_in_gap > 0.3 {
        let lower = y_head_low + gap;
        let upper = y_head_high - gap;
        for x in [x0, x1] {
            if free_in_gap >= 2.0 * len {
                painter.move_to(Point::new(x, lower));
                painter.line_to(Point::new(x, lower + len));
                painter.move_to(Point::new(x, upper - len));
                painter.line_to(Point::new(x, upper));
            } else {
                painter.move_to(Point::new(x, lower));
                painter.line_to(Point::new(x, upper));
            }
        }
        painter.stroke();
    }

    if config.crop_marks && outer_fits {
        let ys: Vec<f64> = if m.head_gap < 0.5 {
            vec![y_foot_low, y_head_low, y_foot_high]
        } else {
            vec![y_foot_low, y_head_low, y_head_high, y_foot_high]
        };
        for y in ys {
            painter.move_to(Point::new(x0 - gap, y));
            painter.line_to(Point::new(x0 - gap - len, y));
            painter.move_to(Point::new(x1 + gap, y));
            painter.line_to(Point::new(x1 + gap + len, y));
        }
        for x in [x0, x1] {
            painter.move_to(Point::new(x, y_foot_low - gap));
            painter.line_to(Point::new(x, y_foot_low - gap - len));
            painter.move_to(Point::new(x, y_foot_high + gap));
            painter.line_to(Point::new(x, y_foot_high + gap + len));
        }
        painter.stroke();
    }

    painter.set_line_dash(0.0, &[1.6, 1.6]);

    if config.fold_marks && outer_fits {
        let fold_y = m.fold_y();
        let spine_x = m.spine_x();
        painter.move_to(Point::new(x0 - gap, fold_y));
        painter.line_to(Point::new(x0 - gap - len, fold_y));
        painter.move_to(Point::new(x1 + gap, fold_y));
        painter.line_to(Point::new(x1 + gap + len, fold_y));
        painter.move_to(Point::new(spine_x, y_foot_low - gap));
        painter.line_to(Point::new(spine_x, y_foot_low - gap - len));
        painter.move_to(Point::new(spine_x, y_foot_high + gap));
        painter.line_to(Point::new(spine_x, y_foot_high + gap + len));
        painter.stroke();
    }

    if config.fold_cross && free_in_gap > 0.6 {
        let cross = 3.0 * MM_TO_PT;
        let vertical = cross.min(free_in_gap / 2.0);
        let (spine_x, fold_y) = (m.spine_x(), m.fold_y());
        painter.move_to(Point::new(spine_x - cross, fold_y));
        painter.line_to(Point::new(spine_x + cross, fold_y));
        painter.move_to(Point::new(spine_x, fold_y - vertical));
        painter.line_to(Point::new(spine_x, fold_y + vertical));
        painter.stroke();
    }
    painter.restore();
}

fn draw_signature_mark(
    painter: &mut Painter,
    m: &SheetMetrics,
    config: &ImpositionConfig,
    index: usize,
    count: usize,
) {
    let height = (2.0 * MM_TO_PT).min(m.head_gap);
    if height < 0.5 || count == 0 {
        return;
    }
    let (length, slots) = match config.signature_mark_width_mm {
        Some(manual) if manual > 0.0 => {
            let length = manual * MM_TO_PT;
            (length, ((m.trim_w / length.max(0.5)) as usize).max(1))
        }
        _ => (m.trim_w / count as f64, count),
    };
    let x = m.spine_x() + (index % slots) as f64 * length;
    let tint = config.signature_mark_opacity.clamp(0.02, 1.0);
    let width = length.min(m.spine_x() + m.trim_w - x);
    if width <= 0.2 {
        return;
    }
    painter.fill(
        &Rect::new(x, m.fold_y() - height / 2.0, width, height),
        tint,
    );
}

fn draw_unit_marks(painter: &mut Painter, w: f64, h: f64) {
    let len = 3.0 * MM_TO_PT;
    painter.save();
    painter.set_line_width(0.4);
    for (cx, dx) in [(0.0, 1.0), (w, -1.0)] {
        for (cy, dy) in [(0.0, 1.0), (h, -1.0)] {
            painter.move_to(Point::new(cx, cy));
            painter.line_to(Point::new(cx + dx * len, cy));
            painter.move_to(Point::new(cx, cy));
            painter.line_to(Point::new(cx, cy + dy * len));
        }
    }
    painter.stroke();
    painter.restore();
}

enum Units {
    Simple(Vec<OutputSheet>),
    Cross(Vec<CrossFoldSheet>),
    Perfect(Vec<PerfectSheet>),
}

impl Units {
    fn count(&self) -> usize {
        match self {
            Units::Simple(layout) => layout.len() / 2,
            Units::Cross(sheets) => sheets.len(),
            Units::Perfect(sheets) => sheets.len(),
        }
    }

    fn positions(&self, unit: usize, face: Face) -> Vec<Option<usize>> {
        match self {
            Units::Simple(layout) => {
                let sheet = layout[2 * unit + usize::from(face == Face::Back)];
                vec![sheet.left.page, sheet.right.page]
            }
            Units::Cross(sheets) => {
                let cells = match face {
                    Face::Front => sheets[unit].front,
                    Face::Back => sheets[unit].back,
                };
                cells.iter().map(|cell| cell.page).collect()
            }
            Units::Perfect(sheets) => vec![match face {
                Face::Front => sheets[unit].front,
                Face::Back => sheets[unit].back,
            }],
        }
    }
}

pub fn impose(
    links: &[PageLink],
    config: &ImpositionConfig,
    options: &ExportOptions,
    output: Option<&Path>,
) -> Result<ImpositionOutcome, ImposeError> {
    let Assembled {
        mut document,
        mut outcome,
        ..
    } = assemble(links, config, options)?;
    if let Some(output) = output {
        outcome.output_path = output.to_path_buf();
    }
    let path = &outcome.output_path;
    write_whole(path, |mut out| document.save_to(&mut out))
        .map_err(|_| RenderError::CannotCreateOutput(path.clone()))?;
    Ok(outcome)
}

pub fn impose_pdf(
    links: &[PageLink],
    config: &ImpositionConfig,
    options: &ExportOptions,
) -> Result<ImposedPdf, ImposeError> {
    let Assembled {
        mut document,
        outcome,
        faces,
        grouping,
        groups,
        sheet_size_pt,
    } = assemble(links, config, options)?;
    let mut bytes = Vec::new();
    document
        .save_to(&mut bytes)
        .map_err(|_| RenderError::CannotCreateOutput(outcome.output_path.clone()))?;
    Ok(ImposedPdf {
        bytes,
        outcome,
        faces,
        grouping,
        groups,
        sheet_size_pt,
    })
}

struct Assembled {
    document: Document,
    outcome: ImpositionOutcome,
    faces: Vec<SheetFace>,
    grouping: PreviewGrouping,
    groups: usize,
    sheet_size_pt: (f64, f64),
}

fn assemble(
    links: &[PageLink],
    config: &ImpositionConfig,
    options: &ExportOptions,
) -> Result<Assembled, ImposeError> {
    validate(config)?;
    if links.is_empty() {
        return Err(LayoutError::EmptyDocument.into());
    }
    let resolver = Resolver::new(links)?;
    let original_pages = links.len();
    let perfect = config.binding == BindingStyle::Perfect;
    let cross = !perfect && config.fold_scheme == FoldScheme::Cross;

    let (signatures, units) = if perfect {
        (
            Vec::new(),
            Units::Perfect(build_perfect_layout(original_pages, config.single_sided)),
        )
    } else {
        let signatures = resolve_signatures(
            original_pages,
            config.single,
            &config.signatures,
            config.fold_scheme,
        )?;
        let units = if cross {
            Units::Cross(build_cross_fold_layout(
                &signatures,
                original_pages,
                config.right_to_left,
            ))
        } else {
            Units::Simple(build_layout(
                &signatures,
                original_pages,
                config.right_to_left,
            ))
        };
        (signatures, units)
    };

    let reference = reference_geometry(&resolver.page_infos()).ok_or(RenderError::NoLinkedPages)?;
    let bleed = reference.bleed_pt(config.bleed);
    let metrics = SheetMetrics::new(
        reference.trim_width_pt,
        reference.trim_height_pt,
        bleed,
        config,
    );

    let doc_name = config.document_name.clone().unwrap_or_else(|| {
        resolver
            .primary_path()
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    });
    let output_path = default_output_path(resolver.primary_path());

    let intents: Vec<Option<OutputIntentInfo>> =
        resolver.docs.iter().map(|d| d.output_intent()).collect();
    let same_condition = match intents.split_first() {
        Some((Some(first), rest)) => rest.iter().all(|intent| {
            intent
                .as_ref()
                .is_some_and(|i| i.condition_key() == first.condition_key())
        }),
        _ => false,
    };
    let claims: Vec<Option<PdfxClaim>> = resolver.docs.iter().map(|d| d.pdfx()).collect();
    let claim = pdfx::common_claim(claims.iter().map(Option::as_ref))
        .filter(|_| options.output_profile != OutputProfile::None && same_condition);
    let sources_declare = intents.iter().any(Option::is_some);
    let minimum = if claim.as_ref().is_some_and(PdfxClaim::requires_pdf_13) {
        (1, 3)
    } else {
        (1, 4)
    };
    let minimum = match &options.output_profile {
        OutputProfile::Profile(profile) if !sources_declare => {
            minimum.max(profile.minimum_pdf_version())
        }
        _ => minimum,
    };
    let version = resolver
        .docs
        .iter()
        .map(SourceDocument::version)
        .max()
        .unwrap_or(minimum)
        .max(minimum);
    let now = jiff::ZonedDateTime::now();

    let mut session = Session {
        resolver: &resolver,
        config,
        metrics,
        target: Document::with_version(format!("{}.{}", version.0, version.1)),
        copier: Copier::default(),
        sheet_bleed: bleed,
        signatures: signatures.clone(),
        doc_name: doc_name.clone(),
        date: now.strftime("%Y-%m-%d %H:%M").to_string(),
        thickness_pt: config.thickness_mm * MM_TO_PT,
        mark_gap: config.mark_offset_mm * MM_TO_PT,
        mark_len: metrics.mark_length,
        fonts: FontSet::default(),
        page_inks: scan_pages(&resolver.docs, resolver.targets.iter().flatten().copied()),
        separations: String::new(),
    };

    let grid_mode = if config.grid.is_active() {
        config.grid.mode
    } else {
        GridMode::Off
    };
    let assignments = grid_assignments(units.count(), grid_mode, metrics.columns * metrics.rows);
    let faces: &[Face] = if perfect && config.single_sided {
        &[Face::Front]
    } else {
        &[Face::Front, Face::Back]
    };

    let (painters, sheet_faces) = paint_sheets(&mut session, &units, &assignments, faces)?;

    let pages_id = session.target.new_object_id();
    let font_ids: Vec<Option<ObjectId>> = (0..FONT_COUNT)
        .map(|font| {
            session
                .fonts
                .is_used(font)
                .then(|| session.target.new_object_id())
        })
        .collect();
    let mut mark_spaces: HashMap<MarkColor, ObjectId> = HashMap::new();
    let mut kids = Vec::with_capacity(painters.len());
    for painter in &painters {
        let mut xobjects = Dictionary::new();
        for (index, &form) in painter.forms.iter().enumerate() {
            xobjects.set(format!("P{}", index + 1), Object::Reference(form));
        }
        let mut resources = Dictionary::new();
        if !painter.forms.is_empty() {
            resources.set("XObject", Object::Dictionary(xobjects));
        }
        if painter.uses_font() {
            let mut fonts = Dictionary::new();
            for (font, used) in painter.fonts.iter().enumerate() {
                if let (true, Some(id)) = (*used, font_ids[font]) {
                    fonts.set(format!("F{}", font + 1), Object::Reference(id));
                }
            }
            resources.set("Font", Object::Dictionary(fonts));
        }
        if painter.uses_mark_space {
            let id = match mark_spaces.get(&painter.mark) {
                Some(&id) => id,
                None => {
                    let space = painter
                        .mark
                        .space_object(&mut session.target)
                        .unwrap_or(Object::Name(b"DeviceCMYK".to_vec()));
                    let id = session.target.add_object(space);
                    mark_spaces.insert(painter.mark.clone(), id);
                    id
                }
            };
            let mut spaces = Dictionary::new();
            spaces.set(MARK_SPACE, Object::Reference(id));
            resources.set("ColorSpace", Object::Dictionary(spaces));
        }
        let mut content = Stream::new(Dictionary::new(), painter.content());
        let _ = content.compress();
        let content_id = session.target.add_object(content);

        let mut page = Dictionary::new();
        page.set("Type", Object::Name(b"Page".to_vec()));
        page.set("Parent", Object::Reference(pages_id));
        page.set(
            "MediaBox",
            Object::Array(vec![
                Object::Integer(0),
                Object::Integer(0),
                Object::Real(metrics.print_w as f32),
                Object::Real(metrics.print_h as f32),
            ]),
        );
        if claim.is_some() {
            page.set(
                "TrimBox",
                Object::Array(vec![
                    Object::Integer(0),
                    Object::Integer(0),
                    Object::Real(metrics.print_w as f32),
                    Object::Real(metrics.print_h as f32),
                ]),
            );
        }
        page.set("Resources", Object::Dictionary(resources));
        page.set("Contents", Object::Reference(content_id));
        kids.push(Object::Reference(session.target.add_object(page)));
    }
    for (font, id) in font_ids.iter().enumerate() {
        if let Some(id) = *id {
            session
                .fonts
                .write(&mut session.target, font, id)
                .map_err(|_| RenderError::CannotCreateOutput(output_path.clone()))?;
        }
    }
    let mut pages = Dictionary::new();
    pages.set("Type", Object::Name(b"Pages".to_vec()));
    pages.set("Count", Object::Integer(kids.len() as i64));
    pages.set("Kids", Object::Array(kids));
    session
        .target
        .objects
        .insert(pages_id, Object::Dictionary(pages));

    let mut catalog = Dictionary::new();
    catalog.set("Type", Object::Name(b"Catalog".to_vec()));
    catalog.set("Pages", Object::Reference(pages_id));
    if let Some(properties) = layers::merge(&session.copier, &resolver.docs, &doc_name, text_string)
    {
        catalog.set("OCProperties", Object::Dictionary(properties));
    }
    let output_intent = write_output_intents(&mut session, &mut catalog, options, sources_declare);
    let claim = claim.filter(|_| catalog.has(b"OutputIntents"));
    let trapped = resolver.docs.iter().all(|d| d.trapped() == Some(true));
    let id = document_id(&doc_name, &now);
    if let Some(claim) = &claim
        && !claim.requires_pdf_13()
    {
        let packet = pdfx::xmp_packet(&XmpFields {
            title: &doc_name,
            creator_tool: i18n::APP_NAME,
            producer: &options.producer,
            date: &xmp_date(&now),
            trapped,
            document_id: &format!("uuid:{}", uuid(&id)),
            claim,
        });
        let mut dict = Dictionary::new();
        dict.set("Type", Object::Name(b"Metadata".to_vec()));
        dict.set("Subtype", Object::Name(b"XML".to_vec()));
        let mut stream = Stream::new(dict, packet.into_bytes());
        stream.allows_compression = false;
        let metadata_id = session.target.add_object(stream);
        catalog.set("Metadata", Object::Reference(metadata_id));
    }
    let catalog_id = session.target.add_object(catalog);

    let mut info = Dictionary::new();
    info.set("Title", text_string(&doc_name));
    info.set("Producer", text_string(&options.producer));
    info.set("Creator", text_string(i18n::APP_NAME));
    info.set("CreationDate", Object::string_literal(pdf_date(&now)));
    info.set("ModDate", Object::string_literal(pdf_date(&now)));
    if let Some(claim) = &claim {
        info.set("GTS_PDFXVersion", text_string(&claim.version));
        if let Some(conformance) = &claim.conformance {
            info.set("GTS_PDFXConformance", text_string(conformance));
        }
        let value: &[u8] = if trapped { b"True" } else { b"False" };
        info.set("Trapped", Object::Name(value.to_vec()));
    }
    let info_id = session.target.add_object(info);
    let id_string = Object::String(id.to_vec(), StringFormat::Hexadecimal);
    session
        .target
        .trailer
        .set("ID", Object::Array(vec![id_string.clone(), id_string]));
    session
        .target
        .trailer
        .set("Root", Object::Reference(catalog_id));
    session
        .target
        .trailer
        .set("Info", Object::Reference(info_id));

    let padded_pages = match &units {
        Units::Perfect(_) if config.single_sided => original_pages,
        Units::Perfect(_) => pad_to_multiple_of_two(original_pages),
        Units::Cross(sheets) => sheets.len() * 8,
        Units::Simple(_) => signatures.iter().sum(),
    };
    let (grouping, groups) = if perfect || config.grid.is_active() {
        (PreviewGrouping::PrintSheet, assignments.len())
    } else {
        (PreviewGrouping::Signature, signatures.len())
    };
    let outcome = ImpositionOutcome {
        output_path,
        original_pages,
        padded_pages,
        signatures,
        output_pages: painters.len(),
        bleed_mm: bleed / MM_TO_PT,
        print_sheets: assignments.len(),
        sheet_size_mm: metrics.print_size_mm(),
        overflows_paper: metrics.overflows,
        output_intent,
        pdfx: claim,
    };
    Ok(Assembled {
        document: session.target,
        outcome,
        faces: sheet_faces,
        grouping,
        groups,
        sheet_size_pt: (metrics.print_w, metrics.print_h),
    })
}

fn paint_sheets(
    session: &mut Session<'_>,
    units: &Units,
    assignments: &[Vec<Option<usize>>],
    faces: &[Face],
) -> Result<(Vec<Painter>, Vec<SheetFace>), RenderError> {
    let m = session.metrics;
    let config = session.config;
    let unit_total = units.count();
    let mut painters = Vec::with_capacity(assignments.len() * faces.len());
    let mut sheet_faces = Vec::with_capacity(assignments.len() * faces.len());
    for (print_index, cells) in assignments.iter().enumerate() {
        for &face in faces {
            sheet_faces.push(session.sheet_face(
                units,
                cells,
                print_index,
                assignments.len(),
                face,
            ));
            let positions: Vec<Option<usize>> = cells
                .iter()
                .flatten()
                .flat_map(|&unit| units.positions(unit, face))
                .collect();
            let inks = session.face_inks(&positions);
            session.separations = inks.separations_text();
            let mut painter = Painter::new(inks.mark_color());
            painter.save();
            if config.duplex == Duplex::ShortEdge && face == Face::Back {
                painter.concat(
                    &Affine::rotate(std::f64::consts::PI)
                        .then(&Affine::translate(m.print_w, m.print_h)),
                );
            }
            let origin = m.content_origin(face);
            painter.translate(origin.x, origin.y);

            for (cell_index, unit) in cells.iter().enumerate() {
                let cell = match face {
                    Face::Back => mirrored_cell_index(cell_index, m.columns),
                    Face::Front => cell_index,
                };
                let cell_origin = m.cell_origin(cell);
                painter.save();
                painter.translate(cell_origin.x, cell_origin.y);
                match (unit, units) {
                    (Some(unit), Units::Cross(sheets)) => {
                        session.draw_cross_unit_face(
                            &mut painter,
                            &sheets[*unit],
                            face,
                            unit + 1,
                            unit_total,
                        )?;
                    }
                    (Some(unit), Units::Perfect(sheets)) => {
                        let leaf = sheets[*unit];
                        let page = match face {
                            Face::Front => leaf.front,
                            Face::Back => leaf.back,
                        };
                        session.draw_perfect_face(
                            &mut painter,
                            page,
                            face,
                            unit + 1,
                            unit_total,
                        )?;
                    }
                    (Some(unit), Units::Simple(layout)) => {
                        let index = 2 * unit + usize::from(face == Face::Back);
                        let sheet = layout[index];
                        session.draw_unit_face(&mut painter, &sheet, unit + 1, unit_total)?;
                    }
                    (None, _) => {
                        if config.page_numbers {
                            let y = m.margin + m.trim_h + session.info_offset();
                            session.draw_text(
                                &mut painter,
                                &texts::blank(),
                                m.unit_w / 2.0,
                                y,
                                TextAlign::Center,
                                false,
                            );
                        }
                    }
                }
                if config.grid.is_active() && config.grid.unit_marks {
                    draw_unit_marks(&mut painter, m.unit_w, m.unit_h);
                }
                painter.restore();
            }

            if m.footer_h > 0.0 {
                let shown_face = (!(config.single_sided && m.perfect)).then_some(face);
                let label = sheet_face_label(
                    Some(&print_sheet_label(print_index + 1, assignments.len())),
                    None,
                    shown_face,
                );
                let text = format!("{label} · {}", session.separations);
                session.draw_text(&mut painter, &text, 6.0, 4.0, TextAlign::Left, false);
            }
            painter.restore();
            painters.push(painter);
        }
    }
    Ok((painters, sheet_faces))
}

fn write_output_intents(
    session: &mut Session<'_>,
    catalog: &mut Dictionary,
    options: &ExportOptions,
    sources_declare: bool,
) -> Option<String> {
    match &options.output_profile {
        OutputProfile::None => None,
        OutputProfile::FromFirstPdf | OutputProfile::Profile(_) if sources_declare => {
            let primary = session.resolver.primary;
            let source = &session.resolver.docs[primary];
            let intents = source.doc.catalog().ok()?.get(b"OutputIntents").ok()?;
            let copied = session
                .copier
                .copy(&mut session.target, primary, &source.doc, intents, 1)
                .ok()?;
            catalog.set("OutputIntents", copied);
            source.output_intent().map(|i| i.display_name())
        }
        OutputProfile::FromFirstPdf => None,
        OutputProfile::Profile(profile) => {
            let mut dict = Dictionary::new();
            dict.set("N", Object::Integer(i64::from(profile.components)));
            let mut stream = Stream::new(dict, profile.data.clone());
            let _ = stream.compress();
            let profile_id = session.target.add_object(stream);
            let mut intent = Dictionary::new();
            intent.set("Type", Object::Name(b"OutputIntent".to_vec()));
            intent.set("S", Object::Name(b"GTS_PDFX".to_vec()));
            intent.set("OutputConditionIdentifier", text_string("Custom"));
            intent.set("OutputCondition", text_string(&profile.name));
            intent.set("Info", text_string(&profile.name));
            intent.set("RegistryName", text_string(""));
            intent.set("DestOutputProfile", Object::Reference(profile_id));
            catalog.set(
                "OutputIntents",
                Object::Array(vec![Object::Dictionary(intent)]),
            );
            Some(profile.name.clone())
        }
    }
}

fn text_string(text: &str) -> Object {
    if text.is_ascii() {
        return Object::String(text.as_bytes().to_vec(), StringFormat::Literal);
    }
    let mut bytes = vec![0xFE, 0xFF];
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_be_bytes());
    }
    Object::String(bytes, StringFormat::Hexadecimal)
}

fn xmp_date(now: &jiff::ZonedDateTime) -> String {
    let offset = now.offset().seconds();
    let sign = if offset < 0 { '-' } else { '+' };
    let minutes = offset.abs() / 60;
    format!(
        "{}{sign}{:02}:{:02}",
        now.strftime("%Y-%m-%dT%H:%M:%S"),
        minutes / 60,
        minutes % 60
    )
}

fn document_id(name: &str, now: &jiff::ZonedDateTime) -> [u8; 16] {
    use std::hash::BuildHasher;
    let state = std::collections::hash_map::RandomState::new();
    let mut id = [0u8; 16];
    for (half, chunk) in id.as_chunks_mut::<8>().0.iter_mut().enumerate() {
        let hash = state.hash_one((half, name, now.timestamp().as_nanosecond()));
        *chunk = hash.to_be_bytes();
    }
    id
}

fn uuid(id: &[u8; 16]) -> String {
    let mut bytes = *id;
    bytes[6] = (bytes[6] & 0x0F) | 0x40;
    bytes[8] = (bytes[8] & 0x3F) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

fn pdf_date(now: &jiff::ZonedDateTime) -> String {
    let offset = now.offset().seconds();
    let sign = if offset < 0 { '-' } else { '+' };
    let minutes = offset.abs() / 60;
    format!(
        "D:{}{sign}{:02}'{:02}'",
        now.strftime("%Y%m%d%H%M%S"),
        minutes / 60,
        minutes % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_name() {
        assert_eq!(
            default_output_path(Path::new("druck/zine.pdf")),
            PathBuf::from("druck/zine_imposed.pdf")
        );
    }

    #[test]
    fn pdf_dates() {
        let zoned: jiff::ZonedDateTime = "2026-10-09T14:32:00+02:00[+02:00]".parse().unwrap();
        assert_eq!(pdf_date(&zoned), "D:20261009143200+02'00'");
        let zoned: jiff::ZonedDateTime = "2026-10-09T14:32:00-03:30[-03:30]".parse().unwrap();
        assert_eq!(pdf_date(&zoned), "D:20261009143200-03'30'");
    }

    #[test]
    fn xmp_dates_and_ids() {
        let zoned: jiff::ZonedDateTime = "2026-10-09T14:32:00+02:00[+02:00]".parse().unwrap();
        assert_eq!(xmp_date(&zoned), "2026-10-09T14:32:00+02:00");
        let id = document_id("zine", &zoned);
        assert_ne!(id, document_id("zine2", &zoned));
        let text = uuid(&[0xFF; 16]);
        assert_eq!(text, "ffffffff-ffff-4fff-bfff-ffffffffffff");
    }

    #[test]
    fn text_strings() {
        assert_eq!(
            text_string("Zine"),
            Object::String(b"Zine".to_vec(), StringFormat::Literal)
        );
        assert_eq!(
            text_string("Ü"),
            Object::String(vec![0xFE, 0xFF, 0x00, 0xDC], StringFormat::Hexadecimal)
        );
    }
}
