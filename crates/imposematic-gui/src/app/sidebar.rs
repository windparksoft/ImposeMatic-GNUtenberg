// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use eframe::egui::{
    self, Align, Align2, CursorIcon, Layout, Rect, Role, Sense, Stroke, TextStyle, Ui, UiBuilder,
    WidgetInfo, pos2, vec2,
};
use imposematic_core::i18n::texts;
use imposematic_core::layout::{ALLOWED_SIGNATURE_SIZES, FoldScheme, MAX_SIGNATURE_SIZE};
use imposematic_core::{Duplex, GridMode};

use super::ImposeApp;
use crate::state::{self, BleedChoice, Mode, PaperChoice};
use crate::texts as t;
use crate::theme;
use crate::widgets::{self, ButtonKind, Choice as Pick};

impl ImposeApp {
    pub(super) fn sidebar(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(theme::GAP, 0.0);
        self.file_section(ui);
        self.binding_section(ui);
        if self.settings.mode() == Mode::Sewn {
            self.signatures_section(ui);
        }
        self.dimensions_section(ui);
        self.marks_section(ui);
        self.page_info_section(ui);
        self.grid_section(ui);
        self.experimental_section(ui);
    }

    fn file_section(&mut self, ui: &mut Ui) {
        let Some(title) = self.store.title() else {
            self.drop_area(ui);
            return;
        };
        let p = theme::palette(ui.visuals());
        let several = self.store.linked_files().len() > 1;
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        let remove = if several {
            t::remove_all_pdfs()
        } else {
            t::remove_pdf()
        };
        let close = Rect::from_min_size(pos2(row.right() - 20.0, row.top()), vec2(20.0, 20.0));
        let menu = close.translate(vec2(-24.0, 0.0));
        let name_rect = Rect::from_min_max(row.min, pos2(menu.left() - 8.0, row.bottom()));
        let font = theme::font(ui, theme::text_style(theme::FILE));
        let mut job = egui::text::LayoutJob::simple_singleline(title.clone(), font, p.text);
        job.wrap = egui::text::TextWrapping::truncate_at_width(name_rect.width());
        let galley = ui.painter().layout_job(job);
        ui.painter().galley(
            pos2(name_rect.left(), row.center().y - galley.size().y / 2.0),
            galley,
            p.text,
        );
        let mut close_ui = ui.new_child(UiBuilder::new().max_rect(close));
        let response = widgets::symbol_button(
            &mut close_ui,
            "×",
            &remove,
            vec2(20.0, 20.0),
            egui::FontId::proportional(16.0),
            p.text_weak,
            Sense::click(),
        );
        if response.clicked() {
            self.store.clear();
            self.follow_list();
        }
        self.menu_button(ui, menu);
        if let Some(info) = self.store.document_info() {
            ui.add_space(4.0);
            let (first, second) = state::document_summary(&info);
            for line in [first, second] {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(line)
                            .text_style(TextStyle::Small)
                            .color(p.text_weak),
                    )
                    .truncate(),
                );
            }
        }
        ui.add_space(14.0);
        self.links_row(ui);
    }

    fn drop_area(&mut self, ui: &mut Ui) {
        let p = theme::palette(ui.visuals());
        let (rect, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), theme::DROP_AREA_HEIGHT),
            Sense::hover(),
        );
        let hovering = ui.input(|i| !i.raw.hovered_files.is_empty());
        let width = if hovering { 2.0 } else { 1.0 };
        widgets::dashed_rect(ui.painter(), rect, Stroke::new(width, p.border), 3.0, 3.0);
        let center = rect.center();
        ui.painter().text(
            pos2(center.x, center.y - 12.0),
            Align2::CENTER_CENTER,
            t::drop_here(),
            egui::FontId::proportional(14.0),
            p.text,
        );
        let link =
            Rect::from_center_size(pos2(center.x, center.y + 12.0), vec2(rect.width(), 20.0));
        let mut link_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(link)
                .layout(Layout::top_down(Align::Center)),
        );
        if widgets::text_link(&mut link_ui, &t::or_choose(), TextStyle::Body, true).clicked() {
            self.choose_pdfs();
        }
        let menu = Rect::from_min_size(
            pos2(rect.right() - 24.0, rect.top() + 4.0),
            vec2(20.0, 20.0),
        );
        self.menu_button(ui, menu);
    }

    fn links_row(&mut self, ui: &mut Ui) {
        let problem = self
            .store
            .blocking_summary()
            .or_else(|| (!self.store.changed_files().is_empty()).then(t::links_changed_short));
        let p = theme::palette(ui.visuals());
        let (rect, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), theme::LINKS_BUTTON_HEIGHT),
            Sense::click(),
        );
        let fill = if response.is_pointer_button_down_on() || response.hovered() {
            p.hover
        } else {
            egui::Color32::TRANSPARENT
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            0.0,
            fill,
            Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        );
        let inner = rect.shrink2(vec2(12.0, 0.0));
        let top = rect.center().y - 17.0;
        painter.text(
            pos2(inner.left(), top),
            Align2::LEFT_TOP,
            t::pdf_links(),
            theme::body_font(),
            p.text,
        );
        let (subtitle, color) = match &problem {
            Some(problem) => (problem.clone(), p.warn),
            None => (t::links_subtitle(), p.text_weak),
        };
        let mut job =
            egui::text::LayoutJob::simple_singleline(subtitle, theme::small_font(), color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(inner.width() - 24.0);
        let galley = painter.layout_job(job);
        painter.galley(pos2(inner.left(), top + 18.0), galley, color);
        painter.text(
            inner.right_center(),
            Align2::RIGHT_CENTER,
            "→",
            egui::FontId::proportional(14.0),
            p.text,
        );
        if response.has_focus() {
            painter.rect_stroke(
                rect,
                0.0,
                Stroke::new(2.0, p.border),
                egui::StrokeKind::Inside,
            );
        }
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, t::pdf_links()));
        let response = response
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(t::links_help());
        if response.clicked() {
            self.open_links(ui.ctx());
        }
    }

    fn binding_section(&mut self, ui: &mut Ui) {
        widgets::section(ui, &t::binding_and_fold());
        let pages = self.store.document_info().map(|i| i.page_count);
        let s = &mut self.settings;
        let mut mode = s.mode();
        widgets::tiles(
            ui,
            "bindung",
            &mut mode,
            &[
                Pick::new(Mode::Zine, t::zine()).tooltip(t::zine_hint()),
                Pick::new(Mode::Sewn, t::sewn()).tooltip(t::sewn_hint()),
                Pick::new(Mode::Perfect, t::perfect()).tooltip(t::perfect_hint()),
            ],
        );
        s.set_mode(mode, pages.unwrap_or(0));
        ui.add_space(theme::GAP);
        let p = theme::palette(ui.visuals());
        if mode == Mode::Perfect {
            let subtitle = t::fronts_only_subtitle();
            widgets::checkbox(
                ui,
                &mut s.perfect_front_only,
                &t::fronts_only(),
                Some(&subtitle),
            );
        } else {
            let width = ui.available_width();
            let mut scheme = s.fold_scheme;
            widgets::segments(
                ui,
                "falz",
                &mut scheme,
                &[
                    Pick::new(FoldScheme::Simple, t::single_fold()),
                    Pick::new(FoldScheme::Cross, t::cross_fold()),
                ],
                width,
            );
            s.set_fold_scheme(scheme, pages);
            ui.add_space(12.0);
            let (count, sentence) = match s.fold_scheme {
                FoldScheme::Simple => (4, t::fold_once()),
                FoldScheme::Cross => (8, t::fold_twice()),
            };
            ui.label(t::pages_per_sheet(count));
            ui.add(egui::Label::new(
                egui::RichText::new(sentence)
                    .text_style(TextStyle::Small)
                    .color(p.text_weak),
            ));
        }
        if let Some(note) = state::binding_note(pages.unwrap_or(0), &self.settings) {
            ui.add_space(theme::GAP);
            note_label(ui, &note, p.text_weak);
        }
    }

    fn signatures_section(&mut self, ui: &mut Ui) {
        widgets::section_rule(ui);
        let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        let mut title_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(head)
                .layout(Layout::left_to_right(Align::Center)),
        );
        widgets::section_title(&mut title_ui, &t::signatures());
        let mut link_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(head)
                .layout(Layout::right_to_left(Align::Center)),
        );
        let add = widgets::text_link(
            &mut link_ui,
            &format!("+ {}", t::add_signature()),
            TextStyle::Small,
            true,
        )
        .clicked();
        if add {
            self.settings.add_signature();
        }
        ui.add_space(theme::SECTION_CONTENT_GAP);

        let page_count = self.store.document_info().map(|i| i.page_count);
        let s = &mut self.settings;
        let multiple = s.page_multiple();
        let mut size = s.signature_size();
        let mut split = false;
        ui.horizontal(|ui| {
            ui.set_height(theme::FIELD_HEIGHT);
            let prefix = t::per_signature_prefix();
            if !prefix.is_empty() {
                ui.label(prefix);
            }
            widgets::dropdown(ui, "signature-size", size.to_string(), 56.0, |ui| {
                for choice in ALLOWED_SIGNATURE_SIZES
                    .iter()
                    .filter(|v| v.is_multiple_of(multiple))
                {
                    ui.selectable_value(&mut size, *choice, choice.to_string());
                }
            })
            .on_hover_text(t::auto_split_hint(s.fold_scheme == FoldScheme::Cross));
            ui.label(t::per_signature_suffix());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                split = widgets::button(
                    ui,
                    &t::auto_split(),
                    ButtonKind::Outline,
                    page_count.is_some(),
                    theme::FIELD_HEIGHT,
                    0.0,
                )
                .clicked();
            });
        });
        if size != s.signature_size() {
            s.set_signature_size(size);
        }
        if split && let Some(count) = page_count {
            s.auto_split_button(count);
            self.split_pages = count;
        }
        if page_count.is_some() && !self.settings.signatures.is_empty() {
            ui.add_space(theme::GAP);
            self.signature_list(ui);
        }
        let notes = state::signature_notes(page_count, &self.settings);
        let p = theme::palette(ui.visuals());
        for note in notes {
            ui.add_space(theme::GAP);
            note_label(ui, &note, p.warn);
        }
    }

    fn signature_list(&mut self, ui: &mut Ui) {
        let p = theme::palette(ui.visuals());
        let line = Stroke::new(1.0, p.line);
        let width = ui.available_width();
        let (top_line, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
        ui.painter().rect_filled(top_line, 0.0, p.line);
        let list_top = top_line.bottom();
        let row_height = theme::LIST_ROW_HEIGHT;
        let drag_id = ui.make_persistent_id("signatur-ziehen");
        let mut dragging: Option<usize> = ui.data(|d| d.get_temp(drag_id));
        let mut remove = None;
        let count = self.settings.signatures.len();
        let unit = t::signature_pages_unit();
        let unit_width = ui
            .painter()
            .layout_no_wrap(unit.clone(), theme::body_font(), p.text)
            .size()
            .x
            .ceil();
        for index in 0..count {
            let (row, _) = ui.allocate_exact_size(vec2(width, row_height), Sense::hover());
            let content = Rect::from_min_max(row.min, pos2(row.right(), row.bottom() - 1.0));
            ui.painter().hline(
                row.x_range(),
                ui.painter().round_to_pixel_center(row.bottom() - 0.5),
                line,
            );
            let mut row_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(content)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            row_ui.spacing_mut().item_spacing.x = theme::GAP;
            let handle = widgets::symbol_button(
                &mut row_ui,
                "≡",
                &t::drag_to_reorder(),
                vec2(12.0, 20.0),
                theme::body_font(),
                p.text_weak,
                Sense::drag(),
            )
            .on_hover_cursor(CursorIcon::Grab);
            if handle.drag_started() {
                dragging = Some(index);
            }
            let name_color = if self.settings.signature_deviates(index) {
                p.warn
            } else {
                p.text
            };
            let right = theme::LIST_FIELD.x + unit_width + 20.0 + 3.0 * theme::GAP;
            let name_width = (row_ui.available_width() - right).max(0.0);
            let name = left_label(
                &mut row_ui,
                &texts::signature(index + 1),
                name_width,
                name_color,
            );
            let mut value = self.settings.signatures[index];
            let (field, changed) = widgets::count_field(
                &mut row_ui,
                ("signatur", index),
                &mut value,
                MAX_SIGNATURE_SIZE,
                theme::LIST_FIELD,
            );
            field.labelled_by(name.id);
            if changed {
                self.settings.set_signature(index, value);
            }
            left_label(&mut row_ui, &unit, unit_width, p.text);
            let close = widgets::symbol_button(
                &mut row_ui,
                "×",
                &t::remove_signature(),
                vec2(20.0, 20.0),
                egui::FontId::proportional(15.0),
                p.text_weak,
                Sense::click(),
            );
            if close.clicked() {
                remove = Some(index);
            }
        }
        if let Some(from) = dragging {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            let pointer = ui.input(|i| i.pointer.latest_pos());
            let to = pointer.map_or(from, |pos| {
                (((pos.y - list_top) / row_height).round().max(0.0) as usize).min(count)
            });
            if to != from && to != from + 1 {
                let y = ui
                    .painter()
                    .round_to_pixel_center(list_top + to as f32 * row_height - 0.5);
                ui.painter()
                    .hline(top_line.x_range(), y, Stroke::new(2.0, p.border));
            }
            if ui.input(|i| i.pointer.any_released()) {
                self.settings.move_signature(from, to);
                dragging = None;
            } else if !ui.input(|i| i.pointer.any_down()) {
                dragging = None;
            }
        }
        ui.data_mut(|d| {
            if let Some(index) = dragging {
                d.insert_temp(drag_id, index);
            } else {
                d.remove::<usize>(drag_id);
            }
        });
        if let Some(index) = remove {
            self.settings.remove_signature(index);
        }
    }

    fn dimensions_section(&mut self, ui: &mut Ui) {
        widgets::section(ui, &t::dimensions());
        let value_width = ui.available_width() - theme::LABEL_WIDTH - theme::GAP;
        let choices = state::paper_choices(
            &self.settings,
            &self.preferences.values().selected_formats(),
        );
        let s = &mut self.settings;
        form_row(ui, &t::paper_size(), None, |ui| {
            let mut picked = s.paper_choice();
            let chosen = match picked {
                PaperChoice::Custom => t::custom_paper(),
                _ => s.paper_format().map(|f| f.name).unwrap_or_else(t::auto),
            };
            widgets::dropdown(ui, "paper", chosen, value_width, |ui| {
                ui.selectable_value(&mut picked, PaperChoice::Auto, t::auto());
                ui.selectable_value(&mut picked, PaperChoice::Custom, t::custom_paper());
                if !choices.is_empty() {
                    ui.separator();
                }
                for format in &choices {
                    ui.selectable_value(
                        &mut picked,
                        PaperChoice::Format(format.id.clone()),
                        format.name.clone(),
                    );
                }
            });
            if picked != s.paper_choice() {
                s.set_paper_choice(&picked);
            }
        });
        if s.paper_choice() == PaperChoice::Custom {
            ui.add_space(theme::GAP);
            form_row(ui, &t::width_by_height(), None, |ui| {
                let size = vec2(theme::PAIR_FIELD_WIDTH, theme::FIELD_HEIGHT);
                widgets::text_field(ui, "papier-breite", &mut s.paper_width_text, size, true)
                    .widget_info(|| WidgetInfo::labeled(Role::TextInput, true, t::width()));
                ui.label("×");
                widgets::text_field(ui, "papier-hoehe", &mut s.paper_height_text, size, true)
                    .widget_info(|| WidgetInfo::labeled(Role::TextInput, true, t::height()));
                ui.label("mm");
            });
        }
        ui.add_space(theme::GAP);
        form_row(ui, &t::bleed(), None, |ui| {
            widgets::segments(
                ui,
                "anschnitt",
                &mut s.bleed_choice,
                &[
                    Pick::new(BleedChoice::Auto, t::auto()),
                    Pick::new(BleedChoice::Off, t::off()),
                    Pick::new(BleedChoice::Manual, t::manual()),
                ],
                value_width,
            );
        });
        if s.bleed_choice == BleedChoice::Manual {
            ui.add_space(theme::GAP);
            mm_row(
                ui,
                "",
                "anschnitt-mm",
                &mut s.manual_bleed_text,
                &t::bleed(),
            );
        }
        if s.mode() != Mode::Perfect {
            ui.add_space(theme::GAP);
            let subtitle = t::for_creep();
            form_row(ui, &t::paper_thickness(), Some(&subtitle), |ui| {
                widgets::text_field(
                    ui,
                    "papierdicke",
                    &mut s.thickness_text,
                    vec2(theme::THICKNESS_WIDTH, theme::FIELD_HEIGHT),
                    true,
                );
                ui.label("mm");
            });
        }
        if s.has_head_gap() {
            ui.add_space(theme::GAP);
            let subtitle = s.head_gap_auto.then(t::head_gap_auto_subtitle);
            form_row(ui, &t::head_gap(), subtitle.as_deref(), |ui| {
                widgets::segments(
                    ui,
                    "kopfsteg",
                    &mut s.head_gap_auto,
                    &[Pick::new(true, t::auto()), Pick::new(false, t::manual())],
                    value_width,
                );
            });
            if !s.head_gap_auto {
                ui.add_space(theme::GAP);
                mm_row(ui, "", "kopfsteg-mm", &mut s.head_gap_text, &t::head_gap());
            }
        }
        let info = self.store.document_info();
        if state::no_head_gap(info.as_ref(), &self.settings) {
            ui.add_space(theme::GAP);
            let p = theme::palette(ui.visuals());
            note_label(ui, &t::no_head_gap(), p.warn);
        }
        if let Some(info) = info
            && state::content_too_large(&info, &self.settings)
        {
            ui.add_space(theme::GAP);
            let p = theme::palette(ui.visuals());
            note_label(ui, &t::content_larger_than_sheet(), p.warn);
        }
    }

    fn marks_section(&mut self, ui: &mut Ui) {
        widgets::section(ui, &t::marks());
        let value_width = ui.available_width() - theme::LABEL_WIDTH - theme::GAP;
        let s = &mut self.settings;
        widgets::checkbox(ui, &mut s.crop_marks, &t::crop_marks(), None);
        if s.mode() != Mode::Perfect {
            ui.add_space(theme::CHECK_ROW_GAP);
            let subtitle = t::fold_marks_subtitle(s.fold_scheme == FoldScheme::Cross);
            widgets::checkbox(ui, &mut s.fold_marks, &t::fold_marks(), Some(&subtitle));
        }
        if s.has_head_gap() {
            ui.add_space(theme::CHECK_ROW_GAP);
            let subtitle = t::fold_cross_subtitle();
            widgets::checkbox(ui, &mut s.fold_cross, &t::fold_cross(), Some(&subtitle));
            ui.add_space(theme::CHECK_ROW_GAP);
            let subtitle = t::signature_mark_subtitle();
            widgets::checkbox(
                ui,
                &mut s.signature_marks_on,
                &t::signature_mark(),
                Some(&subtitle),
            );
            if s.signature_marks_on {
                ui.add_space(theme::GAP);
                form_row(ui, &t::width(), None, |ui| {
                    widgets::segments(
                        ui,
                        "signaturmarke-breite",
                        &mut s.signature_width_auto,
                        &[Pick::new(true, t::auto()), Pick::new(false, t::manual())],
                        value_width,
                    );
                });
                if !s.signature_width_auto {
                    ui.add_space(theme::GAP);
                    mm_row(
                        ui,
                        "",
                        "signaturmarke-mm",
                        &mut s.signature_width_text,
                        &t::width(),
                    );
                }
                ui.add_space(theme::GAP);
                unit_row(
                    ui,
                    &t::opacity(),
                    None,
                    "signaturmarke-deckkraft",
                    &mut s.signature_mark_opacity_text,
                    "%",
                    &t::opacity(),
                );
            }
        }
        if s.prints_marks() {
            ui.add_space(theme::GAP);
            let subtitle = t::to_page_edge();
            unit_row(
                ui,
                &t::distance(),
                Some(&subtitle),
                "marken-abstand",
                &mut s.mark_offset_text,
                "mm",
                &t::distance(),
            );
            ui.add_space(theme::GAP);
            mm_row(
                ui,
                &t::length(),
                "marken-laenge",
                &mut s.mark_length_text,
                &t::length(),
            );
        }
    }

    fn page_info_section(&mut self, ui: &mut Ui) {
        widgets::section(ui, &t::page_info());
        let s = &mut self.settings;
        let subtitle = t::print_page_info_subtitle();
        widgets::checkbox(
            ui,
            &mut s.page_info_on,
            &t::print_page_info(),
            Some(&subtitle),
        );
        if !s.page_info_on {
            return;
        }
        ui.add_space(theme::CHECK_ROW_GAP);
        widgets::checkbox(ui, &mut s.info_line_on, &t::info_line(), None);
        ui.add_space(theme::CHECK_ROW_GAP);
        widgets::checkbox(ui, &mut s.page_numbers_on, &t::page_numbers(), None);
        ui.add_space(theme::GAP);
        let subtitle = t::to_page_edge();
        unit_row(
            ui,
            &t::distance(),
            Some(&subtitle),
            "seiteninfos-abstand",
            &mut s.info_offset_text,
            "mm",
            &t::distance(),
        );
        ui.add_space(theme::GAP);
        unit_row(
            ui,
            &t::font_size(),
            None,
            "seiteninfos-groesse",
            &mut s.info_size_text,
            "pt",
            &t::font_size(),
        );
    }

    fn grid_section(&mut self, ui: &mut Ui) {
        widgets::section(ui, &t::multiple_up());
        let info = self.store.document_info();
        let s = &mut self.settings;
        let width = ui.available_width();
        widgets::segments(
            ui,
            "nutzen",
            &mut s.grid_mode,
            &[
                Pick::new(GridMode::Off, t::off()),
                Pick::new(GridMode::NUp, t::n_up()).tooltip(t::n_up_hint()),
                Pick::new(GridMode::CutStack, t::cut_and_stack()).tooltip(t::cut_and_stack_hint()),
            ],
            width,
        );
        if s.grid_mode == GridMode::Off {
            return;
        }
        ui.add_space(theme::GAP);
        let available = s.grid_auto_available();
        let subtitle = if available {
            t::count_automatically_subtitle()
        } else {
            t::only_with_fixed_paper()
        };
        ui.add_enabled_ui(available, |ui| {
            let mut auto = s.grid_auto && available;
            widgets::checkbox(ui, &mut auto, &t::count_automatically(), Some(&subtitle));
            if available {
                s.grid_auto = auto;
            }
        });
        ui.add_space(theme::GAP);
        let subtitle = t::columns_by_rows();
        if s.grid_counts_itself() {
            let size = info.as_ref().and_then(|info| state::grid_size(info, s));
            let text = size.map_or_else(|| "–".to_string(), |(c, r)| format!("{c} × {r}"));
            form_row(ui, &t::units(), Some(&subtitle), |ui| {
                ui.label(text);
            });
        } else {
            form_row(ui, &t::units(), Some(&subtitle), |ui| {
                let size = vec2(theme::PAIR_FIELD_WIDTH, theme::FIELD_HEIGHT);
                let mut columns = s.grid_columns;
                let mut rows = s.grid_rows;
                let (field, _) =
                    widgets::count_field(ui, "nutzen-spalten", &mut columns, state::MAX_GRID, size);
                field.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, t::columns()));
                ui.label("×");
                let (field, _) =
                    widgets::count_field(ui, "nutzen-zeilen", &mut rows, state::MAX_GRID, size);
                field.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, t::rows()));
                if (columns, rows) != (s.grid_columns, s.grid_rows) {
                    s.set_grid(columns, rows);
                }
            });
        }
        ui.add_space(theme::GAP);
        mm_row(
            ui,
            &t::column_gap(),
            "nutzen-spaltenabstand",
            &mut s.gutter_x_text,
            &t::column_gap(),
        );
        ui.add_space(theme::GAP);
        mm_row(
            ui,
            &t::row_gap(),
            "nutzen-zeilenabstand",
            &mut s.gutter_y_text,
            &t::row_gap(),
        );
        ui.add_space(theme::GAP);
        let subtitle = t::unit_marks_subtitle();
        widgets::checkbox(ui, &mut s.unit_marks_on, &t::unit_marks(), Some(&subtitle));
    }

    fn experimental_section(&mut self, ui: &mut Ui) {
        if !widgets::collapsible_section(ui, &t::experimental(), "experimentell") {
            return;
        }
        let p = theme::palette(ui.visuals());
        let s = &mut self.settings;
        ui.label(t::duplex_flip());
        ui.add(egui::Label::new(
            egui::RichText::new(t::duplex_flip_subtitle())
                .text_style(TextStyle::Small)
                .color(p.text_weak),
        ));
        ui.add_space(8.0);
        let width = ui.available_width();
        widgets::segments(
            ui,
            "duplex",
            &mut s.duplex,
            &[
                Pick::new(Duplex::LongEdge, t::long_edge()),
                Pick::new(Duplex::ShortEdge, t::short_edge()),
            ],
            width,
        );
        if s.mode() != Mode::Perfect {
            ui.add_space(theme::GAP + 2.0);
            let subtitle = t::right_binding_subtitle();
            widgets::checkbox(ui, &mut s.rtl_binding, &t::right_binding(), Some(&subtitle));
        }
        ui.add_space(theme::GAP + 2.0);
        ui.label(t::offset());
        ui.add(egui::Label::new(
            egui::RichText::new(t::offset_subtitle())
                .text_style(TextStyle::Small)
                .color(p.text_weak),
        ));
        ui.add_space(8.0);
        let rows = [
            (texts::front(), "versatz-vorne", 0),
            (texts::back(), "versatz-hinten", 1),
        ];
        for (index, (label, id, face)) in rows.into_iter().enumerate() {
            if index > 0 {
                ui.add_space(theme::GAP);
            }
            let (x, y) = if face == 0 {
                (&mut s.0.front_offset_x_text, &mut s.0.front_offset_y_text)
            } else {
                (&mut s.0.back_offset_x_text, &mut s.0.back_offset_y_text)
            };
            form_row(ui, &label, None, |ui| {
                let size = vec2(theme::PAIR_FIELD_WIDTH, theme::FIELD_HEIGHT);
                for (axis, text) in [("X", x), ("Y", y)] {
                    ui.label(axis);
                    let name = format!("{} {label} {axis}", t::offset());
                    widgets::text_field(ui, (id, axis), text, size, true)
                        .widget_info(|| WidgetInfo::labeled(Role::TextInput, true, &name));
                }
            });
        }
    }
}

