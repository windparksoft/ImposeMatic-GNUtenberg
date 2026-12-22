// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use eframe::egui::{self, Key, ViewportCommand, ViewportEvent, ViewportId, vec2};
use imposematic_core::i18n::{Language, with_language_override};
use imposematic_core::layout::MAX_SIGNATURE_SIZE;
use imposematic_core::project::PaperMode;
use imposematic_core::sample::{self, SampleSpec};
use imposematic_core::{FoldScheme, GridMode, RenderError};

use super::{ExportResult, ImposeApp, Message};
use crate::dialogs::{Choice, Dialog, Place};
use crate::preferences::tests::TempDir;
use crate::state::{self, BleedChoice, Mode, PaperChoice, Settings};

struct Window {
    ctx: egui::Context,
    frame: eframe::Frame,
    app: ImposeApp,
    time: f64,
}

#[derive(Debug, Default, PartialEq)]
struct Asked {
    close: bool,
    cancel_close: bool,
}

impl Window {
    fn new() -> Window {
        let ctx = egui::Context::default();
        let app = ImposeApp::new(Some(Language::De), &ctx);
        let mut window = Window {
            ctx,
            frame: eframe::Frame::_new_kittest(),
            app,
            time: 0.0,
        };
        window.show();
        window
    }

    fn draw(&mut self, events: Vec<egui::Event>, close: bool) -> Asked {
        self.time += 0.1;
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                vec2(1200.0, 1600.0),
            )),
            time: Some(self.time),
            focused: true,
            events,
            max_texture_side: Some(8192),
            ..Default::default()
        };
        if close {
            let root = input.viewports.entry(ViewportId::ROOT).or_default();
            root.events.push(ViewportEvent::Close);
        }
        let ctx = self.ctx.clone();
        let mut output = ctx.run_ui(input, |ui| {
            eframe::App::ui(&mut self.app, ui, &mut self.frame);
        });
        output.textures_delta.clear();
        let commands = &output.viewport_output[&ViewportId::ROOT].commands;
        let asked = Asked {
            close: commands.contains(&ViewportCommand::Close),
            cancel_close: commands.contains(&ViewportCommand::CancelClose),
        };
        std::hint::black_box(ctx.tessellate(output.shapes, output.pixels_per_point));
        asked
    }

    fn show(&mut self) -> Asked {
        self.draw(Vec::new(), false)
    }

    fn close(&mut self) -> Asked {
        self.draw(Vec::new(), true)
    }

    fn press(&mut self, key: Key) -> Asked {
        self.draw(
            vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            false,
        )
    }

    fn answer(&mut self, choice: Choice) {
        let (_, dialog) = self.app.dialog.take().expect("ein Dialog ist offen");
        self.app.answer(&self.ctx, dialog, choice);
    }

    fn start_export(&mut self) -> Sender<ExportResult> {
        let (tx, rx) = mpsc::channel();
        self.app.exporting = Some(rx);
        tx
    }

    fn asks_about_export(&self) -> bool {
        matches!(self.app.dialog, Some((Place::Main, Dialog::ExportRunning)))
    }

    fn asks_to_save(&self) -> bool {
        matches!(
            self.app.dialog,
            Some((Place::Main, Dialog::SaveChanges { .. }))
        )
    }
}

fn pdf(dir: &TempDir, name: &str, pages: usize) -> PathBuf {
    let path = dir.0.join(name);
    let spec = SampleSpec {
        pages,
        ..SampleSpec::default()
    };
    sample::write(&spec, &path).unwrap();
    path
}

fn de(body: impl FnOnce()) {
    with_language_override(Language::De, body);
}

#[test]
fn quit_while_exporting() {
    de(|| {
        let mut window = Window::new();
        assert!(!window.close().cancel_close);
        assert!(window.app.dialog.is_none() && window.app.closing);

        let mut window = Window::new();
        let export = window.start_export();
        assert!(window.close().cancel_close);
        assert!(window.asks_about_export() && !window.app.closing);
        assert!(window.close().cancel_close);
        assert!(window.asks_about_export());
        window.press(Key::Enter);
        assert!(window.app.dialog.is_none() && !window.app.closing);
        assert!(window.app.exporting.is_some());

        window.close();
        let failed = RenderError::CannotCreateOutput("druck.pdf".into()).to_string();
        export.send(Err(failed)).unwrap();
        assert!(!window.show().close);
        assert!(window.app.dialog.is_none() && !window.app.closing);
        assert!(matches!(&window.app.message, Message::Error(text) if text.contains("druck.pdf")));

        let _export = window.start_export();
        window.close();
        window.answer(Choice::Quit);
        assert!(window.app.closing);
        assert!(window.show().close);
    });
}

