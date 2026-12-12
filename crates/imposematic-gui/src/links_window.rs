// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::collections::BTreeSet;
use std::path::PathBuf;

use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, Key, Layout, Modifiers, Rect, RichText, Sense,
    Stroke, StrokeKind, TextStyle, Ui, UiBuilder, Vec2, pos2, vec2,
};
use imposematic_core::{BleedMode, PageLink};

use crate::links::{
    ClickModifiers, LinkStore, RowDisplay, RowId, Severity, bleed_text, drop_index, file_name,
    is_pdf, mm_text, move_changes_order, page_list_text,
};
use crate::preview::{Preview, ThumbJob, ThumbKey, ThumbState};
use crate::texts as t;
use crate::theme::{self, Palette, sheet};
use crate::widgets::{self, ButtonKind};

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    AddPdfs,
    Dropped {
        paths: Vec<PathBuf>,
        at: Option<usize>,
    },
    Refresh(Option<PathBuf>),
    Relink(PathBuf),
    Reveal(PathBuf),
}

pub struct Env<'a> {
    pub store: &'a mut LinkStore,
    pub preview: &'a mut Preview,
    pub mode: BleedMode,
    pub bleed_mm: f64,
    pub commands: &'a mut Vec<Command>,
    pub modal: bool,
    pub profile_notice: bool,
}

pub struct LinksWindow {
    pub open: bool,
    pub preview_on: bool,
    drag: Option<BTreeSet<RowId>>,
    scroll_to: Option<usize>,
    focused: bool,
}

impl Default for LinksWindow {
    fn default() -> Self {
        LinksWindow {
            open: false,
            preview_on: true,
            drag: None,
            scroll_to: None,
            focused: false,
        }
    }
}

impl LinksWindow {
    pub fn with_preview(preview_on: bool) -> Self {
        LinksWindow {
            preview_on,
            ..LinksWindow::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Column {
    Number,
    File,
    Page,
    Width,
    Height,
    Bleed,
}

const COLUMNS: [Column; 6] = [
    Column::Number,
    Column::File,
    Column::Page,
    Column::Width,
    Column::Height,
    Column::Bleed,
];

impl Column {
    fn title(self) -> String {
        match self {
            Column::Number => t::column_number(),
            Column::File => t::column_file(),
            Column::Page => t::column_page(),
            Column::Width => t::width(),
            Column::Height => t::column_height(),
            Column::Bleed => t::bleed(),
        }
    }

    fn align(self) -> Align2 {
        match self {
            Column::File => Align2::LEFT_CENTER,
            _ => Align2::RIGHT_CENTER,
        }
    }
}

fn column_rects(left: f32, right: f32, top: f32, height: f32) -> Vec<(Column, Rect)> {
    let [number, page, width, h, bleed] = theme::LINKS_COLUMNS;
    let inner_left = left + f32::from(theme::LINKS_MARGIN.left);
    let inner_right = right - f32::from(theme::LINKS_MARGIN.right);
    let fixed = number + page + width + h + bleed;
    let file = (inner_right - inner_left - fixed).max(theme::FILE_COLUMN_MIN);
    let widths = [number, file, page, width, h, bleed];
    let mut x = inner_left;
    COLUMNS
        .iter()
        .zip(widths)
        .map(|(&column, w)| {
            let mut rect = Rect::from_min_size(pos2(x, top), vec2(w, height));
            if column == Column::Number {
                rect.max.x -= theme::NUMBER_PADDING;
            }
            x += w;
            (column, rect)
        })
        .collect()
}

fn cell_text(ui: &Ui, rect: Rect, text: &str, font: egui::FontId, color: Color32, align: Align2) {
    use egui::text::{LayoutJob, TextFormat, TextWrapping};
    let mut job = LayoutJob::single_section(text.to_string(), TextFormat::simple(font, color));
    job.wrap = TextWrapping::truncate_at_width(rect.width());
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let galley = painter.layout_job(job);
    let pos = align.align_size_within_rect(galley.size(), rect).min;
    painter.galley(pos, galley, color);
}

fn note(ui: &mut Ui, text: &str, color: Color32) {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        text,
        0.0,
        egui::TextFormat {
            font_id: theme::small_font(),
            color,
            line_height: Some(theme::NOTE_LINE_HEIGHT),
            ..Default::default()
        },
    );
    ui.add(egui::Label::new(job).wrap());
}

fn severity_color(severity: Severity, p: &Palette) -> Color32 {
    match severity {
        Severity::Error => p.error,
        Severity::Warning => p.warn,
        _ => p.text_weak,
    }
}

impl LinksWindow {
    pub fn ui(&mut self, ui: &mut Ui, env: Env<'_>) {
        let Env {
            store,
            preview,
            mode,
            bleed_mm,
            commands,
            modal,
            profile_notice,
        } = env;
        let focused = ui.input(|i| i.viewport().focused.unwrap_or(false));
        if focused && !self.focused {
            store.check_links();
        }
        self.focused = focused;
        if !modal {
            self.keys(ui, store);
        }
        let visuals = ui.visuals().clone();

        egui::Panel::top("links-header")
            .resizable(false)
            .exact_size(theme::LINKS_HEADER_HEIGHT)
            .frame(theme::ground_frame(&visuals).inner_margin(theme::LINKS_MARGIN))
            .show(ui, |ui| self.header(ui, store, bleed_mm, commands));
        let notices = notices(store, profile_notice);
        if !notices.is_empty() {
            egui::Panel::top("links-notices")
                .resizable(false)
                .frame(theme::ground_frame(&visuals).inner_margin(egui::Margin {
                    top: 10,
                    bottom: 10,
                    ..theme::LINKS_MARGIN
                }))
                .show(ui, |ui| show_notices(ui, &notices, store));
        }
        egui::Panel::bottom("links-footer")
            .resizable(false)
            .exact_size(theme::LINKS_FOOTER_HEIGHT)
            .frame(theme::ground_frame(&visuals).inner_margin(theme::LINKS_MARGIN))
            .show(ui, |ui| self.footer(ui));
        if self.preview_on {
            egui::Panel::right("links-side")
                .resizable(false)
                .exact_size(theme::SIDE_COLUMN_WIDTH)
                .frame(theme::surface_frame(&visuals).inner_margin(theme::SIDE_MARGIN))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .auto_shrink(false)
                        .show(ui, |ui| self.side(ui, store, preview, mode));
                });
        }
        egui::CentralPanel::no_frame()
            .frame(theme::ground_frame(&visuals))
            .show(ui, |ui| self.table(ui, store, mode, commands));
    }

