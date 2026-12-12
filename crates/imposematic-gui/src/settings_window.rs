// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::path::{Path, PathBuf};

use eframe::egui::{
    self, Align, Align2, Layout, Margin, Role, Sense, Stroke, TextStyle, Ui, UiBuilder, WidgetInfo,
    pos2, vec2,
};
use imposematic_core::i18n;
use imposematic_core::paper::{self, OTHER_GROUP_ID, PaperFormat};
use imposematic_core::project::ProjectSettings;

use crate::output_profile::{self, Entry, ProfileMenu};
use crate::preferences::{
    AfterExport, Appearance, LanguageChoice, OutputNaming, OutputPlace, Pane, Preferences,
    ProjectPlace, Values, existing,
};
use crate::state::parse_decimal;
use crate::texts as t;
use crate::theme;
use crate::widgets::{self, ButtonKind, Choice as Pick};

pub fn viewport_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("einstellungen")
}

pub const SIZE: [f32; 2] = [900.0, 620.0];
pub const MIN_SIZE: [f32; 2] = [640.0, 420.0];
const PICKER_WIDTH: f32 = 260.0;
const TABS_HEIGHT: f32 = 56.0;
const TABS_WIDTH: f32 = 550.0;
const SIZE_FIELD: egui::Vec2 = egui::vec2(40.0, 24.0);

#[derive(Default)]
pub struct SettingsWindow {
    pub open: bool,
    new_width: String,
    new_height: String,
    rejected: bool,
    profile_menu: Option<ProfileMenu>,
}

pub struct Env<'a> {
    pub preferences: &'a mut Preferences,
    pub current: ProjectSettings,
}

impl SettingsWindow {
    pub fn show(&mut self) {
        self.open = true;
        self.profile_menu = None;
    }

