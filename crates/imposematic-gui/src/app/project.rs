// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::path::{Path, PathBuf};

use eframe::egui::{self, Ui};
use imposematic_core::project::{
    PROJECT_FILE_EXTENSION, Project, ProjectSettings, is_project_path, project_name,
};

use super::{ImposeApp, Message};
use crate::dialogs::{AfterSave, Dialog, Place};
use crate::links::{LinkSnapshot, file_name, is_pdf, standardized};
use crate::preferences::Values;
use crate::state::Settings;
use crate::texts as t;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct ProjectState {
    links: LinkSnapshot,
    settings: ProjectSettings,
}

impl ImposeApp {
    fn project_state(&self) -> ProjectState {
        ProjectState {
            links: self.store.snapshot(),
            settings: self.settings.stored(),
        }
    }

    pub(super) fn is_untouched(&self, values: &Values) -> bool {
        self.project_path.is_none()
            && self.store.is_empty()
            && Values::defaults_from(&self.settings.stored()) == values.new_project_defaults()
    }

    pub(super) fn is_edited(&self) -> bool {
        match &self.saved {
            Some(saved) => *saved != self.project_state(),
            None => !self.store.is_empty(),
        }
    }

    pub(super) fn project_title(&self) -> Option<String> {
        self.project_path.as_deref().map(project_name)
    }

    pub(super) fn document_name(&self) -> Option<String> {
        self.project_title()
    }

    pub(super) fn output_suggestion(&self, primary: &Path) -> PathBuf {
        let now = jiff::ZonedDateTime::now().datetime();
        suggested_output(
            self.preferences.values(),
            self.project_path.as_deref(),
            primary,
            &now,
        )
    }

    pub(super) fn window_title(&self) -> String {
        let edited = self.is_edited();
        match self.project_title() {
            Some(name) if edited => format!("*{name} — {}", crate::WINDOW_NAME),
            Some(name) => format!("{name} — {}", crate::WINDOW_NAME),
            None if edited => format!("*{} — {}", t::untitled(), crate::WINDOW_NAME),
            None => crate::WINDOW_NAME.to_string(),
        }
    }