    fn keys(&mut self, ui: &Ui, store: &mut LinkStore) {
        if ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let mut scroll = None;
        ui.input_mut(|i| {
            if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                || i.consume_key(Modifiers::COMMAND, Key::Y)
            {
                store.redo();
            }
            if i.consume_key(Modifiers::COMMAND, Key::Z) {
                store.undo();
            }
            if i.consume_key(Modifiers::COMMAND, Key::A) {
                store.select_all();
            }
            if i.consume_key(Modifiers::NONE, Key::Delete)
                || i.consume_key(Modifiers::NONE, Key::Backspace)
            {
                store.remove_selection();
            }
            for (key, delta) in [(Key::ArrowUp, -1), (Key::ArrowDown, 1)] {
                for extend in [true, false] {
                    let modifiers = if extend {
                        Modifiers::SHIFT
                    } else {
                        Modifiers::NONE
                    };
                    if i.consume_key(modifiers, key) {
                        store.step_selection(delta, extend);
                        scroll = Some(delta);
                    }
                }
            }
            if i.consume_key(Modifiers::NONE, Key::Escape) {
                store.clear_selection();
            }
            if i.consume_key(Modifiers::NONE, Key::Enter) {
                self.open = false;
            }
        });
        if let Some(delta) = scroll {
            let positions = selected_positions(store);
            self.scroll_to = if delta < 0 {
                positions.first().copied()
            } else {
                positions.last().copied()
            };
        }
    }

    fn scroll_to_selection(&mut self, store: &LinkStore) {
        self.scroll_to = selected_positions(store).first().copied();
    }