    pub fn ui(&mut self, ui: &mut Ui, env: Env<'_>) -> bool {
        let Env {
            preferences,
            current,
        } = env;
        let visuals = ui.visuals().clone();
        egui::Panel::top("einstellungen-reiter")
            .resizable(false)
            .exact_size(TABS_HEIGHT)
            .frame(theme::ground_frame(&visuals).inner_margin(Margin::symmetric(24, 13)))
            .show(ui, |ui| tabs(ui, preferences));
        let mut profile_applied = false;
        egui::CentralPanel::no_frame()
            .frame(theme::ground_frame(&visuals))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        egui::Frame::new()
                            .inner_margin(Margin {
                                left: 24,
                                right: 24,
                                top: 0,
                                bottom: 24,
                            })
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing = vec2(theme::GAP, 0.0);
                                let pane = preferences.values().settings_pane;
                                ui.set_max_width(ui.available_width());
                                match pane {
                                    Pane::General => general(ui, preferences, &current),
                                    Pane::Formats => self.formats(ui, preferences),
                                    Pane::Export => profile_applied = self.export(ui, preferences),
                                    Pane::Advanced => advanced(ui, preferences),
                                    Pane::About => about(ui),
                                }
                            });
                    });
            });
        profile_applied
    }

    fn formats(&mut self, ui: &mut Ui, preferences: &mut Preferences) {
        ui.add_space(theme::SECTION_GAP);
        let mut check = preferences.values().format_check;
        if widgets::checkbox(ui, &mut check, &t::format_check(), None).changed() {
            preferences.update(|v| v.format_check = check);
        }
        ui.add_space(8.0);
        paragraph(ui, &t::formats_intro(), TextStyle::Body, false);
        ui.add_space(16.0);
        let groups = paper::groups();
        ui.columns(groups.len(), |columns| {
            for (column, group) in columns.iter_mut().zip(groups) {
                column.spacing_mut().item_spacing = vec2(theme::GAP, 0.0);
                let custom = if group.id == OTHER_GROUP_ID {
                    preferences.values().custom_formats()
                } else {
                    Vec::new()
                };
                let formats: Vec<PaperFormat> = group
                    .formats
                    .iter()
                    .cloned()
                    .chain(custom.clone())
                    .collect();
                card(column, |ui| {
                    self.group_card(ui, preferences, &group.title(), &formats, &custom, group.id)
                });
            }
        });
        ui.add_space(8.0);
        paragraph(ui, &t::dimensions_in_mm(), TextStyle::Small, true);
    }

    fn group_card(
        &mut self,
        ui: &mut Ui,
        preferences: &mut Preferences,
        title: &str,
        formats: &[PaperFormat],
        custom: &[PaperFormat],
        group_id: &str,
    ) {
        let p = theme::palette(ui.visuals());
        let selection = &preferences.values().paper_formats;
        let chosen = formats.iter().filter(|f| selection.contains(&f.id)).count();
        if widgets::group_checkbox(ui, chosen, formats.len(), title).clicked() {
            let all = chosen == formats.len();
            preferences.update(|v| {
                for format in formats {
                    if all {
                        v.paper_formats.remove(&format.id);
                    } else {
                        v.paper_formats.insert(format.id.clone());
                    }
                }
            });
        }
        ui.add_space(4.0);
        let (rule, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter().rect_filled(rule, 0.0, p.line);
        ui.add_space(4.0);
        let shows_size = group_id != OTHER_GROUP_ID;
        let mut remove = None;
        for format in formats {
            let mut on = preferences.values().paper_formats.contains(&format.id);
            let removable = custom.contains(format);
            let width = ui.available_width() - if removable { 18.0 } else { 0.0 };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let response = ui
                    .allocate_ui(vec2(width, theme::CHECK_ROW), |ui| {
                        widgets::checkbox(ui, &mut on, &format.name, None)
                    })
                    .inner;
                if shows_size {
                    let size = format!(
                        "{} × {}",
                        i18n::decimal(format.short_mm, 0),
                        i18n::decimal(format.long_mm, 0)
                    );
                    ui.painter().text(
                        response.rect.right_center(),
                        Align2::RIGHT_CENTER,
                        size,
                        theme::small_font(),
                        p.text_weak,
                    );
                }
                if response.changed() {
                    preferences.update(|v| {
                        if on {
                            v.paper_formats.insert(format.id.clone());
                        } else {
                            v.paper_formats.remove(&format.id);
                        }
                    });
                }
                if removable
                    && widgets::symbol_button(
                        ui,
                        "×",
                        &t::remove_format(),
                        vec2(16.0, theme::CHECK_ROW),
                        egui::FontId::proportional(14.0),
                        p.text_weak,
                        Sense::click(),
                    )
                    .clicked()
                {
                    remove = Some(format.id.clone());
                }
            });
        }
        if let Some(id) = remove {
            preferences.update(|v| v.remove_custom_format(&id));
        }
        if group_id == OTHER_GROUP_ID {
            ui.add_space(6.0);
            self.add_format_row(ui, preferences);
        }
    }

    fn add_format_row(&mut self, ui: &mut Ui, preferences: &mut Preferences) {
        let p = theme::palette(ui.visuals());
        let before = (self.new_width.clone(), self.new_height.clone());
        let row = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let width =
                widgets::text_field(ui, "eigen-breite", &mut self.new_width, SIZE_FIELD, true);
            width.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, t::width()));
            ui.label("×");
            let height =
                widgets::text_field(ui, "eigen-hoehe", &mut self.new_height, SIZE_FIELD, true);
            height.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, t::height()));
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter))
                && (width.lost_focus() || height.lost_focus());
            let plus = widgets::button(ui, "+", ButtonKind::Outline, true, SIZE_FIELD.y, 24.0)
                .on_hover_text(t::add_format());
            plus.clicked() || enter
        });
        if before != (self.new_width.clone(), self.new_height.clone()) {
            self.rejected = false;
        }
        if row.inner {
            let mut added = false;
            if let (Some(width), Some(height)) = (
                parse_decimal(&self.new_width),
                parse_decimal(&self.new_height),
            ) {
                preferences.update(|v| added = v.add_custom_format(width, height));
            }
            if added {
                self.new_width.clear();
                self.new_height.clear();
            }
            self.rejected = !added;
        }
        if self.rejected {
            ui.painter().rect_stroke(
                row.response.rect.expand(2.0),
                0.0,
                Stroke::new(1.0, p.error),
                egui::StrokeKind::Inside,
            );
        }
    }

    fn export(&mut self, ui: &mut Ui, preferences: &mut Preferences) -> bool {
        widgets::section(ui, &t::colors());
        let menu = self
            .profile_menu
            .get_or_insert_with(ProfileMenu::load)
            .clone();
        let values = preferences.values().clone();
        let selected = Entry::of(&values);
        let mut clicked = None;
        option_row(ui, &t::output_profile(), None, |ui| {
            widgets::dropdown(
                ui,
                "einstellungen-profil",
                selected.title(),
                PICKER_WIDTH,
                |ui| {
                    ui.set_min_width(PICKER_WIDTH);
                    clicked = output_profile::items(ui, &menu, &values, &selected);
                },
            );
        });
        let mut applied = false;
        if let Some(entry) = clicked {
            let mut menu = menu;
            let entry = match entry {
                Entry::Choose => {
                    output_profile::choose_profile_file().and_then(|path| menu.choose_file(&path))
                }
                entry => Some(entry),
            };
            if let Some(entry) = entry {
                if !menu.apply(&entry, preferences) {
                    eprintln!("{}: {}", t::output_profile(), entry.title());
                }
                applied = true;
            }
            self.profile_menu = Some(menu);
        }
        ui.add_space(theme::CHECK_ROW_GAP);
        let mut ask = values.ask_before_export;
        if widgets::checkbox(ui, &mut ask, &t::ask_before_export(), None).changed() {
            preferences.update(|v| v.ask_before_export = ask);
        }
        ui.add_space(8.0);
        paragraph(ui, &t::colors_footnote(), TextStyle::Small, true);

        widgets::section(ui, &t::print_pdf());
        let values = preferences.values().clone();
        option_row(ui, &t::location(), None, |ui| {
            let mut place = values.output_place;
            let options = [
                (OutputPlace::Beside, t::beside_project()),
                (OutputPlace::Subfolder, t::subfolder_beside_project()),
                (OutputPlace::Fixed, t::fixed_folder()),
            ];
            if picker(ui, "druck-ort", &mut place, &options) {
                if place == OutputPlace::Fixed && values.output_folder.is_none() {
                    if let Some(folder) = choose_folder(None) {
                        preferences.update(|v| {
                            v.output_folder = Some(folder);
                            v.output_place = OutputPlace::Fixed;
                        });
                    }
                } else {
                    preferences.update(|v| v.output_place = place);
                }
            }
        });
        match values.output_place {
            OutputPlace::Beside => {}
            OutputPlace::Subfolder => {
                ui.add_space(theme::GAP);
                option_row(ui, &t::subfolder_name(), None, |ui| {
                    let mut name = values.subfolder_text();
                    let size = vec2(PICKER_WIDTH, theme::FIELD_HEIGHT);
                    let field = widgets::text_field(ui, "unterordner", &mut name, size, false);
                    field.widget_info(|| {
                        WidgetInfo::labeled(Role::TextInput, true, t::subfolder_name())
                    });
                    if field.changed() {
                        preferences.update(|v| v.output_subfolder = Some(name));
                    }
                });
            }
            OutputPlace::Fixed => {
                ui.add_space(theme::GAP);
                if let Some(folder) =
                    folder_row(ui, values.output_folder.as_deref(), &t::beside_project())
                {
                    preferences.update(|v| v.output_folder = Some(folder));
                }
            }
        }
        ui.add_space(theme::GAP);
        let now = jiff::ZonedDateTime::now().datetime();
        let example = values.output_naming.file_name(&t::sample_name(), &now);
        option_row(ui, &t::file_name_label(), Some(&example), |ui| {
            let mut naming = values.output_naming;
            let options = OutputNaming::ALL.map(|n| (n, naming_title(n)));
            if picker(ui, "dateiname", &mut naming, &options) {
                preferences.update(|v| v.output_naming = naming);
            }
        });
        ui.add_space(theme::GAP);
        option_row(ui, &t::after_export(), None, |ui| {
            let mut after = values.after_export;
            let options = [
                (AfterExport::Nothing, t::do_nothing()),
                (AfterExport::Reveal, t::show_in_folder()),
                (AfterExport::Open, t::open_pdf()),
            ];
            if picker(ui, "nach-export", &mut after, &options) {
                preferences.update(|v| v.after_export = after);
            }
        });
        applied
    }
}

