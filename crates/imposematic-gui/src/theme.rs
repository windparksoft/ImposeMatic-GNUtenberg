// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow,
    Stroke, TextStyle, Theme, ThemePreference, Visuals, style,
};

use crate::preferences::Appearance;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub ground: Color32,
    pub surface: Color32,
    pub field: Color32,
    pub text: Color32,
    pub text_weak: Color32,
    pub text_on_surface: Color32,
    pub disabled: Color32,
    pub line: Color32,
    pub border: Color32,
    pub hover: Color32,
    pub selection: Color32,
    pub on_selection: Color32,
    pub error: Color32,
    pub warn: Color32,
    pub warn_on_selection: Color32,
    pub scrollbar: Color32,
}

pub const LIGHT: Palette = Palette {
    ground: Color32::from_rgb(0xFD, 0xF9, 0xF8),
    surface: Color32::from_rgb(0xE8, 0xEC, 0xED),
    field: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    text: Color32::from_rgb(0x14, 0x14, 0x14),
    text_weak: Color32::from_rgb(0x66, 0x66, 0x66),
    text_on_surface: Color32::from_rgb(0x59, 0x5E, 0x60),
    disabled: Color32::from_rgb(0xA3, 0xA0, 0x9E),
    line: Color32::from_rgb(0xE2, 0xDE, 0xDC),
    border: Color32::from_rgb(0x14, 0x14, 0x14),
    hover: Color32::from_rgb(0xF1, 0xEC, 0xEE),
    selection: Color32::from_rgb(0x14, 0x14, 0x14),
    on_selection: Color32::from_rgb(0xFD, 0xF9, 0xF8),
    error: Color32::from_rgb(0xB3, 0x30, 0x1C),
    warn: Color32::from_rgb(0xA0, 0x50, 0x00),
    warn_on_selection: Color32::from_rgb(0xF4, 0xC5, 0x00),
    scrollbar: Color32::from_rgb(0x8F, 0x8B, 0x88),
};

pub const DARK: Palette = Palette {
    ground: Color32::from_rgb(0x1A, 0x19, 0x18),
    surface: Color32::from_rgb(0x22, 0x26, 0x28),
    field: Color32::from_rgb(0x12, 0x12, 0x11),
    text: Color32::from_rgb(0xF2, 0xEE, 0xEC),
    text_weak: Color32::from_rgb(0xA8, 0xA3, 0x9F),
    text_on_surface: Color32::from_rgb(0xA8, 0xA3, 0x9F),
    disabled: Color32::from_rgb(0x6F, 0x6B, 0x68),
    line: Color32::from_rgb(0x2F, 0x2D, 0x2B),
    border: Color32::from_rgb(0xCF, 0xCA, 0xC6),
    hover: Color32::from_rgb(0x2A, 0x28, 0x26),
    selection: Color32::from_rgb(0xF2, 0xEE, 0xEC),
    on_selection: Color32::from_rgb(0x1A, 0x19, 0x18),
    error: Color32::from_rgb(0xFF, 0x8B, 0x78),
    warn: Color32::from_rgb(0xF4, 0xC5, 0x00),
    warn_on_selection: Color32::from_rgb(0xA0, 0x50, 0x00),
    scrollbar: Color32::from_rgb(0x6F, 0x6B, 0x68),
};

pub fn palette(visuals: &Visuals) -> &'static Palette {
    if visuals.dark_mode { &DARK } else { &LIGHT }
}

pub mod sheet {
    use eframe::egui::Color32;

    pub const PAPER: Color32 = Color32::WHITE;
    pub const PAGE_EDGE: Color32 = Color32::from_rgb(0xD6, 0xD6, 0xD6);
    pub const SPINE: Color32 = Color32::from_rgb(0xBD, 0xBD, 0xBD);
    pub const MARKS: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);
    pub const PAGE_NUMBER: Color32 = Color32::from_rgb(0x6E, 0x6E, 0x6E);
}