    fn header(
        &mut self,
        ui: &mut Ui,
        store: &mut LinkStore,
        bleed_mm: f64,
        commands: &mut Vec<Command>,
    ) {
        let p = theme::palette(ui.visuals());
        let full = ui.max_rect();
        let mut left_end = full.right();
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let height = theme::FIELD_HEIGHT;
            let undo = store.undo_action().map(|a| a.title());
            if widgets::undo_button(
                ui,
                &t::undo_item(undo.as_deref()),
                &t::undo_help(),
                store.can_undo(),
            )
            .clicked()
            {
                store.undo();
            }
            let any = !store.selection().is_empty();
            if widgets::button(ui, &t::remove(), ButtonKind::Outline, any, height, 0.0)
                .on_hover_text(t::remove_help())
                .clicked()
            {
                store.remove_selection();
            }
            let blank = format!("+ {}", t::blank_page_button());
            if widgets::button(ui, &blank, ButtonKind::Outline, true, height, 0.0)
                .on_hover_text(t::blank_page_help())
                .clicked()
            {
                store.insert_blank();
                self.scroll_to_selection(store);
            }
            let pdf = format!("+ {}", t::add_pdf());
            if widgets::button(ui, &pdf, ButtonKind::Outline, true, height, 0.0)
                .on_hover_text(t::add_pdf_help())
                .clicked()
            {
                commands.push(Command::AddPdfs);
            }
            let files = !store.linked_files().is_empty();
            if widgets::button(ui, &t::update(), ButtonKind::Outline, files, height, 0.0)
                .on_hover_text(t::update_help())
                .clicked()
            {
                commands.push(Command::Refresh(None));
            }
            left_end = ui.min_rect().left() - 16.0;
        });
        let summary = if store.is_empty() {
            t::no_pages()
        } else {
            t::links_summary(store.len(), store.linked_files().len())
        };
        let mut job = egui::text::LayoutJob::default();
        job.append(
            &summary,
            0.0,
            egui::TextFormat {
                font_id: theme::font(ui, TextStyle::Heading),
                color: p.text,
                valign: Align::BOTTOM,
                ..Default::default()
            },
        );
        if let Some(reference) = store.reference() {
            let (w, h) = reference.trim_size_mm();
            job.append(
                &t::reference(&mm_text(w), &mm_text(h), &mm_text(bleed_mm)),
                16.0,
                egui::TextFormat {
                    font_id: theme::small_font(),
                    color: p.text_weak,
                    valign: Align::BOTTOM,
                    ..Default::default()
                },
            );
        }
        job.wrap = egui::text::TextWrapping::truncate_at_width((left_end - full.left()).max(0.0));
        let galley = ui.painter().layout_job(job);
        ui.painter().galley(
            pos2(full.left(), full.center().y - galley.size().y / 2.0),
            galley,
            p.text,
        );
    }

    fn footer(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        let check = Rect::from_center_size(
            pos2(full.left() + 80.0, full.center().y),
            vec2(160.0, theme::CHECK_ROW),
        );
        let mut check_ui = ui.new_child(UiBuilder::new().max_rect(check));
        widgets::checkbox(&mut check_ui, &mut self.preview_on, &t::preview(), None);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::button(
                ui,
                &t::ok(),
                ButtonKind::Primary,
                true,
                theme::FIELD_HEIGHT,
                76.0,
            )
            .clicked()
            {
                self.open = false;
            }
        });
    }

    fn table(
        &mut self,
        ui: &mut Ui,
        store: &mut LinkStore,
        mode: BleedMode,
        commands: &mut Vec<Command>,
    ) {
        let p = theme::palette(ui.visuals());
        ui.spacing_mut().item_spacing.y = 0.0;
        let full = ui.available_rect_before_wrap();
        let (header, _) = ui.allocate_exact_size(
            vec2(full.width(), theme::TABLE_HEADER_HEIGHT),
            Sense::hover(),
        );
        for (column, rect) in
            column_rects(header.left(), header.right(), header.top(), header.height())
        {
            cell_text(
                ui,
                rect,
                &column.title(),
                theme::small_font(),
                p.text_weak,
                column.align(),
            );
        }
        ui.painter().rect_filled(
            Rect::from_min_max(pos2(header.left(), header.bottom() - 1.0), header.max),
            0.0,
            p.border,
        );

        let displays: Vec<(RowId, RowDisplay)> = store
            .rows()
            .iter()
            .map(|row| (row.id, store.display(row, mode)))
            .collect();
        let count = displays.len();
        let row_height = theme::LINKS_ROW_HEIGHT;
        let body = ui.available_rect_before_wrap();

        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("links-table")
            .auto_shrink(false)
            .min_scrolled_height(body.height())
            .max_height(body.height());
        if let Some(index) = self.scroll_to.take() {
            let offset = ui
                .ctx()
                .data(|d| d.get_temp::<f32>(egui::Id::unique("links-table-offset")))
                .unwrap_or(0.0);
            let top = index as f32 * row_height;
            let height = body.height();
            if top < offset {
                scroll = scroll.vertical_scroll_offset(top);
            } else if top + row_height > offset + height {
                scroll = scroll.vertical_scroll_offset(top + row_height - height);
            }
        }

        let mut rows_top = body.top();
        let mut clicked: Option<(RowId, ClickModifiers)> = None;
        let output = scroll.show_rows(ui, row_height, count, |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for index in range {
                let (id, display) = &displays[index];
                let (rect, response) = ui.allocate_exact_size(
                    vec2(ui.available_width(), row_height),
                    Sense::click_and_drag(),
                );
                rows_top = rect.top() - index as f32 * row_height;
                let selected = store.selection().contains(id);
                let fill = if selected {
                    p.selection
                } else if response.hovered() && self.drag.is_none() {
                    p.hover
                } else {
                    Color32::TRANSPARENT
                };
                ui.painter().rect_filled(rect, 0.0, fill);
                let line = if selected { p.selection } else { p.line };
                ui.painter().rect_filled(
                    Rect::from_min_max(pos2(rect.left(), rect.bottom() - 1.0), rect.max),
                    0.0,
                    line,
                );
                row(ui, rect, index, display, selected, p);

                if response.clicked() {
                    let modifiers = ui.input(|i| i.modifiers);
                    clicked = Some((
                        *id,
                        ClickModifiers {
                            toggle: modifiers.command,
                            range: modifiers.shift,
                        },
                    ));
                }
                if response.secondary_clicked() && !selected {
                    clicked = Some((*id, ClickModifiers::default()));
                }
                if response.drag_started() {
                    self.drag = Some(store.drag_ids(*id));
                    if !selected {
                        clicked = Some((*id, ClickModifiers::default()));
                    }
                }
                let response = if display.tooltip.is_empty() || self.drag.is_some() {
                    response
                } else {
                    response.on_hover_text(&display.tooltip)
                };
                response.context_menu(|ui| row_menu(ui, store, *id, commands));
            }
        });
        ui.ctx().data_mut(|d| {
            d.insert_temp(
                egui::Id::unique("links-table-offset"),
                output.state.clamped_offset().y,
            )
        });
        if let Some((id, modifiers)) = clicked {
            store.click(id, modifiers);
        }
        let table = output.inner_rect;

        if count == 0 {
            let center = table.center();
            ui.painter().text(
                center - vec2(0.0, 10.0),
                Align2::CENTER_CENTER,
                t::drop_pdfs(),
                theme::body_font(),
                p.text,
            );
            ui.painter().text(
                center + vec2(0.0, 10.0),
                Align2::CENTER_CENTER,
                t::or_add_pdfs(),
                theme::small_font(),
                p.text_weak,
            );
        }

        if let Some(ids) = self.drag.clone() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            let pointer = ui.input(|i| i.pointer.latest_pos());
            if let Some(pointer) = pointer {
                let at = drop_index(pointer.y, rows_top, row_height, count);
                if move_changes_order(store, &ids, at) {
                    insertion_line(ui, table, rows_top + at as f32 * row_height, p);
                }
                let edge = row_height;
                let speed = if pointer.y < table.top() + edge {
                    row_height / 2.0
                } else if pointer.y > table.bottom() - edge {
                    -row_height / 2.0
                } else {
                    0.0
                };
                if speed != 0.0 {
                    ui.scroll_with_delta(vec2(0.0, speed));
                    ui.ctx().request_repaint();
                }
                if ui.input(|i| i.pointer.any_released()) {
                    if move_changes_order(store, &ids, at) {
                        store.move_rows(&ids, at);
                    }
                    self.drag = None;
                }
            }
            if !ui.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
                self.drag = None;
            }
        }

        let (hovering, dropped, pointer) = ui.input(|i| {
            (
                !i.raw.hovered_files.is_empty(),
                i.raw
                    .dropped_files
                    .iter()
                    .map(|f| f.path().to_path_buf())
                    .filter(|p| !p.as_os_str().is_empty())
                    .collect::<Vec<_>>(),
                i.pointer.latest_pos(),
            )
        });
        let at = pointer
            .filter(|pos| full.contains(*pos))
            .map(|pos| drop_index(pos.y, rows_top, row_height, count));
        if hovering {
            ui.painter()
                .rect_stroke(table, 0.0, Stroke::new(2.0, p.border), StrokeKind::Inside);
            if let Some(at) = at {
                insertion_line(ui, table, rows_top + at as f32 * row_height, p);
            }
        }
        let pdfs: Vec<PathBuf> = dropped.into_iter().filter(|path| is_pdf(path)).collect();
        if !pdfs.is_empty() {
            commands.push(Command::Dropped { paths: pdfs, at });
        }
    }

    fn side(&mut self, ui: &mut Ui, store: &mut LinkStore, preview: &mut Preview, mode: BleedMode) {
        let p = theme::palette(ui.visuals());
        ui.spacing_mut().item_spacing.y = 0.0;
        let selection = store.selection().clone();
        let row = (selection.len() == 1)
            .then(|| selection.first().and_then(|id| store.row(*id)).cloned())
            .flatten();
        let Some(row) = row else {
            if selection.len() > 1 {
                ui.label(t::rows_selected(selection.len()));
                ui.add_space(4.0);
                note(ui, &t::select_one_row(), p.text_on_surface);
            } else {
                note(ui, &t::select_a_row(), p.text_on_surface);
            }
            return;
        };
        self.thumbnail(ui, store, preview, &row.link);
        ui.add_space(18.0);
        details(ui, store, &row, mode);
    }

    fn thumbnail(&self, ui: &mut Ui, store: &LinkStore, preview: &mut Preview, link: &PageLink) {
        let width = theme::THUMB_WIDTH;
        let aspect = store
            .reference()
            .map_or(148.0 / 210.0, |r| {
                let (w, h) = r.trim_size_mm();
                (w / h.max(1.0)) as f32
            })
            .clamp(0.2, 5.0);
        let max_height = (width / aspect).min(theme::THUMB_MAX_HEIGHT);
        let height_px = (max_height * ui.ctx().pixels_per_point() * 2.0).round() as u32;
        let job = |link: &PageLink| -> Option<ThumbJob> {
            let PageLink::Page { path, page } = link else {
                return None;
            };
            let info = store.page_info(link)?;
            Some(ThumbJob {
                key: ThumbKey {
                    path: path.clone(),
                    page: *page,
                    stamp: store.source(path).and_then(|s| s.stamp),
                },
                bleed_pt: info.bleed_pt as f32,
                height_px,
            })
        };
        let position = store.rows().iter().position(|r| &r.link == link);
        let mut jobs: Vec<ThumbJob> = job(link).into_iter().collect();
        let wanted = !jobs.is_empty();
        if let Some(position) = position {
            for neighbour in [position + 1, position.wrapping_sub(1)] {
                if let Some(row) = store.rows().get(neighbour)
                    && let Some(job) = job(&row.link)
                    && !jobs.contains(&job)
                {
                    jobs.push(job);
                }
            }
        }
        let states = preview.thumbnails(&jobs);
        let edge = Stroke::new(1.0, sheet::PAGE_EDGE);
        ui.vertical_centered(|ui| match (wanted, states.first()) {
            (true, Some(ThumbState::Ready(thumb))) => {
                let full = thumb.trim_pt + Vec2::splat(2.0 * thumb.bleed_pt);
                let scale =
                    (width / full.x.max(1.0)).min(theme::THUMB_MAX_HEIGHT / full.y.max(1.0));
                let (rect, _) = ui.allocate_exact_size(full * scale, Sense::hover());
                let painter = ui.painter();
                painter.rect_filled(rect, 0.0, sheet::PAPER);
                painter.image(
                    thumb.texture.id(),
                    rect,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
                if thumb.bleed_pt > 0.2 {
                    painter.rect_stroke(
                        rect.shrink(thumb.bleed_pt * scale),
                        0.0,
                        edge,
                        StrokeKind::Middle,
                    );
                }
                painter.rect_stroke(rect, 0.0, edge, StrokeKind::Inside);
            }
            (true, Some(ThumbState::Pending)) => placeholder(ui, aspect, None),
            (true, _) => placeholder(ui, aspect, Some(&t::no_preview())),
            (false, _) if link.is_blank() => placeholder(ui, aspect, Some(&t::blank_page())),
            (false, _) => placeholder(ui, aspect, Some(&t::no_preview())),
        });
    }
}