fn tabs(ui: &mut Ui, preferences: &mut Preferences) {
    let mut pane = preferences.values().settings_pane;
    let choices: Vec<Pick<Pane>> = Pane::ALL
        .iter()
        .map(|&pane| Pick::new(pane, pane_title(pane)))
        .collect();
    let width = TABS_WIDTH.min(ui.available_width());
    ui.horizontal(|ui| {
        ui.add_space(((ui.available_width() - width) / 2.0).max(0.0));
        if widgets::segments(ui, "einstellungen-reiter", &mut pane, &choices, width) {
            preferences.update(|v| v.settings_pane = pane);
        }
    });
}

pub fn pane_title(pane: Pane) -> String {
    match pane {
        Pane::General => t::general(),
        Pane::Formats => t::formats(),
        Pane::Export => t::export_pane(),
        Pane::Advanced => t::advanced(),
        Pane::About => t::about_pane(),
    }
}

fn naming_title(naming: OutputNaming) -> String {
    match naming {
        OutputNaming::DateTimeFirst => t::date_time_first(),
        OutputNaming::DateFirst => t::date_first(),
        OutputNaming::DateTimeLast => t::date_time_last(),
        OutputNaming::Plain => t::no_date(),
    }
}

pub fn language_title(choice: LanguageChoice) -> String {
    match choice.language() {
        Some(language) => language.native_name().to_string(),
        None => t::system(),
    }
}

