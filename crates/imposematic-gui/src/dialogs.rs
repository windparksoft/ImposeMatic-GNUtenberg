// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::path::PathBuf;

use eframe::egui::{self, RichText, TextStyle};

use crate::links::{RefreshPlan, file_name};
use crate::output_profile::{self, Entry, ProfileMenu};
use crate::preferences::Values;
use crate::texts as t;
use crate::theme;
use crate::widgets::{self, ButtonKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Main,
    Links,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterRefresh {
    Nothing,
    ReportInStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AfterSave {
    Open(PathBuf),
    New,
    Close,
}

pub enum Dialog {
    ReplaceOrAppend {
        paths: Vec<PathBuf>,
    },
    FewerPages {
        plan: RefreshPlan,
        then: AfterRefresh,
    },
    ExportBlocked {
        problem: String,
    },
    RefreshBeforeExport {
        files: Vec<String>,
    },
    CannotLink {
        errors: Vec<String>,
    },
    CannotRelink {
        text: String,
    },
    SaveChanges {
        project: Option<String>,
        then: AfterSave,
    },
    CannotSaveProject {
        text: String,
    },
    CannotOpenProject {
        text: String,
    },
    ExportProfile {
        menu: ProfileMenu,
        values: Box<Values>,
        picked: Entry,
    },
    ExportRunning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Replace,
    Append,
    Ok,
    OpenLinks,
    Update,
    Save,
    DontSave,
    Export,
    Quit,
    Cancel,
}

impl Dialog {
    fn title(&self) -> String {
        match self {
            Dialog::ReplaceOrAppend { .. } => t::replace_links_title(),
            Dialog::FewerPages { plan, .. } => {
                let files: Vec<String> = plan.shrunk.iter().map(|c| file_name(&c.path)).collect();
                t::fewer_pages_title(&files)
            }
            Dialog::ExportBlocked { .. } => t::cannot_export_title(),
            Dialog::RefreshBeforeExport { files } => t::files_changed_title(files),
            Dialog::CannotLink { errors } => t::cannot_link_title(errors.len()),
            Dialog::CannotRelink { .. } => t::cannot_relink_title(),
            Dialog::SaveChanges { project, .. } => t::save_changes_title(project.as_deref()),
            Dialog::CannotSaveProject { .. } => t::cannot_save_project(),
            Dialog::CannotOpenProject { .. } => t::cannot_open_project(),
            Dialog::ExportProfile { .. } => t::export_title(),
            Dialog::ExportRunning => t::export_running_title(),
        }
    }

    fn text(&self) -> Option<String> {
        match self {
            Dialog::ReplaceOrAppend { paths } => Some(t::replace_links_text(paths.len())),
            Dialog::FewerPages { plan, .. } => {
                let lines: Vec<String> = plan
                    .shrunk
                    .iter()
                    .map(|c| t::fewer_pages_line(&file_name(&c.path), c.after, c.before))
                    .collect();
                Some(format!("{}\n\n{}", lines.join("\n"), t::fewer_pages_text()))
            }
            Dialog::ExportBlocked { problem } => Some(t::cannot_export_text(problem)),
            Dialog::RefreshBeforeExport { .. } => None,
            Dialog::CannotLink { errors } => Some(errors.join("\n")),
            Dialog::CannotRelink { text }
            | Dialog::CannotSaveProject { text }
            | Dialog::CannotOpenProject { text } => Some(text.clone()),
            Dialog::SaveChanges { project, .. } => Some(t::save_changes_text(project.is_some())),
            Dialog::ExportProfile { .. } => Some(t::colors_footnote()),
            Dialog::ExportRunning => Some(t::export_running_text()),
        }
    }

    fn buttons(&self) -> Vec<(Choice, String)> {
        match self {
            Dialog::ReplaceOrAppend { .. } => vec![
                (Choice::Replace, t::replace()),
                (Choice::Append, t::append()),
                (Choice::Cancel, t::cancel()),
            ],
            Dialog::FewerPages { .. } => {
                vec![(Choice::Ok, t::ok()), (Choice::Cancel, t::cancel())]
            }
            Dialog::ExportBlocked { .. } => vec![
                (Choice::OpenLinks, t::open_pdf_links()),
                (Choice::Cancel, t::cancel()),
            ],
            Dialog::RefreshBeforeExport { .. } => {
                vec![(Choice::Update, t::update()), (Choice::Cancel, t::cancel())]
            }
            Dialog::CannotLink { .. }
            | Dialog::CannotRelink { .. }
            | Dialog::CannotSaveProject { .. }
            | Dialog::CannotOpenProject { .. } => vec![(Choice::Ok, t::ok())],
            Dialog::SaveChanges { project, .. } => vec![
                (
                    Choice::Save,
                    if project.is_some() {
                        t::save()
                    } else {
                        t::save_ellipsis()
                    },
                ),
                (Choice::DontSave, t::dont_save()),
                (Choice::Cancel, t::cancel()),
            ],
            Dialog::ExportProfile { .. } => vec![
                (Choice::Export, t::export_button()),
                (Choice::Cancel, t::cancel()),
            ],
            Dialog::ExportRunning => vec![
                (Choice::Cancel, t::keep_exporting()),
                (Choice::Quit, t::quit_anyway()),
            ],
        }
    }

    fn dismiss(&self) -> Choice {
        match self {
            Dialog::CannotLink { .. }
            | Dialog::CannotRelink { .. }
            | Dialog::CannotSaveProject { .. }
            | Dialog::CannotOpenProject { .. } => Choice::Ok,
            _ => Choice::Cancel,
        }
    }
}

const DIALOG_WIDTH: f32 = 420.0;

pub fn show(ui: &mut egui::Ui, dialog: &mut Dialog) -> Option<Choice> {
    let mut choice = None;
    let id = egui::Id::unique("dialog").with(std::mem::discriminant(&*dialog));
    let modal = egui::Modal::new(id).show(ui.ctx(), |ui| {
        ui.set_width(DIALOG_WIDTH);
        ui.label(RichText::new(dialog.title()).text_style(TextStyle::Heading));
        if let Some(text) = dialog.text() {
            ui.add_space(theme::GAP);
            ui.label(text);
        }
        if let Dialog::ExportProfile {
            menu,
            values,
            picked,
        } = dialog
        {
            ui.add_space(theme::GAP * 2.0);
            profile_row(ui, menu, values, picked);
        }
        ui.add_space(theme::GAP * 2.0);
        let buttons = dialog.buttons();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (index, (button, label)) in buttons.iter().enumerate() {
                let kind = if index == 0 {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Outline
                };
                if widgets::button(ui, label, kind, true, theme::FIELD_HEIGHT, 76.0).clicked() {
                    choice = Some(*button);
                }
            }
        });
        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            choice = buttons.first().map(|(c, _)| *c);
        }
    });
    if choice.is_none() && modal.should_close() {
        choice = Some(dialog.dismiss());
    }
    choice
}

fn profile_row(ui: &mut egui::Ui, menu: &mut ProfileMenu, values: &Values, picked: &mut Entry) {
    ui.horizontal(|ui| {
        ui.label(t::output_profile());
        let mut clicked = None;
        widgets::dropdown(ui, "export-profile", picked.title(), 260.0, |ui| {
            ui.ctx().move_to_top(ui.layer_id());
            ui.set_min_width(260.0);
            clicked = output_profile::items(ui, menu, values, picked);
        });
        match clicked {
            Some(Entry::Choose) => {
                if let Some(entry) =
                    output_profile::choose_profile_file().and_then(|path| menu.choose_file(&path))
                {
                    *picked = entry;
                }
            }
            Some(entry) => *picked = entry,
            None => {}
        }
    });
}