fn row(ui: &Ui, rect: Rect, index: usize, display: &RowDisplay, selected: bool, p: &Palette) {
    let (text, weak) = if selected {
        (p.on_selection, p.on_selection)
    } else {
        (p.text, p.text_weak)
    };
    let warn = if selected {
        p.warn_on_selection
    } else {
        p.warn
    };
    let error = if selected { p.on_selection } else { p.error };
    let base = if display.blank { weak } else { text };
    let content = Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - 1.0));
    for (column, cell) in column_rects(
        content.left(),
        content.right(),
        content.top(),
        content.height(),
    ) {
        let (value, color) = match column {
            Column::Number => ((index + 1).to_string(), weak),
            Column::File => (
                display.file.clone(),
                if display.broken { error } else { base },
            ),
            Column::Page => (display.page.clone(), base),
            Column::Width | Column::Height => {
                let value = if column == Column::Width {
                    &display.width
                } else {
                    &display.height
                };
                let color = if display.size_differs { warn } else { base };
                (value.clone(), color)
            }
            Column::Bleed => (display.bleed.clone(), base),
        };
        cell_text(ui, cell, &value, theme::body_font(), color, column.align());
    }
}

fn insertion_line(ui: &Ui, table: Rect, y: f32, p: &Palette) {
    let y = y.clamp(table.top() + 1.0, table.bottom() - 1.0);
    let painter = ui.painter().with_clip_rect(table);
    painter.hline(table.x_range(), y, Stroke::new(2.0, p.border));
}