    pub(super) fn update_title(&mut self, ctx: &egui::Context) {
        let title = self.window_title();
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    pub(super) fn save(&mut self) -> bool {
        match self.project_path.clone() {
            Some(path) => self.write_project(&path),
            None => self.save_as(),
        }
    }

    pub(super) fn save_as(&mut self) -> bool {
        let directory = match &self.project_path {
            Some(project) => project.parent().map(Path::to_path_buf),
            None => self
                .preferences
                .values()
                .project_directory(self.store.primary_file()),
        };
        let name = self
            .project_title()
            .or_else(|| self.store.primary_file().map(project_name))
            .filter(|n| !n.is_empty())
            .unwrap_or_else(t::untitled);
        let mut dialog = rfd::FileDialog::new()
            .add_filter(t::project_file_type(), &[PROJECT_FILE_EXTENSION])
            .set_file_name(format!("{name}.{PROJECT_FILE_EXTENSION}"));
        if let Some(directory) = directory {
            dialog = dialog.set_directory(directory);
        }
        let Some(path) = dialog.save_file() else {
            return false;
        };
        self.write_project(&with_project_extension(path))
    }

    fn write_project(&mut self, path: &Path) -> bool {
        let path = standardized(path);
        let project = self.store.project_for(self.settings.stored(), &path);
        if let Err(error) = project.write(&path) {
            let text = error.to_string();
            self.dialog = Some((Place::Main, Dialog::CannotSaveProject { text }));
            return false;
        }
        self.recent.note(&path);
        self.project_path = Some(path);
        self.saved = Some(self.project_state());
        true
    }

    pub(super) fn choose_and_open(&mut self) {
        let mut dialog = rfd::FileDialog::new()
            .add_filter(
                format!("{} · PDF", t::project_file_type()),
                &[PROJECT_FILE_EXTENSION, "pdf", "PDF"],
            )
            .add_filter(t::project_file_type(), &[PROJECT_FILE_EXTENSION])
            .add_filter("PDF", &["pdf", "PDF"]);
        if let Some(dir) = self
            .project_path
            .as_deref()
            .or(self.store.primary_file())
            .and_then(Path::parent)
        {
            dialog = dialog.set_directory(dir);
        }
        if let Some(paths) = dialog.pick_files() {
            self.open_paths(paths);
        }
    }

    pub(super) fn open_paths(&mut self, paths: Vec<PathBuf>) {
        let (projects, rest): (Vec<PathBuf>, Vec<PathBuf>) =
            paths.into_iter().partition(|p| is_project_path(p));
        let (pdfs, others): (Vec<PathBuf>, Vec<PathBuf>) =
            rest.into_iter().partition(|p| is_pdf(p));
        if let Some(first) = others.first() {
            self.set_message(Message::Error(t::not_a_pdf(
                &file_name(first),
                others.len() - 1,
            )));
        }
        if let Some(project) = projects.into_iter().next() {
            self.open_project(project);
        } else if !pdfs.is_empty() {
            self.open_pdfs(pdfs);
        }
    }

    pub(super) fn open_project(&mut self, path: PathBuf) {
        let path = standardized(&path);
        if self.project_path.as_ref() == Some(&path) {
            return;
        }
        self.confirm_then(AfterSave::Open(path));
    }

    pub(super) fn new_project(&mut self) {
        if self.project_path.is_none() && !self.is_edited() {
            return;
        }
        self.confirm_then(AfterSave::New);
    }

    pub(super) fn confirm_then(&mut self, then: AfterSave) {
        if self.is_edited() {
            let project = self.project_title();
            self.dialog = Some((Place::Main, Dialog::SaveChanges { project, then }));
        } else {
            self.proceed(then);
        }
    }

    pub(super) fn answer_save_changes(&mut self, then: AfterSave, save: bool) {
        if save && !self.save() {
            return;
        }
        self.proceed(then);
    }

    fn proceed(&mut self, then: AfterSave) {
        match then {
            AfterSave::Open(path) => {
                self.load_project(&path);
            }
            AfterSave::New => {
                let defaults = self.preferences.values().new_project_defaults();
                self.reset(Settings::shown(defaults));
            }
            AfterSave::Close => self.closing = true,
        }
    }

    fn load_project(&mut self, path: &Path) -> bool {
        let project = match Project::read(path) {
            Ok(project) => project,
            Err(error) => {
                let text = error.to_string();
                self.dialog = Some((Place::Main, Dialog::CannotOpenProject { text }));
                return false;
            }
        };
        let directory = path.parent().unwrap_or(Path::new(""));
        self.store.restore(&project, directory);
        let pages = self.store.document_info().map_or(0, |i| i.page_count);
        let mut settings = Settings::shown(project.settings);
        if settings.signatures.is_empty() && !settings.signatures_touched {
            settings.signatures = settings.signatures_for(pages);
        }
        self.settings = settings;
        self.split_pages = pages;
        self.project_path = Some(path.to_path_buf());
        self.saved = Some(self.project_state());
        self.message = Message::None;
        self.message_revision = self.store.revision();
        self.recent.note(path);
        true
    }

    fn reset(&mut self, settings: Settings) {
        self.store.restore(&Project::default(), Path::new(""));
        self.settings = settings;
        self.split_pages = 0;
        self.project_path = None;
        self.saved = None;
        self.message = Message::None;
        self.message_revision = self.store.revision();
    }

    pub(super) fn handle_close(&mut self, ctx: &egui::Context) {
        if self.closing {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        let exporting = self.exporting.is_some();
        if !exporting && !self.is_edited() {
            self.closing = true;
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        if self.dialog.is_some() {
            return;
        }
        if exporting {
            self.dialog = Some((Place::Main, Dialog::ExportRunning));
        } else {
            self.confirm_then(AfterSave::Close);
        }
    }

    pub(super) fn menu_button(&mut self, ui: &mut Ui, rect: egui::Rect) {
        let p = crate::theme::palette(ui.visuals());
        let mut button_ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        let response = crate::widgets::symbol_button(
            &mut button_ui,
            "≡",
            &t::menu(),
            rect.size(),
            egui::FontId::proportional(16.0),
            p.text_weak,
            egui::Sense::click(),
        );
        egui::Popup::menu(&response)
            .align(egui::RectAlign::BOTTOM_END)
            .show(|ui| self.project_menu(ui));
    }

    pub(super) fn project_menu(&mut self, ui: &mut Ui) {
        ui.set_min_width(MENU_WIDTH);
        let item = |ui: &mut Ui, label: String, shortcut: Option<String>, enabled: bool| {
            let mut button = egui::Button::new(label);
            if let Some(shortcut) = shortcut {
                button = button.shortcut_text(shortcut);
            }
            ui.add_enabled(enabled, button).clicked()
        };
        if item(ui, t::new_project(), Some(t::shortcut("N", false)), true) {
            ui.close();
            self.new_project();
        }
        if item(ui, t::open(), Some(t::shortcut("O", false)), true) {
            ui.close();
            self.choose_and_open();
        }
        let entries = self.recent.entries();
        ui.menu_button(t::open_recent(), |ui| {
            ui.set_min_width(200.0);
            for (path, name) in &entries {
                let response = ui.button(name).on_hover_text(path.display().to_string());
                if response.clicked() {
                    ui.close();
                    self.open_project(path.clone());
                }
            }
            if !entries.is_empty() {
                ui.separator();
            }
            if ui
                .add_enabled(!entries.is_empty(), egui::Button::new(t::clear_recent()))
                .clicked()
            {
                ui.close();
                self.recent.clear();
            }
        });
        ui.separator();
        if item(ui, t::save(), Some(t::shortcut("S", false)), true) {
            ui.close();
            self.save();
        }
        if item(ui, t::save_as(), Some(t::shortcut("S", true)), true) {
            ui.close();
            self.save_as();
        }
        ui.separator();
        let can_export = !self.store.is_empty() && self.exporting.is_none();
        if item(
            ui,
            t::export_menu(),
            Some(t::shortcut("E", false)),
            can_export,
        ) {
            ui.close();
            let ctx = ui.ctx().clone();
            self.export(&ctx);
        }
        ui.separator();
        if item(ui, t::settings_menu(), Some(t::shortcut(",", false)), true) {
            ui.close();
            let ctx = ui.ctx().clone();
            self.open_settings(&ctx, None);
        }
    }
}

const MENU_WIDTH: f32 = 240.0;

fn suggested_output(
    values: &Values,
    project: Option<&Path>,
    primary: &Path,
    now: &jiff::civil::DateTime,
) -> PathBuf {
    let anchor = project.unwrap_or(primary);
    let name = project_name(anchor);
    values
        .output_directory(anchor)
        .join(values.output_naming.file_name(&name, now))
}

fn with_project_extension(path: PathBuf) -> PathBuf {
    if is_project_path(&path) {
        path
    } else {
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(format!(".{PROJECT_FILE_EXTENSION}"));
        path.with_file_name(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_names() {
        use crate::preferences::{OutputNaming, OutputPlace};
        let now = jiff::civil::date(2026, 10, 8).at(14, 32, 0, 0);
        let mut values = Values::default();
        let primary = Path::new("/daten/heft.pdf");
        let project = Path::new("/projekte/Festschrift.impo");
        assert_eq!(
            suggested_output(&values, None, primary, &now),
            PathBuf::from("/daten/2026-10-08_14-32_heft_imposed.pdf")
        );
        assert_eq!(
            suggested_output(&values, Some(project), primary, &now),
            PathBuf::from("/projekte/2026-10-08_14-32_Festschrift_imposed.pdf")
        );
        values.output_naming = OutputNaming::Plain;
        values.output_place = OutputPlace::Subfolder;
        values.output_subfolder = Some("Ausgabe".to_string());
        assert_eq!(
            suggested_output(&values, Some(project), primary, &now),
            PathBuf::from("/projekte/Ausgabe/Festschrift_imposed.pdf")
        );
    }

    #[test]
    fn project_extension() {
        assert_eq!(
            with_project_extension(PathBuf::from("/a/Heft")),
            PathBuf::from("/a/Heft.impo")
        );
        assert_eq!(
            with_project_extension(PathBuf::from("/a/Heft.IMPO")),
            PathBuf::from("/a/Heft.IMPO")
        );
        assert_eq!(
            with_project_extension(PathBuf::from("/a/Heft.v2")),
            PathBuf::from("/a/Heft.v2.impo")
        );
    }
}
