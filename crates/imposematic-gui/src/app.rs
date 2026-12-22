// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::Instant;

use eframe::egui::{self, Align, CursorIcon, Key, Layout, Modifiers, Sense, Ui};
use imposematic_core::i18n::{self, Language, texts};
use imposematic_core::{ExportOptions, ImpositionConfig, ImpositionOutcome, impose};

mod project;
mod sidebar;
#[cfg(test)]
mod tests;

use crate::dialogs::{self, AfterRefresh, AfterSave, Choice, Dialog, Place};
use crate::drawing::Drawing;
use crate::links::{LinkStore, RelinkError, Relinked, file_name, sorted_by_name};
use crate::links_window::{self, Command, LinksWindow};
use crate::output_profile::{Entry, ProfileMenu};
use crate::preferences::{AfterExport, Pane, Preferences, Values};
use crate::preview::{self, Preview};
use crate::recent::RecentProjects;
use crate::settings_window::{self, SettingsWindow};
use crate::state::{self, Settings};
use crate::texts as t;
use crate::theme;
use crate::widgets::{self, ButtonKind};

enum Message {
    None,
    Info(String),
    Error(String),
}

fn links_viewport_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("pdf-links")
}

type ExportResult = Result<ImpositionOutcome, String>;

pub struct ImposeApp {
    language: Language,
    settings: Settings,
    store: LinkStore,
    message: Message,
    message_revision: u64,
    split_pages: usize,
    preview: Preview,
    links_window: LinksWindow,
    dialog: Option<(Place, Dialog)>,
    exporting: Option<Receiver<ExportResult>>,
    focused: bool,
    project_path: Option<PathBuf>,
    saved: Option<project::ProjectState>,
    recent: RecentProjects,
    preferences: Preferences,
    export_options: ExportOptions,
    applied: Values,
    settings_window: SettingsWindow,
    closing: bool,
    title: String,
}

impl ImposeApp {
    pub fn new(forced: Option<Language>, ctx: &egui::Context) -> Self {
        let preferences = Preferences::load();
        let values = preferences.values().clone();
        let language = forced.unwrap_or_else(|| values.language(environment));
        i18n::set_language(language);
        theme::install(ctx);
        ctx.set_theme(theme::forced_from_env().unwrap_or(theme::preference(values.appearance)));
        let export_options = preferences.export_options();
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        ImposeApp {
            language,
            settings: Settings::shown(values.new_project_defaults()),
            store: LinkStore::new(),
            message: Message::None,
            message_revision: 0,
            split_pages: 0,
            preview: Preview::new(Some(ctx.clone())),
            links_window: LinksWindow::with_preview(values.links_preview),
            dialog: None,
            exporting: None,
            focused: false,
            project_path: None,
            saved: None,
            recent: RecentProjects::load(),
            preferences,
            export_options,
            applied: values,
            settings_window: SettingsWindow::default(),
            closing: false,
            title: crate::WINDOW_NAME.to_string(),
        }
    }

    fn set_message(&mut self, message: Message) {
        self.message = message;
        self.message_revision = self.store.revision();
    }

    fn preview_request(&self) -> Option<preview::Request> {
        let pages = self.store.document_info().map_or(0, |i| i.page_count);
        let mut config = self.settings.config(pages).ok()?;
        config.document_name = self.document_name();
        let drawing = self
            .store
            .document_info()
            .and_then(|info| Drawing::new(&info, &self.settings));
        Some(preview::Request {
            links: self.store.page_links(),
            config,
            options: self.export_options.clone(),
            language: self.language,
            revision: self.store.content_revision(),
            drawing,
        })
    }

    fn update_preview(&mut self, ctx: &egui::Context) {
        self.preview.poll(ctx);
        if self.store.is_empty() {
            if self.preview.groups() > 0 || self.preview.busy() {
                self.preview.clear();
            }
            return;
        }
        if let Some(request) = self.preview_request()
            && let Some(wait) = self.preview.update(request, Instant::now())
        {
            ctx.request_repaint_after(wait);
        }
        self.preview.handle_keys(ctx);
    }

