// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Margin, Rect, Response,
    RichText, Role, Sense, Shape, Stroke, StrokeKind, TextStyle, Ui, Vec2, WidgetInfo, pos2,
    text::{LayoutJob, TextFormat, TextWrapping},
    vec2,
};

use crate::theme::{self, Palette};

fn palette(ui: &Ui) -> &'static Palette {
    theme::palette(ui.visuals())
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    fill: Color32,
    text: Color32,
    border: Color32,
}

fn look(ui: &Ui, response: &Response, enabled: bool, selected: bool) -> Look {
    let p = palette(ui);
    if !enabled {
        Look {
            fill: Color32::TRANSPARENT,
            text: p.disabled,
            border: p.disabled,
        }
    } else if selected || response.is_pointer_button_down_on() {
        Look {
            fill: p.selection,
            text: p.on_selection,
            border: p.selection,
        }
    } else if response.hovered() {
        Look {
            fill: p.hover,
            text: p.text,
            border: p.border,
        }
    } else {
        Look {
            fill: Color32::TRANSPARENT,
            text: p.text,
            border: p.border,
        }
    }
}

fn focus_ring(ui: &Ui, rect: Rect, response: &Response, selected: bool) {
    if response.has_focus() {
        let p = palette(ui);
        let color = if selected { p.on_selection } else { p.border };
        ui.painter()
            .rect_stroke(rect, 0.0, Stroke::new(2.0, color), StrokeKind::Inside);
    }
}

fn sense(enabled: bool) -> Sense {
    if enabled {
        Sense::click()
    } else {
        Sense::hover()
    }
}

fn centered_text(ui: &Ui, rect: Rect, text: &str, font: FontId, color: Color32, wrap: bool) {
    let mut job = LayoutJob::single_section(text.to_owned(), TextFormat::simple(font, color));
    job.halign = Align::Center;
    job.wrap = if wrap {
        TextWrapping {
            max_width: rect.width() - 8.0,
            max_rows: 2,
            break_anywhere: false,
            overflow_character: Some('…'),
        }
    } else {
        TextWrapping::truncate_at_width(rect.width() - 8.0)
    };
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let galley = painter.layout_job(job);
    let pos = pos2(rect.center().x, rect.center().y - galley.size().y / 2.0);
    painter.galley(pos, galley, color);
}

pub fn section_rule(ui: &mut Ui) {
    ui.add_space(theme::SECTION_GAP);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, palette(ui).border);
    ui.add_space(theme::SECTION_TITLE_GAP);
}

pub fn section_title(ui: &mut Ui, title: &str) -> Response {
    ui.add(egui::Label::new(RichText::new(title).text_style(TextStyle::Heading)).selectable(false))
}

pub fn section(ui: &mut Ui, title: &str) {
    section_rule(ui);
    section_title(ui, title);
    ui.add_space(theme::SECTION_CONTENT_GAP);
}

pub fn collapsible_section(ui: &mut Ui, title: &str, id_salt: &str) -> bool {
    ui.add_space(theme::SECTION_GAP);
    let id = ui.make_persistent_id(id_salt);
    let mut open = ui.data_mut(|d| *d.get_persisted_mut_or(id, false));
    let font = theme::font(ui, TextStyle::Heading);
    let height = 1.0 + theme::SECTION_TITLE_GAP + 22.0;
    let (rect, mut response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let p = palette(ui);
    let painter = ui.painter();
    painter.rect_filled(
        Rect::from_min_size(rect.min, vec2(rect.width(), 1.0)),
        0.0,
        p.border,
    );
    let row = Rect::from_min_max(
        pos2(rect.left(), rect.top() + 1.0 + theme::SECTION_TITLE_GAP),
        rect.max,
    );
    let arrow = painter.layout_no_wrap("›".to_owned(), font.clone(), p.text);
    let arrow_center = pos2(row.left() + 5.0, row.center().y);
    let angle = if open {
        std::f32::consts::FRAC_PI_2
    } else {
        0.0
    };
    let arrow_top_left = arrow_center - arrow.size() / 2.0;
    painter.add(
        egui::epaint::TextShape::new(arrow_top_left, arrow, p.text)
            .with_angle_and_anchor(angle, Align2::CENTER_CENTER),
    );
    painter.text(
        pos2(row.left() + 18.0, row.center().y),
        Align2::LEFT_CENTER,
        title,
        font,
        p.text,
    );
    focus_ring(ui, rect, &response, false);
    if response.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_persisted(id, open));
        response.mark_changed();
    }
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::Button, true, title);
        info.selected = Some(open);
        info
    });
    if open {
        ui.add_space(theme::SECTION_CONTENT_GAP);
    }
    open
}