fn general(ui: &mut Ui, preferences: &mut Preferences, current: &ProjectSettings) {
    widgets::section(ui, &t::display());
    let values = preferences.values().clone();
    option_row(ui, &t::appearance(), None, |ui| {
        let mut appearance = values.appearance;
        let choices = [
            Pick::new(Appearance::System, t::system()),
            Pick::new(Appearance::Light, t::light()),
            Pick::new(Appearance::Dark, t::dark()),
        ];
        if widgets::segments(
            ui,
            "erscheinungsbild",
            &mut appearance,
            &choices,
            PICKER_WIDTH,
        ) {
            preferences.update(|v| v.appearance = appearance);
        }
    });
    ui.add_space(theme::GAP);
    option_row(ui, &t::language(), None, |ui| {
        let mut language = values.language;
        let options = LanguageChoice::ALL.map(|c| (c, language_title(c)));
        if picker(ui, "sprache", &mut language, &options) {
            preferences.update(|v| v.language = language);
        }
    });

    widgets::section(ui, &t::new_projects());
    let custom = values.new_project_settings.is_some();
    let subtitle = if custom {
        t::custom_default()
    } else {
        t::factory_defaults()
    };
    let current = Values::defaults_from(current);
    let can_use = current != values.new_project_defaults();
    option_row(ui, &t::sidebar_settings(), Some(&subtitle), |ui| {
        let height = theme::FIELD_HEIGHT;
        if widgets::button(ui, &t::reset(), ButtonKind::Outline, custom, height, 0.0).clicked() {
            preferences.update(|v| v.set_new_project_defaults(None));
        }
        if widgets::button(
            ui,
            &t::use_current(),
            ButtonKind::Outline,
            can_use,
            height,
            0.0,
        )
        .clicked()
        {
            preferences.update(|v| v.set_new_project_defaults(Some(&current)));
        }
    });
    ui.add_space(8.0);
    paragraph(ui, &t::new_projects_footnote(), TextStyle::Small, true);
    ui.add_space(theme::SECTION_GAP);
    support_note(ui);
}

fn support_note(ui: &mut Ui) {
    let p = theme::palette(ui.visuals());
    let note = t::support_note();
    let (before, after) = note.split_once(t::WEBSITE).unwrap_or((&note, ""));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let text = |s: &str| {
            egui::RichText::new(s)
                .text_style(TextStyle::Body)
                .color(p.text_weak)
        };
        ui.label(text(before));
        widgets::web_link(
            ui,
            egui::RichText::new(t::WEBSITE)
                .text_style(TextStyle::Body)
                .color(p.text),
            t::WEBSITE_URL,
        );
        if !after.is_empty() {
            ui.label(text(after));
        }
    });
}