    fn follow_list(&mut self) {
        let pages = self.store.document_info().map_or(0, |i| i.page_count);
        if pages != self.split_pages {
            if !self.settings.signatures_touched {
                self.settings.auto_split(pages);
            }
            self.split_pages = pages;
        }
        if self.store.revision() != self.message_revision {
            self.message = Message::None;
            self.message_revision = self.store.revision();
        }
    }

    pub fn open(&mut self, paths: Vec<PathBuf>) {
        self.open_paths(paths);
    }

    fn open_pdfs(&mut self, paths: Vec<PathBuf>) {
        let paths = sorted_by_name(paths);
        if self.store.is_plain() {
            self.load(&paths);
        } else {
            self.dialog = Some((Place::Main, Dialog::ReplaceOrAppend { paths }));
        }
    }

    fn load(&mut self, paths: &[PathBuf]) {
        let errors = self.store.replace_all(paths);
        if errors.len() < paths.len() {
            self.split_pages = self.store.document_info().map_or(0, |i| i.page_count);
            self.settings.follow_new_document(self.split_pages);
        }
        self.follow_list();
        if !errors.is_empty() {
            self.set_message(Message::Error(t::error(&errors.join(" · "))));
        }
    }

    fn add_pdfs(&mut self, paths: Vec<PathBuf>, at: Option<usize>, place: Place) {
        let errors = self.store.insert_files(&sorted_by_name(paths), at);
        self.follow_list();
        if !errors.is_empty() {
            self.dialog = Some((place, Dialog::CannotLink { errors }));
        }
    }

    fn pdf_dialog(&self) -> rfd::FileDialog {
        let mut dialog = rfd::FileDialog::new().add_filter("PDF", &["pdf", "PDF"]);
        if let Some(dir) = self.store.primary_file().and_then(Path::parent) {
            dialog = dialog.set_directory(dir);
        }
        dialog
    }

    fn choose_pdfs(&mut self) {
        if let Some(paths) = self.pdf_dialog().set_title(t::open()).pick_files() {
            self.open_pdfs(paths);
        }
    }

    fn handle_dropped_files(&mut self, ui: &egui::Ui) {
        let dropped: Vec<PathBuf> = ui.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        if dropped.is_empty() {
            return;
        }
        self.open_paths(dropped);
    }

    fn open_links(&mut self, ctx: &egui::Context) {
        if self.links_window.open {
            ctx.send_viewport_cmd_to(links_viewport_id(), egui::ViewportCommand::Focus);
        }
        self.links_window.open = true;
        self.store.check_links();
    }

    fn refresh(&mut self, only: Option<&Path>, place: Place, then: AfterRefresh) {
        let plan = self.store.plan_refresh(only);
        if plan.shrunk.is_empty() {
            self.store.commit(plan);
            self.after_refresh(then);
        } else {
            self.dialog = Some((place, Dialog::FewerPages { plan, then }));
        }
    }

    fn after_refresh(&mut self, then: AfterRefresh) {
        self.follow_list();
        if then == AfterRefresh::ReportInStatus {
            self.set_message(Message::Info(t::links_updated()));
        }
    }

    fn relink(&mut self, old: &Path) {
        let mut dialog = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf", "PDF"])
            .set_title(t::choose_replacement(&file_name(old)));
        if let Some(dir) = old.parent().filter(|d| d.is_dir()) {
            dialog = dialog.set_directory(dir);
        }
        if old.exists() {
            dialog = dialog.set_file_name(file_name(old));
        }
        let Some(new) = dialog.pick_file() else {
            return;
        };
        match self.store.relink(old, &new) {
            Ok(Relinked::SameFile) => self.refresh(Some(old), Place::Links, AfterRefresh::Nothing),
            Ok(Relinked::Moved { .. }) => self.follow_list(),
            Err(RelinkError::PageCount {
                old,
                new,
                before,
                after,
            }) => {
                let text = t::cannot_relink_text(&file_name(&new), after, &file_name(&old), before);
                self.dialog = Some((Place::Links, Dialog::CannotRelink { text }));
            }
            Err(RelinkError::Unreadable(error)) => {
                self.dialog = Some((
                    Place::Links,
                    Dialog::CannotLink {
                        errors: vec![error],
                    },
                ));
            }
        }
    }