#[test]
fn quit_while_exporting_unsaved() {
    de(|| {
        let dir = TempDir::new("beenden");
        let mut window = Window::new();
        window.app.open(vec![pdf(&dir, "a.pdf", 4)]);
        let _export = window.start_export();
        assert!(window.close().cancel_close);
        assert!(window.asks_about_export());
        window.answer(Choice::Quit);
        assert!(window.asks_to_save() && !window.app.closing);
        window.answer(Choice::DontSave);
        assert!(window.app.closing);
        assert!(window.show().close);
    });
}

#[test]
fn loading_and_signatures() {
    de(|| {
        let dir = TempDir::new("laden");
        let mut window = Window::new();
        window.app.settings.set_mode(Mode::Sewn, 0);
        window.app.open(vec![pdf(&dir, "a.pdf", 20)]);
        assert_eq!(window.app.settings.signatures, [8, 8, 4]);
        window.app.settings.set_signature(0, 12);
        let broken = dir.0.join("defekt.pdf");
        std::fs::write(&broken, "kein PDF").unwrap();
        window.app.open(vec![broken]);
        assert_eq!(window.app.store.len(), 20);
        assert_eq!(window.app.settings.signatures, [12, 8, 4]);
        assert!(window.app.settings.signatures_touched);
        assert!(matches!(&window.app.message, Message::Error(text) if text.contains("defekt.pdf")));
        window.app.open(vec![pdf(&dir, "b.pdf", 40)]);
        assert_eq!(window.app.settings.signatures, [8, 8, 8, 8, 8]);
        assert!(!window.app.settings.signatures_touched);
        assert!(window.app.settings.config(40).is_ok());
    });
}

#[test]
fn endless_digits() {
    let digits = "9".repeat(24);
    let cross = |s: &mut Settings| s.set_fold_scheme(FoldScheme::Cross, Some(20));
    type Change<'a> = Box<dyn Fn(&mut Settings) + 'a>;
    let changes: Vec<(&str, Change)> = vec![
        (
            "Anschnitt",
            Box::new(|s| {
                s.bleed_choice = BleedChoice::Manual;
                s.manual_bleed_text = digits.clone();
            }),
        ),
        (
            "Kopfsteg",
            Box::new(|s| {
                cross(s);
                s.head_gap_auto = false;
                s.head_gap_text = digits.clone();
            }),
        ),
        ("Marken", Box::new(|s| s.mark_length_text = digits.clone())),
        (
            "Zeilenabstand",
            Box::new(|s| {
                s.grid_mode = GridMode::NUp;
                s.gutter_y_text = digits.clone();
            }),
        ),
        (
            "Versatz",
            Box::new(|s| s.front_offset_y_text = format!("-{digits}")),
        ),
        (
            "Papier",
            Box::new(|s| {
                s.paper_mode = PaperMode::Custom;
                s.paper_height_text = digits.clone();
            }),
        ),
    ];
    de(|| {
        let dir = TempDir::new("ziffern");
        let path = pdf(&dir, "a.pdf", 20);
        for (name, change) in &changes {
            let mut window = Window::new();
            window.app.open(vec![path.clone()]);
            let a3 = PaperChoice::Format("din.a3".to_string());
            window.app.settings.set_paper_choice(&a3);
            window.show();
            change(&mut window.app.settings);
            window.show();
            assert!(window.app.settings.config(20).is_err(), "{name}");
            let visuals = window.ctx.global_style().visuals.clone();
            let status = window.app.status(&visuals).text;
            assert!(status.starts_with("Gültige"), "{name}: {status}");
        }
    });
}

#[test]
fn largest_numbers() {
    de(|| {
        let dir = TempDir::new("groesste");
        let mut window = Window::new();
        window.app.settings.set_mode(Mode::Sewn, 0);
        window.app.open(vec![pdf(&dir, "a.pdf", 20)]);
        let settings = &mut window.app.settings;
        settings.set_paper_choice(&PaperChoice::Format("din.a3".to_string()));
        settings.set_fold_scheme(FoldScheme::Cross, Some(20));
        settings.head_gap_auto = false;
        settings.head_gap_text = "10000".to_string();
        assert!(settings.config(20).is_ok());
        window.app.preview.zoom = crate::preview::MAX_ZOOM;
        for _ in 0..200 {
            window.show();
            if window.app.preview.groups() > 0 && !window.app.preview.busy() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(window.app.preview.groups(), 3);
        window.show();
        let settings = &mut window.app.settings;
        settings.signatures = vec![400_000_000_000, usize::MAX - 7];
        settings.signatures_touched = true;
        settings.grid_mode = GridMode::NUp;
        (settings.grid_columns, settings.grid_rows) = (usize::MAX, usize::MAX);
        window.show();
        let info = window.app.store.document_info().unwrap();
        let grid = state::grid_size(&info, &window.app.settings);
        assert_eq!(grid, Some((state::MAX_GRID, state::MAX_GRID)));
        let visuals = window.ctx.global_style().visuals.clone();
        let status = window.app.status(&visuals).text;
        assert!(status.contains(&MAX_SIGNATURE_SIZE.to_string()), "{status}");
    });
}