pub fn web_link(ui: &mut Ui, text: impl Into<RichText>, url: &str) -> Response {
    let response = ui
        .link(text.into().underline())
        .on_hover_text(url)
        .on_hover_cursor(CursorIcon::PointingHand);
    if response.clicked() {
        let _ = crate::reveal::open_url(url);
    }
    response
}

pub struct Choice<T> {
    pub value: T,
    pub label: String,
    pub tooltip: Option<String>,
}

impl<T> Choice<T> {
    pub fn new(value: T, label: String) -> Self {
        Choice {
            value,
            label,
            tooltip: None,
        }
    }

    pub fn tooltip(mut self, tooltip: String) -> Self {
        self.tooltip = Some(tooltip);
        self
    }
}

pub fn tiles<T: PartialEq + Copy>(
    ui: &mut Ui,
    id_salt: &str,
    value: &mut T,
    choices: &[Choice<T>],
) -> bool {
    let count = choices.len().max(1) as f32;
    let width = ui.available_width();
    let tile = (width - theme::TILE_GAP * (count - 1.0)) / count;
    let (rect, _) = ui.allocate_exact_size(vec2(width, theme::TILE_HEIGHT), Sense::hover());
    let mut changed = false;
    for (index, choice) in choices.iter().enumerate() {
        let left = rect.left() + index as f32 * (tile + theme::TILE_GAP);
        let cell = Rect::from_min_size(pos2(left, rect.top()), vec2(tile, theme::TILE_HEIGHT));
        let id = ui.make_persistent_id((id_salt, index));
        let mut response = ui.interact(cell, id, Sense::click());
        let selected = *value == choice.value;
        let look = look(ui, &response, true, selected);
        ui.painter().rect(
            cell,
            0.0,
            look.fill,
            Stroke::new(1.0, look.border),
            StrokeKind::Inside,
        );
        centered_text(ui, cell, &choice.label, theme::body_font(), look.text, true);
        focus_ring(ui, cell, &response, selected);
        if response.clicked() && !selected {
            *value = choice.value;
            changed = true;
            response.mark_changed();
        }
        response
            .widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, &choice.label));
        if let Some(tooltip) = &choice.tooltip {
            response.on_hover_text(tooltip);
        }
    }
    changed
}

pub fn segments<T: PartialEq + Copy>(
    ui: &mut Ui,
    id_salt: &str,
    value: &mut T,
    choices: &[Choice<T>],
    width: f32,
) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(width, theme::SEGMENT_HEIGHT), Sense::hover());
    let p = palette(ui);
    let count = choices.len().max(1) as f32;
    let part = (rect.width() - 2.0) / count;
    let mut changed = false;
    for (index, choice) in choices.iter().enumerate() {
        let left = rect.left() + 1.0 + index as f32 * part;
        let cell = Rect::from_min_max(
            pos2(left.round(), rect.top() + 1.0),
            pos2((left + part).round(), rect.bottom() - 1.0),
        );
        let id = ui.make_persistent_id((id_salt, index));
        let mut response = ui.interact(cell, id, Sense::click());
        let selected = *value == choice.value;
        let look = look(ui, &response, true, selected);
        ui.painter().rect_filled(cell, 0.0, look.fill);
        centered_text(
            ui,
            cell,
            &choice.label,
            theme::body_font(),
            look.text,
            false,
        );
        focus_ring(ui, cell, &response, selected);
        if response.clicked() && !selected {
            *value = choice.value;
            changed = true;
            response.mark_changed();
        }
        response
            .widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, &choice.label));
        if let Some(tooltip) = &choice.tooltip {
            response.on_hover_text(tooltip);
        }
    }
    let painter = ui.painter();
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    for index in 1..choices.len() {
        let x = (rect.left() + 1.0 + index as f32 * part).round();
        painter.rect_filled(
            Rect::from_min_max(pos2(x - 1.0, rect.top()), pos2(x, rect.bottom())),
            0.0,
            p.border,
        );
    }
    changed
}

pub fn checkbox(ui: &mut Ui, checked: &mut bool, label: &str, subtitle: Option<&str>) -> Response {
    let mark = if *checked { Mark::On } else { Mark::Off };
    let mut response = check_mark(ui, mark, label, subtitle);
    if response.clicked() {
        *checked = !*checked;
        response.mark_changed();
    }
    response
}