    fn run(&mut self, command: Command) {
        match command {
            Command::AddPdfs => {
                if let Some(paths) = self.pdf_dialog().set_title(t::add()).pick_files() {
                    self.add_pdfs(paths, None, Place::Links);
                }
            }
            Command::Dropped { paths, at } => self.add_pdfs(paths, at, Place::Links),
            Command::Refresh(only) => {
                self.refresh(only.as_deref(), Place::Links, AfterRefresh::Nothing)
            }
            Command::Relink(path) => self.relink(&path),
            Command::Reveal(path) => {
                if let Err(error) = crate::reveal::show_in_folder(&path) {
                    eprintln!("{}: {error}", t::show_in_folder());
                }
            }
        }
    }

    fn show_dialog(&mut self, ui: &mut egui::Ui, place: Place) {
        let links_open = self.links_window.open;
        let Some((at, dialog)) = &mut self.dialog else {
            return;
        };
        let here = *at == place || (place == Place::Main && !links_open);
        if !here {
            return;
        }
        let Some(choice) = dialogs::show(ui, dialog) else {
            return;
        };
        let Some((_, dialog)) = self.dialog.take() else {
            return;
        };
        self.answer(ui.ctx(), dialog, choice);
    }

    fn answer(&mut self, ctx: &egui::Context, dialog: Dialog, choice: Choice) {
        match (dialog, choice) {
            (Dialog::ReplaceOrAppend { paths }, Choice::Replace) => self.load(&paths),
            (Dialog::ReplaceOrAppend { paths }, Choice::Append) => {
                let end = self.store.len();
                let errors = self.store.insert_files(&paths, Some(end));
                self.follow_list();
                if !errors.is_empty() {
                    self.set_message(Message::Error(t::error(&errors.join(" · "))));
                }
            }
            (Dialog::FewerPages { plan, then }, Choice::Ok) => {
                self.store.commit(plan);
                self.after_refresh(then);
            }
            (Dialog::ExportBlocked { .. }, Choice::OpenLinks) => self.open_links(ctx),
            (Dialog::RefreshBeforeExport { .. }, Choice::Update) => {
                self.refresh(None, Place::Main, AfterRefresh::ReportInStatus)
            }
            (Dialog::SaveChanges { then, .. }, Choice::Save) => {
                self.answer_save_changes(then, true);
                ctx.request_repaint();
            }
            (Dialog::SaveChanges { then, .. }, Choice::DontSave) => {
                self.answer_save_changes(then, false);
                ctx.request_repaint();
            }
            (Dialog::ExportProfile { menu, picked, .. }, Choice::Export) => {
                self.select_profile(&menu, &picked);
                self.export_confirmed(ctx);
            }
            (Dialog::ExportRunning, Choice::Quit) => {
                self.confirm_then(AfterSave::Close);
                ctx.request_repaint();
            }
            _ => {}
        }
    }

    fn links_viewport(&mut self, ctx: &egui::Context) {
        let mut builder = egui::ViewportBuilder::default()
            .with_title(t::links_window_title(self.project_title().as_deref()))
            .with_app_id(crate::icon::APP_ID)
            .with_inner_size([960.0, 600.0])
            .with_min_inner_size([640.0, 340.0])
            .with_drag_and_drop(true);
        if let Some(window_icon) = crate::icon::window_icon() {
            builder = builder.with_icon(window_icon);
        }
        ctx.show_viewport_immediate(links_viewport_id(), builder, |ui, _class| {
            let mode = self.settings.bleed_mode();
            let bleed_mm = self
                .store
                .reference()
                .map_or(0.0, |r| r.bleed_pt(mode) / imposematic_core::MM_TO_PT);
            let mut commands = Vec::new();
            let modal = self.dialog.is_some();
            self.links_window.ui(
                ui,
                links_window::Env {
                    store: &mut self.store,
                    preview: &mut self.preview,
                    mode,
                    bleed_mm,
                    commands: &mut commands,
                    modal,
                    profile_notice: self.preferences.values().shows_print_condition_notice(),
                },
            );
            for command in commands {
                self.run(command);
            }
            self.follow_list();
            self.show_dialog(ui, Place::Links);
            if ui.input(|i| i.viewport().close_requested()) {
                self.links_window.open = false;
            }
        });
    }