fn placeholder(ui: &mut Ui, aspect: f32, text: Option<&str>) {
    let width = theme::THUMB_WIDTH;
    let height = theme::THUMB_MAX_HEIGHT.min(width / aspect);
    let (rect, _) = ui.allocate_exact_size(vec2(height * aspect, height), Sense::hover());
    let painter = ui.painter();
    painter.rect(
        rect,
        0.0,
        sheet::PAPER,
        Stroke::new(1.0, sheet::PAGE_EDGE),
        StrokeKind::Inside,
    );
    if let Some(text) = text {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            theme::body_font(),
            sheet::PAGE_NUMBER,
        );
    }
}

fn details(ui: &mut Ui, store: &LinkStore, row: &crate::links::Row, mode: BleedMode) {
    let p = theme::palette(ui.visuals());
    let small = |text: String| {
        RichText::new(text)
            .text_style(TextStyle::Small)
            .color(p.text_on_surface)
    };
    match &row.link {
        PageLink::Page { path, page } => {
            let count = store.source(path).map_or(0, |s| s.info.page_count());
            ui.label(t::pdf_page_of(*page, count))
                .on_hover_text(path.display().to_string());
            if let Some(info) = store.page_info(&row.link) {
                ui.label(small(t::size_and_bleed(
                    &mm_text(info.width_mm()),
                    &mm_text(info.height_mm()),
                    &bleed_text(&info),
                )));
            }
        }
        PageLink::Blank => {
            ui.label(t::blank_page());
            ui.label(small(t::stays_unprinted()));
        }
    }
    for (severity, text) in store.status(row, mode).items {
        ui.add_space(14.0);
        let color = match severity {
            Severity::Hint => p.text_on_surface,
            other => severity_color(other, p),
        };
        note(ui, &text, color);
    }
}