pub const TITLE: &str = "Titel";
pub const FILE: &str = "Datei";
pub const SHEET_CAPTION: &str = "Bogenkopf";

pub const CAPTION_LETTER_SPACING: f32 = 0.66;
pub const PAGE_NUMBER_SIZE: f32 = 14.0;
pub const NOTE_LINE_HEIGHT: f32 = 17.0;

pub fn text_style(name: &str) -> TextStyle {
    TextStyle::Name(name.into())
}

pub fn font(ui: &egui::Ui, style: TextStyle) -> FontId {
    style.resolve(ui.style())
}

pub fn body_font() -> FontId {
    FontId::proportional(13.0)
}

pub fn small_font() -> FontId {
    FontId::proportional(12.0)
}

fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    for (name, data) in [
        ("NotoSans", imposematic_fonts::NOTO_SANS),
        ("NotoSansJP", imposematic_fonts::NOTO_SANS_JP),
    ] {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(data)));
    }
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.insert(0, "NotoSans".to_owned());
    proportional.insert(1, "NotoSansJP".to_owned());
    let monospace = fonts.families.entry(FontFamily::Monospace).or_default();
    monospace.push("NotoSans".to_owned());
    monospace.push("NotoSansJP".to_owned());
    fonts
}

pub const GAP: f32 = 10.0;
pub const FIELD_HEIGHT: f32 = 30.0;
pub const FIELD_RADIUS: u8 = 2;
pub const FIELD_PADDING: f32 = 9.0;

pub const SIDEBAR_WIDTH: f32 = 344.0;
pub const SIDEBAR_MARGIN: Margin = Margin {
    left: 22,
    right: 22,
    top: 20,
    bottom: 20,
};
pub const SECTION_GAP: f32 = 24.0;
pub const SECTION_TITLE_GAP: f32 = 8.0;
pub const SECTION_CONTENT_GAP: f32 = 12.0;
pub const TILE_HEIGHT: f32 = 40.0;
pub const TILE_GAP: f32 = 8.0;
pub const SEGMENT_HEIGHT: f32 = 30.0;
pub const LIST_ROW_HEIGHT: f32 = 30.0;
pub const LIST_FIELD: egui::Vec2 = egui::vec2(40.0, 23.0);
pub const LABEL_WIDTH: f32 = 108.0;
pub const THICKNESS_WIDTH: f32 = 68.0;
pub const PAIR_FIELD_WIDTH: f32 = 56.0;
pub const CHECK_SIZE: f32 = 16.0;
pub const CHECK_ROW: f32 = 26.0;
pub const CHECK_ROW_WITH_SUBTITLE: f32 = 36.0;
pub const CHECK_ROW_GAP: f32 = 6.0;
pub const LINKS_BUTTON_HEIGHT: f32 = 44.0;
pub const DROP_AREA_HEIGHT: f32 = 104.0;

pub const HEADER_HEIGHT: f32 = 48.0;
pub const HEADER_MARGIN: Margin = Margin {
    left: 20,
    right: 16,
    top: 0,
    bottom: 0,
};
pub const GROUP_HEIGHT: f32 = 28.0;
pub const GROUP_GAP: f32 = 12.0;
pub const GROUP_SYMBOL_WIDTH: f32 = 28.0;

pub const PREVIEW_TOP: f32 = 24.0;
pub const PREVIEW_SIDE: f32 = 12.0;
pub const FACE_GAP: f32 = 24.0;
pub const SHEET_GAP: f32 = 28.0;
pub const CAPTION_GAP: f32 = 8.0;
pub const PX_PER_MM: f32 = 360.0 / 308.0;

pub const STATUS_HEIGHT: f32 = 40.0;
pub const STATUS_MARGIN: Margin = Margin {
    left: 16,
    right: 8,
    top: 0,
    bottom: 0,
};
pub const STATUS_BUTTON_HEIGHT: f32 = 28.0;
pub const BUTTON_PADDING: f32 = 14.0;