    fn open_settings(&mut self, ctx: &egui::Context, pane: Option<Pane>) {
        if let Some(pane) = pane {
            self.preferences.update(|v| v.settings_pane = pane);
        }
        if self.settings_window.open {
            ctx.send_viewport_cmd_to(settings_window::viewport_id(), egui::ViewportCommand::Focus);
        } else {
            self.settings_window.show();
        }
    }

    fn settings_viewport(&mut self, ctx: &egui::Context) {
        let mut builder = egui::ViewportBuilder::default()
            .with_title(t::settings())
            .with_app_id(crate::icon::APP_ID)
            .with_inner_size(settings_window::SIZE)
            .with_min_inner_size(settings_window::MIN_SIZE);
        if let Some(window_icon) = crate::icon::window_icon() {
            builder = builder.with_icon(window_icon);
        }
        ctx.show_viewport_immediate(settings_window::viewport_id(), builder, |ui, _class| {
            let env = settings_window::Env {
                preferences: &mut self.preferences,
                current: Values::defaults_from(&self.settings.stored()),
            };
            if self.settings_window.ui(ui, env) {
                self.export_options = self.preferences.export_options();
            }
            let escape =
                !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(Key::Escape));
            if escape || ui.input(|i| i.viewport().close_requested()) {
                self.settings_window.open = false;
            }
        });
    }

    fn apply_preferences(&mut self, ctx: &egui::Context) {
        let preview_on = self.links_window.preview_on;
        if preview_on != self.preferences.values().links_preview {
            self.preferences.update(|v| v.links_preview = preview_on);
        }
        if *self.preferences.values() == self.applied {
            return;
        }
        let values = self.preferences.values().clone();
        let before = std::mem::replace(&mut self.applied, values.clone());
        if values.appearance != before.appearance {
            ctx.set_theme(theme::preference(values.appearance));
        }
        if values.language != before.language {
            self.language = values.language(environment);
            i18n::set_language(self.language);
            self.settings.follow_language();
        }
        if (values.output_profile, &values.output_profile_name)
            != (before.output_profile, &before.output_profile_name)
        {
            self.export_options = self.preferences.export_options();
        }
        if values.new_project_settings != before.new_project_settings && self.is_untouched(&before)
        {
            self.settings = Settings::shown(values.new_project_defaults());
        }
        ctx.request_repaint();
    }

    fn export(&mut self, ctx: &egui::Context) {
        if self.exporting.is_some() {
            return;
        }
        self.store.check_links();
        if let Some(problem) = self.store.blocking_summary() {
            self.dialog = Some((Place::Main, Dialog::ExportBlocked { problem }));
            return;
        }
        let changed = self.store.changed_files();
        if !changed.is_empty() {
            let files = changed.iter().map(|p| file_name(p)).collect();
            self.dialog = Some((Place::Main, Dialog::RefreshBeforeExport { files }));
            return;
        }
        if self.export_job().is_none() {
            return;
        }
        if self.preferences.values().ask_before_export {
            let values = self.preferences.values().clone();
            let picked = Entry::of(&values);
            let dialog = Dialog::ExportProfile {
                menu: ProfileMenu::load(),
                values: Box::new(values),
                picked,
            };
            self.dialog = Some((Place::Main, dialog));
            return;
        }
        self.export_confirmed(ctx);
    }

    fn export_job(&mut self) -> Option<(ImpositionConfig, PathBuf)> {
        let pages = self.store.document_info().map_or(0, |i| i.page_count);
        let mut config = match self.settings.config(pages) {
            Ok(config) => config,
            Err(message) => {
                self.set_message(Message::Error(message));
                return None;
            }
        };
        let Some(primary) = self.store.primary_file().map(Path::to_path_buf) else {
            self.set_message(Message::Error(t::error(&texts::no_linked_pages())));
            return None;
        };
        config.document_name = self.document_name();
        Some((config, primary))
    }

    fn export_confirmed(&mut self, ctx: &egui::Context) {
        let Some((config, primary)) = self.export_job() else {
            return;
        };
        let suggested = self.output_suggestion(&primary);
        let mut dialog = rfd::FileDialog::new().add_filter("PDF", &["pdf"]);
        if let Some(name) = suggested.file_name() {
            dialog = dialog.set_file_name(name.to_string_lossy());
        }
        let folder = suggested.parent().map(Path::to_path_buf);
        let created = folder.as_deref().is_some_and(create_if_missing);
        if let Some(dir) = &folder {
            dialog = dialog.set_directory(dir);
        }
        let chosen = dialog.save_file();
        if created
            && let Some(dir) = &folder
            && chosen.as_deref().and_then(Path::parent) != Some(dir.as_path())
        {
            remove_if_empty(dir);
        }
        let Some(output) = chosen else {
            return;
        };
        let options = self.preferences.export_options();
        self.export_options = options.clone();
        let links = self.store.page_links();
        let language = self.language;
        let (tx, rx) = mpsc::channel();
        let repaint = ctx.clone();
        std::thread::Builder::new()
            .name("export".to_string())
            .spawn(move || {
                let result = i18n::with_language_override(language, || {
                    impose(&links, &config, &options, Some(&output))
                        .map_err(|error| error.to_string())
                });
                let _ = tx.send(result);
                repaint.request_repaint();
            })
            .expect("Thread des Exports");
        self.exporting = Some(rx);
        self.message = Message::None;
    }

    pub(super) fn select_profile(&mut self, menu: &ProfileMenu, entry: &Entry) {
        if !menu.apply(entry, &mut self.preferences) {
            eprintln!("{}: {}", t::output_profile(), entry.title());
        }
        self.export_options = self.preferences.export_options();
    }

    fn poll_export(&mut self) {
        let Some(rx) = &self.exporting else {
            return;
        };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err(t::error("")),
        };
        self.exporting = None;
        if matches!(self.dialog, Some((_, Dialog::ExportRunning))) {
            self.dialog = None;
        }
        let message = match result {
            Ok(outcome) => {
                show_output(&outcome.output_path, self.preferences.values().after_export);
                Message::Info(exported_text(&outcome))
            }
            Err(error) => Message::Error(t::error(&error)),
        };
        self.set_message(message);
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        let can_export = !self.store.is_empty() && self.exporting.is_none();
        let label = if self.exporting.is_some() {
            t::exporting_button()
        } else {
            t::export()
        };
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let button = widgets::button(
                ui,
                &label,
                ButtonKind::Primary,
                can_export,
                theme::STATUS_BUTTON_HEIGHT,
                0.0,
            );
            if button.clicked() {
                self.export(ui.ctx());
            }
            ui.add_space(16.0 - theme::GAP);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let status = self.status(ui.visuals());
                let mut job = egui::text::LayoutJob::default();
                job.append(
                    &status.text,
                    0.0,
                    egui::TextFormat::simple(theme::body_font(), status.color),
                );
                let warning = if status.content_too_large {
                    Some((t::content_too_large(), t::content_too_large_help()))
                } else {
                    status
                        .does_not_fit
                        .as_deref()
                        .map(|format| (t::does_not_fit(format), t::does_not_fit_help()))
                };
                if let Some((warning, _)) = &warning {
                    let p = theme::palette(ui.visuals());
                    job.append(
                        &format!(" · {warning}"),
                        0.0,
                        egui::TextFormat::simple(theme::body_font(), p.warn),
                    );
                }
                job.wrap = egui::text::TextWrapping::truncate_at_width(ui.available_width());
                let opens_formats = status.does_not_fit.is_some();
                let sense = if status.opens_links || opens_formats {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let mut response = ui.add(egui::Label::new(job).sense(sense).selectable(false));
                if let Some((_, help)) = warning {
                    response = response.on_hover_text(help);
                }
                if opens_formats {
                    let response = response.clone().on_hover_cursor(CursorIcon::PointingHand);
                    if response.clicked() {
                        self.open_settings(ui.ctx(), Some(Pane::Formats));
                    }
                }
                if status.opens_links {
                    let response = response.on_hover_cursor(CursorIcon::PointingHand);
                    if response.clicked() {
                        self.open_links(ui.ctx());
                    }
                }
            });
        });
    }

    fn status(&self, visuals: &egui::Visuals) -> Status {
        let p = theme::palette(visuals);
        let plain = |text: String, color| Status {
            text,
            color,
            content_too_large: false,
            does_not_fit: None,
            opens_links: false,
        };
        if self.exporting.is_some() {
            return plain(t::exporting(), p.text);
        }
        match &self.message {
            Message::Error(text) => return plain(text.clone(), p.error),
            Message::Info(text) => return plain(text.clone(), p.text),
            Message::None => {}
        }
        if self.store.is_empty() {
            return plain(t::no_pdf_loaded(), p.text_weak);
        }
        if let Some(problem) = self.store.blocking_summary() {
            return Status {
                opens_links: true,
                ..plain(t::links_problem(&problem), p.error)
            };
        }
        if !self.store.changed_files().is_empty() {
            return Status {
                opens_links: true,
                ..plain(t::links_changed(), p.warn)
            };
        }
        let Some(info) = self.store.document_info() else {
            return plain(texts::no_linked_pages(), p.error);
        };
        let values = self.preferences.values();
        let formats = values.format_check.then(|| values.selected_formats());
        match state::status_line(&info, &self.settings, formats.as_deref()) {
            Ok(line) => Status {
                content_too_large: line.content_too_large,
                does_not_fit: line.does_not_fit,
                ..plain(line.text, p.text)
            },
            Err(problem) => plain(problem, p.error),
        }
    }
}