fn row_menu(ui: &mut Ui, store: &mut LinkStore, id: RowId, commands: &mut Vec<Command>) {
    if ui.button(t::duplicate()).clicked() {
        store.duplicate_selection();
        ui.close();
    }
    if ui.button(t::remove_from_list()).clicked() {
        store.remove_selection();
        ui.close();
    }
    let Some(path) = store
        .row(id)
        .and_then(|r| r.link.path())
        .map(|p| p.to_path_buf())
    else {
        return;
    };
    ui.separator();
    if ui.button(t::show_in_folder()).clicked() {
        commands.push(Command::Reveal(path.clone()));
        ui.close();
    }
    if ui.button(t::update()).clicked() {
        commands.push(Command::Refresh(Some(path.clone())));
        ui.close();
    }
    if ui.button(t::relink_ellipsis()).clicked() {
        commands.push(Command::Relink(path));
        ui.close();
    }
}

fn selected_positions(store: &LinkStore) -> Vec<usize> {
    store
        .rows()
        .iter()
        .enumerate()
        .filter(|(_, r)| store.selection().contains(&r.id))
        .map(|(i, _)| i)
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
struct NoticeItem {
    text: String,
    severity: Severity,
    new_pages_of: Option<PathBuf>,
}

fn notices(store: &LinkStore, profile_notice: bool) -> Vec<NoticeItem> {
    let mut items = Vec::new();
    if let Some(problem) = store.blocking_summary() {
        items.push(NoticeItem {
            text: t::blocked_with_hint(&problem),
            severity: Severity::Error,
            new_pages_of: None,
        });
    }
    let changed = store.changed_files();
    if !changed.is_empty() {
        let names: Vec<String> = changed.iter().map(|p| file_name(p)).collect();
        items.push(NoticeItem {
            text: t::changed_since_loading(&names),
            severity: Severity::Warning,
            new_pages_of: None,
        });
    }
    if let Some(notice) = store.notice() {
        items.push(NoticeItem {
            text: notice.text.clone(),
            severity: if notice.warning {
                Severity::Warning
            } else {
                Severity::Hint
            },
            new_pages_of: None,
        });
    }
    for offer in store.new_page_offers() {
        items.push(NoticeItem {
            text: t::new_pages(
                &file_name(&offer.path),
                offer.pages.len(),
                &page_list_text(&offer.pages),
            ),
            severity: Severity::Hint,
            new_pages_of: Some(offer.path),
        });
    }
    if profile_notice && let Some(profiles) = store.profile_notice() {
        items.push(NoticeItem {
            text: profiles,
            severity: Severity::Warning,
            new_pages_of: None,
        });
    }
    items
}

fn show_notices(ui: &mut Ui, items: &[NoticeItem], store: &mut LinkStore) {
    let p = theme::palette(ui.visuals());
    ui.spacing_mut().item_spacing.y = 6.0;
    for item in items {
        let color = match item.severity {
            Severity::Hint | Severity::None => p.text,
            other => severity_color(other, p),
        };
        let Some(path) = &item.new_pages_of else {
            note(ui, &item.text, color);
            continue;
        };
        ui.horizontal(|ui| {
            let right = 120.0;
            ui.allocate_ui(vec2((ui.available_width() - right).max(0.0), 0.0), |ui| {
                note(ui, &item.text, color);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if widgets::symbol_button(
                    ui,
                    "×",
                    &t::hide_note(),
                    vec2(20.0, 20.0),
                    egui::FontId::proportional(15.0),
                    p.text_weak,
                    Sense::click(),
                )
                .clicked()
                {
                    store.dismiss_new_pages(path);
                }
                if widgets::button(ui, &t::insert(), ButtonKind::Outline, true, 26.0, 0.0).clicked()
                {
                    store.insert_new_pages(path);
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns() {
        let columns = column_rects(0.0, 640.0, 0.0, 30.0);
        assert_eq!(columns.len(), 6);
        let file = columns[1].1;
        let fixed: f32 = theme::LINKS_COLUMNS.iter().sum();
        let margins = f32::from(theme::LINKS_MARGIN.left + theme::LINKS_MARGIN.right);
        assert!((file.width() - (640.0 - fixed - margins)).abs() < 0.01);
        let right = 640.0 - f32::from(theme::LINKS_MARGIN.right);
        assert!((columns[5].1.right() - right).abs() < 0.01);
        assert!((file.left() - columns[0].1.right() - theme::NUMBER_PADDING).abs() < 0.01);
        assert_eq!(
            column_rects(0.0, 100.0, 0.0, 30.0)[1].1.width(),
            theme::FILE_COLUMN_MIN
        );
    }

    #[test]
    fn print_condition_notice_as_warning() {
        use imposematic_core::sample::{self, SampleSpec};
        let dir = std::env::temp_dir().join(format!(
            "imposematic-links-window-profile-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.pdf");
        let b = dir.join("b.pdf");
        let fogra = SampleSpec {
            pages: 1,
            output_condition: Some("FOGRA39".to_string()),
            ..SampleSpec::default()
        };
        sample::write(&fogra, &a).unwrap();
        let plain = SampleSpec {
            pages: 1,
            ..SampleSpec::default()
        };
        sample::write(&plain, &b).unwrap();
        let mut store = LinkStore::new();
        assert!(store.replace_all(&[a, b]).is_empty());
        let has_notice = |items: &[NoticeItem]| {
            items
                .iter()
                .any(|item| item.text.contains("FOGRA39") && item.severity == Severity::Warning)
        };
        assert!(has_notice(&notices(&store, true)));
        assert!(!has_notice(&notices(&store, false)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