fn advanced(ui: &mut Ui, preferences: &mut Preferences) {
    widgets::section(ui, &t::projects());
    let values = preferences.values().clone();
    option_row(ui, &t::location(), None, |ui| {
        let mut place = values.project_place;
        let options = [
            (ProjectPlace::Beside, t::beside_first_pdf()),
            (ProjectPlace::Fixed, t::fixed_folder()),
        ];
        if picker(ui, "projekt-ort", &mut place, &options) {
            if place == ProjectPlace::Fixed && values.project_folder.is_none() {
                if let Some(folder) = choose_folder(None) {
                    preferences.update(|v| {
                        v.project_folder = Some(folder);
                        v.project_place = ProjectPlace::Fixed;
                    });
                }
            } else {
                preferences.update(|v| v.project_place = place);
            }
        }
    });
    if values.project_place == ProjectPlace::Fixed {
        ui.add_space(theme::GAP);
        if let Some(folder) =
            folder_row(ui, values.project_folder.as_deref(), &t::beside_first_pdf())
        {
            preferences.update(|v| v.project_folder = Some(folder));
        }
    }
}

fn option_row(ui: &mut Ui, title: &str, subtitle: Option<&str>, control: impl FnOnce(&mut Ui)) {
    let height = if subtitle.is_some() {
        36.0
    } else {
        theme::FIELD_HEIGHT
    };
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::right_to_left(Align::Center)),
    );
    child.spacing_mut().item_spacing.x = 8.0;
    control(&mut child);
    let label_width = (child.min_rect().left() - rect.left() - theme::GAP).max(40.0);
    let p = theme::palette(ui.visuals());
    let line = |text: &str, font: egui::FontId, color| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(label_width);
        ui.painter().layout_job(job)
    };
    let title_galley = line(title, theme::body_font(), p.text);
    match subtitle {
        Some(subtitle) => {
            let top = rect.center().y - 17.0;
            ui.painter()
                .galley(pos2(rect.left(), top), title_galley, p.text);
            let galley = line(subtitle, theme::small_font(), p.text_weak);
            ui.painter()
                .galley(pos2(rect.left(), top + 19.0), galley, p.text_weak);
        }
        None => {
            let top = rect.center().y - title_galley.size().y / 2.0;
            ui.painter()
                .galley(pos2(rect.left(), top), title_galley, p.text);
        }
    }
}

fn picker<T: PartialEq + Copy>(
    ui: &mut Ui,
    id_salt: &str,
    value: &mut T,
    options: &[(T, String)],
) -> bool {
    let selected = options
        .iter()
        .find(|(v, _)| v == value)
        .map(|(_, title)| title.clone())
        .unwrap_or_default();
    let before = *value;
    widgets::dropdown(ui, id_salt, selected, PICKER_WIDTH, |ui| {
        ui.set_min_width(PICKER_WIDTH);
        for (option, title) in options {
            ui.selectable_value(value, *option, title.clone());
        }
    });
    *value != before
}

fn folder_row(ui: &mut Ui, folder: Option<&Path>, fallback: &str) -> Option<PathBuf> {
    let title = match folder {
        Some(folder) => folder
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| folder.display().to_string()),
        None => t::no_folder_chosen(),
    };
    let subtitle = folder.map(|folder| match existing(Some(folder)) {
        Some(_) => display_path(folder),
        None => t::folder_not_found(fallback),
    });
    let mut chosen = None;
    option_row(ui, &title, subtitle.as_deref(), |ui| {
        let button = widgets::button(
            ui,
            &t::choose_ellipsis(),
            ButtonKind::Outline,
            true,
            theme::FIELD_HEIGHT,
            0.0,
        );
        if button.clicked() {
            chosen = choose_folder(folder);
        }
    });
    chosen
}

fn choose_folder(current: Option<&Path>) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new();
    if let Some(dir) = current.filter(|d| d.is_dir()) {
        dialog = dialog.set_directory(dir);
    }
    dialog.pick_folder()
}

fn display_path(path: &Path) -> String {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .filter(|h| !h.as_os_str().is_empty());
    match home.and_then(|home| path.strip_prefix(&home).ok().map(Path::to_path_buf)) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display()),
        None => path.display().to_string(),
    }
}

fn paragraph(ui: &mut Ui, text: &str, style: TextStyle, weak: bool) {
    let p = theme::palette(ui.visuals());
    let color = if weak { p.text_weak } else { p.text };
    ui.add(
        egui::Label::new(egui::RichText::new(text).text_style(style).color(color))
            .wrap()
            .selectable(false),
    );
}