struct Status {
    text: String,
    color: egui::Color32,
    content_too_large: bool,
    does_not_fit: Option<String>,
    opens_links: bool,
}

fn exported_text(outcome: &ImpositionOutcome) -> String {
    let file = file_name(&outcome.output_path);
    let size = format!(
        "{} × {} mm",
        i18n::decimal(outcome.sheet_size_mm.0, 0),
        i18n::decimal(outcome.sheet_size_mm.1, 0)
    );
    let mut text = t::exported(
        &file,
        outcome.print_sheets,
        &size,
        &outcome.signatures,
        outcome.padded_pages / 2,
        &i18n::decimal(outcome.bleed_mm, 1),
    );
    if let Some(pdfx) = &outcome.pdfx {
        text.push_str(" · ");
        text.push_str(&pdfx.version);
    }
    text
}

fn show_output(path: &Path, after: AfterExport) {
    let result = match after {
        AfterExport::Nothing => return,
        AfterExport::Reveal => crate::reveal::show_in_folder(path),
        AfterExport::Open => crate::reveal::open_file(path),
    };
    if let Err(error) = result {
        eprintln!("{}: {error}", path.display());
    }
}

fn create_if_missing(folder: &Path) -> bool {
    !folder.exists() && std::fs::create_dir_all(folder).is_ok()
}