pub const TOOLTIP_MARGIN: Margin = Margin::symmetric(8, 6);
pub const TOOLTIP_WIDTH: f32 = 300.0;

fn widget(
    fill: Color32,
    weak_fill: Color32,
    text: Color32,
    border: Stroke,
) -> style::WidgetVisuals {
    style::WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: weak_fill,
        bg_stroke: border,
        corner_radius: CornerRadius::ZERO,
        fg_stroke: Stroke::new(1.0, text),
        expansion: 0.0,
    }
}

pub fn visuals(p: &Palette, dark: bool) -> Visuals {
    let mut v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let border = Stroke::new(1.0, p.border);
    v.widgets.noninteractive = widget(p.ground, p.ground, p.text, Stroke::new(1.0, p.line));
    v.widgets.inactive = widget(p.scrollbar, Color32::TRANSPARENT, p.text, border);
    v.widgets.hovered = widget(p.scrollbar, p.hover, p.text, border);
    v.widgets.active = widget(p.selection, p.selection, p.on_selection, border);
    v.widgets.open = widget(p.hover, p.hover, p.text, border);
    v.selection = style::Selection {
        bg_fill: p.selection,
        stroke: Stroke::new(1.0, p.on_selection),
    };
    v.override_text_color = None;
    v.weak_text_color = Some(p.text_weak);
    v.hyperlink_color = p.text;
    v.faint_bg_color = p.ground;
    v.extreme_bg_color = p.field;
    v.text_edit_bg_color = Some(p.field);
    v.code_bg_color = p.surface;
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.error;
    v.window_corner_radius = CornerRadius::ZERO;
    v.window_shadow = Shadow::NONE;
    v.window_fill = p.ground;
    v.window_stroke = border;
    v.window_highlight_topmost = false;
    v.menu_corner_radius = CornerRadius::ZERO;
    v.panel_fill = p.ground;
    v.popup_shadow = Shadow::NONE;
    v.text_cursor.stroke = Stroke::new(1.5, p.text);
    v.button_frame = true;
    v.collapsing_header_frame = false;
    v.indent_has_left_vline = false;
    v.striped = false;
    v.slider_trailing_fill = true;
    v.disabled_alpha = 0.39;
    v
}

fn style(s: &mut egui::Style) {
    use FontFamily::Proportional;
    s.text_styles = [
        (TextStyle::Small, FontId::new(12.0, Proportional)),
        (TextStyle::Body, FontId::new(13.0, Proportional)),
        (TextStyle::Button, FontId::new(13.0, Proportional)),
        (TextStyle::Heading, FontId::new(16.0, Proportional)),
        (
            TextStyle::Monospace,
            FontId::new(13.0, FontFamily::Monospace),
        ),
        (text_style(TITLE), FontId::new(16.0, Proportional)),
        (text_style(FILE), FontId::new(14.0, Proportional)),
        (text_style(SHEET_CAPTION), FontId::new(11.0, Proportional)),
    ]
    .into();
    let spacing = &mut s.spacing;
    spacing.item_spacing = egui::vec2(GAP, GAP);
    spacing.button_padding = egui::vec2(12.0, 5.0);
    spacing.interact_size.y = FIELD_HEIGHT;
    spacing.icon_width = CHECK_SIZE;
    spacing.icon_width_inner = 10.0;
    spacing.icon_spacing = GAP;
    spacing.menu_margin = TOOLTIP_MARGIN;
    spacing.window_margin = Margin::same(20);
    spacing.tooltip_width = TOOLTIP_WIDTH - TOOLTIP_MARGIN.sum().x;
    spacing.combo_height = 320.0;
    spacing.scroll = style::ScrollStyle {
        floating: true,
        bar_width: 4.0,
        floating_width: 4.0,
        floating_allocated_width: 0.0,
        handle_min_length: 24.0,
        bar_inner_margin: 0.0,
        bar_outer_margin: 3.0,
        foreground_color: false,
        dormant_background_opacity: 0.0,
        active_background_opacity: 0.0,
        interact_background_opacity: 0.0,
        dormant_handle_opacity: 1.0,
        active_handle_opacity: 1.0,
        interact_handle_opacity: 1.0,
        fade: style::ScrollFadeStyle {
            strength: 0.0,
            size: 0.0,
        },
        ..style::ScrollStyle::solid()
    };
}