pub fn group_checkbox(ui: &mut Ui, chosen: usize, total: usize, label: &str) -> Response {
    let mark = match chosen {
        0 => Mark::Off,
        n if n >= total => Mark::On,
        _ => Mark::Mixed,
    };
    check_mark(ui, mark, label, None)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    Off,
    On,
    Mixed,
}

fn check_mark(ui: &mut Ui, mark: Mark, label: &str, subtitle: Option<&str>) -> Response {
    let height = if subtitle.is_some() {
        theme::CHECK_ROW_WITH_SUBTITLE
    } else {
        theme::CHECK_ROW
    };
    let enabled = ui.is_enabled();
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), sense(enabled));
    let p = palette(ui);
    let (text, weak, border, selection) = if enabled {
        (p.text, p.text_weak, p.border, p.selection)
    } else {
        (p.disabled, p.disabled, p.disabled, p.disabled)
    };
    let line = 18.0;
    let label_top = if subtitle.is_some() {
        rect.top()
    } else {
        rect.center().y - line / 2.0
    };
    let size = theme::CHECK_SIZE;
    let check = Rect::from_min_size(
        pos2(rect.left(), (label_top + (line - size) / 2.0).round()),
        Vec2::splat(size),
    );
    let painter = ui.painter();
    if mark == Mark::Mixed {
        painter.rect_filled(check, 0.0, selection);
        let y = check.center().y;
        painter.line_segment(
            [pos2(check.left() + 4.0, y), pos2(check.right() - 4.0, y)],
            Stroke::new(1.5, p.on_selection),
        );
    } else if mark == Mark::On {
        painter.rect_filled(check, 0.0, selection);
        let origin = check.min + vec2(3.0, 4.0);
        let points = [
            origin + vec2(1.0, 4.0),
            origin + vec2(3.8, 6.8),
            origin + vec2(9.0, 1.2),
        ];
        painter.add(Shape::line(
            points.to_vec(),
            Stroke::new(1.5, p.on_selection),
        ));
    } else {
        let fill = if enabled && response.hovered() {
            p.hover
        } else {
            p.field
        };
        painter.rect(
            check,
            0.0,
            fill,
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
    }
    let text_left = check.right() + theme::GAP;
    painter.text(
        pos2(text_left, label_top + line / 2.0),
        Align2::LEFT_CENTER,
        label,
        theme::body_font(),
        text,
    );
    if let Some(subtitle) = subtitle {
        painter.text(
            pos2(text_left, label_top + line),
            Align2::LEFT_TOP,
            subtitle,
            theme::small_font(),
            weak,
        );
    }
    if response.has_focus() {
        painter.rect_stroke(
            check.expand(2.0),
            0.0,
            Stroke::new(2.0, p.border),
            StrokeKind::Inside,
        );
    }
    let state = mark == Mark::On;
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, state, label));
    response
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Outline,
    Primary,
}

pub fn button(
    ui: &mut Ui,
    text: &str,
    kind: ButtonKind,
    enabled: bool,
    height: f32,
    min_width: f32,
) -> Response {
    let font = theme::body_font();
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), Color32::PLACEHOLDER);
    let width = (galley.size().x + 2.0 * theme::BUTTON_PADDING)
        .ceil()
        .max(min_width);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense(enabled));
    let p = palette(ui);
    let look = match kind {
        ButtonKind::Outline => look(ui, &response, enabled, false),
        ButtonKind::Primary if !enabled => look(ui, &response, false, false),
        ButtonKind::Primary => Look {
            fill: if response.is_pointer_button_down_on() {
                p.selection.gamma_multiply(0.8)
            } else {
                p.selection
            },
            text: p.on_selection,
            border: p.selection,
        },
    };
    ui.painter().rect(
        rect,
        0.0,
        look.fill,
        Stroke::new(1.0, look.border),
        StrokeKind::Inside,
    );
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, text, font, look.text);
    focus_ring(ui, rect, &response, kind == ButtonKind::Primary && enabled);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, text));
    if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