fn about(ui: &mut Ui) {
    widgets::section(ui, &format!("{} {}", crate::APP_NAME, crate::VERSION));
    ui.horizontal_top(|ui| {
        if let Some(texture) = about_icon(ui.ctx()) {
            ui.add(egui::Image::new(&texture).fit_to_exact_size(vec2(64.0, 64.0)));
            ui.add_space(theme::GAP);
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            paragraph(ui, &t::about_text(), TextStyle::Body, false);
            paragraph(ui, &t::about_license(), TextStyle::Body, true);
        });
    });
    ui.add_space(theme::GAP * 2.0);
    option_row(ui, &t::about_developer(), None, |ui| {
        widgets::web_link(ui, t::DEVELOPER, t::DEVELOPER_URL);
    });
    option_row(ui, &t::about_website(), None, |ui| {
        widgets::web_link(ui, t::WEBSITE, t::WEBSITE_URL);
    });
    option_row(ui, &t::update_label(), None, update_control);

    widgets::section(ui, &t::about_licenses());
    let lines = [
        (crate::APP_NAME.to_string(), "GPL-3.0-or-later"),
        ("Noto Sans, Noto Sans JP".to_string(), "SIL OFL 1.1"),
        ("PDFium".to_string(), "BSD-3-Clause, Apache-2.0"),
        (t::about_egui_fonts(), "Ubuntu Font Licence, OFL"),
        (t::about_rust_libraries(), "MIT, Apache-2.0, BSD, ISC, Zlib"),
    ];
    let p = theme::palette(ui.visuals());
    for (name, license) in lines {
        option_row(ui, &name, None, |ui| {
            ui.label(egui::RichText::new(license).color(p.text_weak));
        });
    }
}

fn update_control(ui: &mut Ui) {
    use crate::update::{self, Answer, State};
    let link = |ui: &mut Ui, text: String| ui.link(egui::RichText::new(text).underline());
    match update::state() {
        None => {
            if link(ui, t::update_check()).clicked() {
                update::start(ui.ctx());
            }
        }
        Some(State::Asking) => {
            ui.label(t::update_asking());
        }
        Some(State::Answered(Answer::Newer { version, page })) => {
            widgets::web_link(ui, t::update_newer(&version), &page);
        }
        Some(State::Answered(Answer::Current)) => {
            ui.label(t::update_current());
        }
        Some(State::Answered(Answer::Unseen)) => {
            if link(ui, t::update_unseen()).clicked() {
                update::start(ui.ctx());
            }
        }
    }
}

fn about_icon(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique("about-icon");
    if let Some(texture) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(texture);
    }
    let icon = crate::icon::window_icon()?;
    let image = egui::ColorImage::from_rgba_unmultiplied(
        [icon.width as usize, icon.height as usize],
        &icon.rgba,
    );
    let texture = ctx.load_texture("about-icon", image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
    Some(texture)
}

fn card(ui: &mut Ui, contents: impl FnOnce(&mut Ui)) {
    let p = theme::palette(ui.visuals());
    egui::Frame::new()
        .stroke(Stroke::new(1.0, p.line))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            contents(ui);
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use imposematic_core::i18n::{Language, with_language_override};

    #[test]
    fn titles() {
        with_language_override(Language::En, || {
            let titles: Vec<String> = Pane::ALL.iter().map(|&p| pane_title(p)).collect();
            assert_eq!(
                titles,
                ["General", "Paper Sizes", "Export", "Advanced", "About"]
            );
            assert_eq!(language_title(LanguageChoice::System), "System");
            assert_eq!(language_title(LanguageChoice::Ja), "日本語");
        });
        with_language_override(Language::Ja, || {
            assert_eq!(language_title(LanguageChoice::De), "Deutsch");
            assert_eq!(language_title(LanguageChoice::System), "システム");
            assert_eq!(naming_title(OutputNaming::Plain), "日付と時刻なし");
        });
    }

    #[test]
    fn paths_for_display() {
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
        if let Some(home) = home.filter(|h| !h.is_empty()) {
            let home = PathBuf::from(home);
            assert_eq!(display_path(&home), "~");
            let sep = std::path::MAIN_SEPARATOR;
            assert_eq!(display_path(&home.join("Druck")), format!("~{sep}Druck"));
        }
        let elsewhere = Path::new("/srv/druck");
        if !elsewhere.starts_with(std::env::var("HOME").unwrap_or_default()) {
            assert_eq!(display_path(elsewhere), elsewhere.display().to_string());
        }
    }
}