pub fn forced_from_env() -> Option<ThemePreference> {
    match std::env::var("IMPOSEMATIC_THEME")
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "light" | "hell" => Some(ThemePreference::Light),
        "dark" | "dunkel" => Some(ThemePreference::Dark),
        _ => None,
    }
}

pub fn preference(appearance: Appearance) -> ThemePreference {
    match appearance {
        Appearance::System => ThemePreference::System,
        Appearance::Light => ThemePreference::Light,
        Appearance::Dark => ThemePreference::Dark,
    }
}

pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.all_styles_mut(style);
    ctx.set_visuals_of(Theme::Light, visuals(&LIGHT, false));
    ctx.set_visuals_of(Theme::Dark, visuals(&DARK, true));
}

pub fn ground_frame(visuals: &Visuals) -> egui::Frame {
    egui::Frame::new().fill(palette(visuals).ground)
}

pub fn surface_frame(visuals: &Visuals) -> egui::Frame {
    egui::Frame::new().fill(palette(visuals).surface)
}

pub const LINKS_HEADER_HEIGHT: f32 = 56.0;
pub const LINKS_FOOTER_HEIGHT: f32 = 48.0;
pub const LINKS_MARGIN: Margin = Margin {
    left: 22,
    right: 16,
    top: 0,
    bottom: 0,
};
pub const TABLE_HEADER_HEIGHT: f32 = 32.0;
pub const LINKS_ROW_HEIGHT: f32 = 30.0;
pub const LINKS_COLUMNS: [f32; 5] = [44.0, 80.0, 64.0, 64.0, 84.0];
pub const FILE_COLUMN_MIN: f32 = 110.0;
pub const NUMBER_PADDING: f32 = 14.0;
pub const SIDE_COLUMN_WIDTH: f32 = 296.0;
pub const SIDE_MARGIN: Margin = Margin {
    left: 22,
    right: 22,
    top: 24,
    bottom: 16,
};
pub const THUMB_WIDTH: f32 = 176.0;
pub const THUMB_MAX_HEIGHT: f32 = 260.0;

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Color32) -> f64 {
        let channel = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn contrasts() {
        for p in [&LIGHT, &DARK] {
            for ground in [p.ground, p.surface, p.field] {
                assert!(contrast(p.text, ground) >= 4.5);
                assert!(contrast(p.text_weak, ground) >= 4.5);
                assert!(contrast(p.error, ground) >= 4.5);
                assert!(contrast(p.warn, ground) >= 4.5);
                assert!(contrast(p.border, ground) >= 3.0);
            }
            assert!(contrast(p.text_on_surface, p.surface) >= 4.5);
            assert!(contrast(p.on_selection, p.selection) >= 4.5);
            assert!(contrast(p.warn_on_selection, p.selection) >= 4.5);
        }
        assert!(contrast(sheet::PAGE_NUMBER, sheet::PAPER) >= 4.5);
    }

    #[test]
    fn visuals_follow_palette() {
        let light = visuals(&LIGHT, false);
        let dark = visuals(&DARK, true);
        assert_eq!(palette(&light), &LIGHT);
        assert_eq!(palette(&dark), &DARK);
        assert_eq!(light.panel_fill, LIGHT.ground);
        assert_eq!(dark.selection.bg_fill, DARK.selection);
        assert_eq!(light.window_shadow, Shadow::NONE);
        assert_eq!(light.weak_text_color(), LIGHT.text_weak);
    }
}