pub fn text_link(ui: &mut Ui, text: &str, style: TextStyle, enabled: bool) -> Response {
    let font = theme::font(ui, style);
    let p = palette(ui);
    let color = if enabled { p.text } else { p.disabled };
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), color);
    let size = galley.size();
    let (rect, response) = ui.allocate_exact_size(size, sense(enabled));
    let painter = ui.painter();
    painter.galley(rect.min, galley, color);
    let y = painter.round_to_pixel_center(rect.top() + font.size * 1.07 + 3.0);
    painter.hline(rect.x_range(), y, Stroke::new(1.0, color));
    if response.has_focus() {
        painter.rect_stroke(
            rect.expand(2.0),
            0.0,
            Stroke::new(2.0, p.border),
            StrokeKind::Inside,
        );
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, text));
    if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

pub fn symbol_button(
    ui: &mut Ui,
    symbol: &str,
    label: &str,
    size: Vec2,
    font: FontId,
    color: Color32,
    sense: Sense,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let p = palette(ui);
    let color = if response.hovered() { p.text } else { color };
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, symbol, font, color);
    focus_ring(ui, rect, &response, false);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    response.on_hover_text(label)
}

pub fn undo_button(ui: &mut Ui, label: &str, tooltip: &str, enabled: bool) -> Response {
    let size = theme::FIELD_HEIGHT;
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), sense(enabled));
    let look = look(ui, &response, enabled, false);
    let painter = ui.painter();
    painter.rect(
        rect,
        0.0,
        look.fill,
        Stroke::new(1.0, look.border),
        StrokeKind::Inside,
    );
    let origin = rect.center() - vec2(7.0, 6.0);
    let at = |x: f32, y: f32| origin + vec2(x, y);
    let stroke = Stroke::new(1.2, look.text);
    painter.add(Shape::line(
        vec![at(4.5, 1.5), at(1.5, 4.5), at(4.5, 7.5)],
        stroke,
    ));
    let center = (5.854_f32, 7.5_f32);
    let start = (-3.0_f32).atan2(8.5 - center.0);
    let mut path = vec![at(1.8, 4.5)];
    for step in 0..=12 {
        let angle = start + (-2.0 * start) * step as f32 / 12.0;
        path.push(at(
            center.0 + 4.0 * angle.cos(),
            center.1 + 4.0 * angle.sin(),
        ));
    }
    path.push(at(5.0, 10.5));
    painter.add(Shape::line(path, stroke));
    focus_ring(ui, rect, &response, false);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    response.on_hover_text(tooltip)
}

pub enum GroupItem<'a> {
    Symbol {
        symbol: &'a str,
        label: String,
        enabled: bool,
    },
    Text {
        text: String,
        min_width: f32,
        sense: Sense,
    },
}