fn remove_if_empty(folder: &Path) {
    if std::fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_none()) {
        let _ = std::fs::remove_dir(folder);
    }
}

fn environment(key: &str) -> Option<String> {
    if key == crate::preferences::PREFERRED_LANGUAGES {
        #[cfg(target_os = "macos")]
        return Some(imposematic_macos::preferred_languages().join(","));
        #[cfg(not(target_os = "macos"))]
        return None;
    }
    std::env::var(key).ok()
}

impl eframe::App for ImposeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let focused = ui.input(|i| i.viewport().focused.unwrap_or(false));
        if focused && !self.focused {
            self.store.check_links();
        }
        self.focused = focused;
        if self.dialog.is_none() {
            #[cfg(target_os = "macos")]
            self.system_requests(&ctx);
            self.handle_dropped_files(ui);
            self.keys(ui);
        }
        self.poll_export();
        self.follow_list();
        self.update_preview(&ctx);

        let visuals = ui.visuals().clone();
        egui::Panel::bottom("status")
            .resizable(false)
            .exact_size(theme::STATUS_HEIGHT)
            .frame(theme::ground_frame(&visuals).inner_margin(theme::STATUS_MARGIN))
            .show(ui, |ui| self.status_bar(ui));
        egui::Panel::left("sidebar")
            .resizable(false)
            .exact_size(theme::SIDEBAR_WIDTH)
            .frame(theme::ground_frame(&visuals))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        egui::Frame::new()
                            .inner_margin(theme::SIDEBAR_MARGIN)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                self.sidebar(ui);
                            });
                    });
            });
        egui::Panel::top("preview-header")
            .resizable(false)
            .exact_size(theme::HEADER_HEIGHT)
            .frame(theme::ground_frame(&visuals).inner_margin(theme::HEADER_MARGIN))
            .show(ui, |ui| self.preview.header(ui));
        egui::CentralPanel::no_frame()
            .frame(theme::surface_frame(&visuals))
            .show(ui, |ui| {
                let note = (!self.preview.has_pdfium()).then(t::pdfium_missing);
                self.preview.canvas(ui, note);
            });
        self.show_dialog(ui, Place::Main);

        if self.links_window.open {
            self.links_viewport(&ctx);
        }
        if self.settings_window.open {
            self.settings_viewport(&ctx);
        }
        self.apply_preferences(&ctx);
        self.handle_close(&ctx);
        self.update_title(&ctx);
    }
}