fn form_row(ui: &mut Ui, label: &str, subtitle: Option<&str>, value: impl FnOnce(&mut Ui)) {
    let height = if subtitle.is_some() {
        36.0_f32.max(theme::FIELD_HEIGHT)
    } else {
        theme::FIELD_HEIGHT
    };
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let p = theme::palette(ui.visuals());
    let painter = ui.painter();
    if let Some(subtitle) = subtitle {
        let top = rect.center().y - 16.0;
        painter.text(
            pos2(rect.left(), top),
            Align2::LEFT_TOP,
            label,
            theme::body_font(),
            p.text,
        );
        painter.text(
            pos2(rect.left(), top + 18.0),
            Align2::LEFT_TOP,
            subtitle,
            theme::small_font(),
            p.text_weak,
        );
    } else if !label.is_empty() {
        painter.text(
            rect.left_center(),
            Align2::LEFT_CENTER,
            label,
            theme::body_font(),
            p.text,
        );
    }
    let value_rect = Rect::from_min_max(
        pos2(rect.left() + theme::LABEL_WIDTH + theme::GAP, rect.top()),
        rect.max,
    );
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(value_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.spacing_mut().item_spacing.x = 8.0;
    value(&mut child);
}

fn mm_row(ui: &mut Ui, label: &str, id_salt: &str, text: &mut String, name: &str) {
    unit_row(ui, label, None, id_salt, text, "mm", name);
}

fn unit_row(
    ui: &mut Ui,
    label: &str,
    subtitle: Option<&str>,
    id_salt: &str,
    text: &mut String,
    unit: &str,
    name: &str,
) {
    form_row(ui, label, subtitle, |ui| {
        let field = widgets::text_field(
            ui,
            id_salt,
            text,
            vec2(theme::THICKNESS_WIDTH, theme::FIELD_HEIGHT),
            true,
        );
        field.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, name));
        ui.label(unit);
    });
}

fn left_label(ui: &mut Ui, text: &str, width: f32, color: egui::Color32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 20.0), Sense::hover());
    let mut job =
        egui::text::LayoutJob::simple_singleline(text.to_owned(), theme::body_font(), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(
        pos2(rect.left(), rect.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    response
}

fn note_label(ui: &mut Ui, text: &str, color: egui::Color32) {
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