pub fn button_group(ui: &mut Ui, id_salt: &str, items: &[GroupItem<'_>]) -> Vec<Response> {
    let font = theme::body_font();
    let widths: Vec<f32> = items
        .iter()
        .map(|item| match item {
            GroupItem::Symbol { .. } => theme::GROUP_SYMBOL_WIDTH,
            GroupItem::Text {
                text, min_width, ..
            } => {
                let galley =
                    ui.painter()
                        .layout_no_wrap(text.clone(), font.clone(), Color32::PLACEHOLDER);
                (galley.size().x + 24.0).ceil().max(*min_width)
            }
        })
        .collect();
    let total = widths.iter().sum::<f32>() + (items.len() as f32 - 1.0).max(0.0) + 2.0;
    let (rect, _) = ui.allocate_exact_size(vec2(total, theme::GROUP_HEIGHT), Sense::hover());
    let p = palette(ui);
    let mut x = rect.left() + 1.0;
    let mut responses = Vec::with_capacity(items.len());
    for (index, (item, width)) in items.iter().zip(&widths).enumerate() {
        let cell = Rect::from_min_size(
            pos2(x, rect.top() + 1.0),
            vec2(*width, theme::GROUP_HEIGHT - 2.0),
        );
        let id = ui.make_persistent_id((id_salt, index));
        let response = match item {
            GroupItem::Symbol {
                symbol,
                label,
                enabled,
            } => {
                let response = ui.interact(cell, id, sense(*enabled));
                let look = look(ui, &response, *enabled, false);
                ui.painter().rect_filled(cell, 0.0, look.fill);
                ui.painter().text(
                    cell.center(),
                    Align2::CENTER_CENTER,
                    *symbol,
                    FontId::proportional(15.0),
                    look.text,
                );
                focus_ring(ui, cell, &response, false);
                response.widget_info(|| WidgetInfo::labeled(Role::Button, *enabled, label));
                response
            }
            GroupItem::Text { text, sense, .. } => {
                let response = ui.interact(cell, id, *sense);
                ui.painter().text(
                    cell.center(),
                    Align2::CENTER_CENTER,
                    text,
                    font.clone(),
                    p.text,
                );
                response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
                response
            }
        };
        responses.push(response);
        x += width;
        if index + 1 < items.len() {
            ui.painter().rect_filled(
                Rect::from_min_size(pos2(x, rect.top()), vec2(1.0, rect.height())),
                0.0,
                p.border,
            );
            x += 1.0;
        }
    }
    ui.painter()
        .rect_stroke(rect, 0.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    responses
}

pub fn text_field(
    ui: &mut Ui,
    id_salt: impl egui::AsIdSalt,
    text: &mut String,
    size: Vec2,
    align_right: bool,
) -> Response {
    let id = ui.make_persistent_id(id_salt);
    let p = palette(ui);
    let padding = if size.x < 50.0 { 7 } else { 9 };
    let align = if align_right {
        Align2::RIGHT_CENTER
    } else {
        Align2::LEFT_CENTER
    };
    let output = ui
        .scope(|ui| {
            ui.spacing_mut().interact_size.y = size.y;
            egui::TextEdit::singleline(text)
                .id(id)
                .frame(
                    egui::Frame::new()
                        .fill(p.field)
                        .corner_radius(CornerRadius::same(theme::FIELD_RADIUS))
                        .inner_margin(Margin::symmetric(padding, 1)),
                )
                .font(TextStyle::Body)
                .text_color(p.text)
                .desired_width(size.x)
                .min_size(size)
                .align(align)
                .show(ui)
        })
        .inner;
    let response = output.response.response;
    let stroke = if response.has_focus() {
        Stroke::new(2.0, p.border)
    } else {
        Stroke::new(1.0, p.border)
    };
    ui.painter().rect_stroke(
        response.rect,
        CornerRadius::same(theme::FIELD_RADIUS),
        stroke,
        StrokeKind::Inside,
    );
    response
}

pub fn count_field(
    ui: &mut Ui,
    id_salt: impl egui::AsIdSalt + Copy,
    value: &mut usize,
    max: usize,
    size: Vec2,
) -> (Response, bool) {
    let buffer_id = ui.make_persistent_id((id_salt, "puffer"));
    let mut text = ui
        .data(|d| d.get_temp::<String>(buffer_id))
        .unwrap_or_else(|| value.to_string());
    let response = text_field(ui, id_salt, &mut text, size, true);
    let mut changed = false;
    if response.has_focus() {
        if let Ok(parsed) = text.trim().parse::<usize>()
            && (1..=max).contains(&parsed)
            && parsed != *value
        {
            *value = parsed;
            changed = true;
        }
        ui.data_mut(|d| d.insert_temp(buffer_id, text));
    } else {
        ui.data_mut(|d| d.remove::<String>(buffer_id));
    }
    (response, changed)
}

pub fn dropdown<R>(
    ui: &mut Ui,
    id_salt: &str,
    selected_text: String,
    width: f32,
    contents: impl FnOnce(&mut Ui) -> R,
) -> Response {
    ui.scope(|ui| {
        let p = palette(ui);
        let visuals = ui.visuals_mut();
        for state in [
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
            &mut visuals.widgets.open,
        ] {
            state.corner_radius = CornerRadius::same(theme::FIELD_RADIUS);
            state.bg_stroke = Stroke::new(1.0, p.border);
            state.fg_stroke = Stroke::new(1.0, p.text);
            state.weak_bg_fill = p.field;
        }
        visuals.widgets.hovered.weak_bg_fill = p.hover;
        visuals.widgets.open.bg_stroke = Stroke::new(2.0, p.border);
        ui.spacing_mut().button_padding = vec2(theme::FIELD_PADDING, 5.0);
        ui.spacing_mut().interact_size.y = theme::FIELD_HEIGHT;
        egui::ComboBox::from_id_salt(id_salt)
            .width(width)
            .selected_text(selected_text)
            .icon(|ui, rect, visuals, _open| {
                ui.painter().text(
                    rect.right_center(),
                    Align2::RIGHT_CENTER,
                    "↓",
                    theme::body_font(),
                    visuals.fg_stroke.color,
                );
            })
            .show_ui(ui, contents)
            .response
    })
    .inner
}

pub fn dashed_rect(painter: &egui::Painter, rect: Rect, stroke: Stroke, dash: f32, gap: f32) {
    let r = rect.shrink(stroke.width / 2.0);
    let path = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    painter.extend(Shape::dashed_line(&path, stroke, dash, gap));
}