impl ImposeApp {
    #[cfg(target_os = "macos")]
    fn system_requests(&mut self, ctx: &egui::Context) {
        while self.dialog.is_none()
            && let Some(request) = imposematic_macos::next_request()
        {
            match request {
                imposematic_macos::Request::Open(paths) => self.open(paths),
                imposematic_macos::Request::Quit => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    fn keys(&mut self, ui: &egui::Ui) {
        let typing = ui.ctx().egui_wants_keyboard_input();
        let command = Modifiers::COMMAND;
        let mut settings = false;
        let (new, open, save_as, save, export, links, undo, redo) = ui.input_mut(|i| {
            if i.consume_key(command, Key::Comma) {
                settings = true;
            }
            let new = i.consume_key(command, Key::N);
            let open = i.consume_key(command, Key::O);
            let save_as = i.consume_key(command | Modifiers::SHIFT, Key::S);
            let save = i.consume_key(command, Key::S);
            let export = i.consume_key(command, Key::E);
            let links = i.consume_key(command, Key::L);
            if typing {
                return (new, open, save_as, save, export, links, false, false);
            }
            let redo =
                i.consume_key(command | Modifiers::SHIFT, Key::Z) || i.consume_key(command, Key::Y);
            let undo = i.consume_key(command, Key::Z);
            (new, open, save_as, save, export, links, undo, redo)
        });
        if settings {
            self.open_settings(ui.ctx(), None);
        }
        if new {
            self.new_project();
        }
        if open {
            self.choose_and_open();
        }
        if save_as {
            self.save_as();
        } else if save {
            self.save();
        }
        if export && !self.store.is_empty() {
            self.export(ui.ctx());
        }
        if links {
            self.open_links(ui.ctx());
        }
        if redo {
            self.store.redo();
        }
        if undo {
            self.store.undo();
        }
    }
}
