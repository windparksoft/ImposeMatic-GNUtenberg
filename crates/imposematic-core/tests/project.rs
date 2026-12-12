// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use imposematic_core::i18n::{self, Language};
use imposematic_core::project::{
    BleedChoice, FileStamp, LinkState, PaperMode, Project, ProjectError, ProjectMode, ProjectPage,
};
use imposematic_core::sample::{self, SampleSpec};
use imposematic_core::{
    BindingStyle, BleedMode, ExportOptions, FoldScheme, PageLink, PaperSize, impose,
};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "imposematic-project-it-{}-{name}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn festschrift_is_read_as_the_mac_version_wrote_it() {
    let path = fixture("festschrift.impo");
    let project = Project::read(&path).unwrap();

    assert_eq!(project.files.len(), 2);
    let cover = &project.files[0];
    assert_eq!(cover.relative_path.as_deref(), Some("Umschlag.pdf"));
    assert_eq!(cover.absolute_path, "/Auftrag/Festschrift/Umschlag.pdf");
    assert_eq!(
        cover.stamp,
        Some(FileStamp {
            modified: Some(SystemTime::UNIX_EPOCH + Duration::from_millis(1_773_480_413_589)),
            size: Some(48211),
        })
    );
    assert_eq!(cover.digest.as_deref().map(str::len), Some(64));
    assert_eq!(cover.pages.len(), 2);
    assert!((cover.pages[0].width_mm() - 210.0).abs() < 1e-9);
    assert_eq!(cover.output_intent, None);

    let inner = &project.files[1];
    assert_eq!(inner.pages.len(), 12, "11 × A5 und 1 × A4 in zwei Läufen");
    assert!((inner.pages[0].bleed_mm() - 3.0).abs() < 1e-9);
    assert!((inner.pages[11].height_mm() - 297.0).abs() < 1e-9);
    let intent = inner.output_intent.as_ref().unwrap();
    assert_eq!(intent.display_name(), "FOGRA39");
    assert_eq!(
        intent.profile_digest.as_deref(),
        Some("8c2f1e0d9b7a6543-654352")
    );

    let mut pages = vec![ProjectPage::Page { file: 0, page: 1 }, ProjectPage::Blank];
    pages.extend((1..=12).map(|page| ProjectPage::Page { file: 1, page }));
    pages.push(ProjectPage::Page { file: 0, page: 2 });
    assert_eq!(project.pages, pages);

    let s = &project.settings;
    assert_eq!(s.mode, ProjectMode::Buch);
    assert_eq!(s.signatures, [8, 8]);
    assert!(s.signatures_touched);
    assert_eq!(s.thickness_text, "0,1");
    assert_eq!(s.mark_length_text, "4,5");
    assert_eq!(s.paper_mode, PaperMode::Format);
    assert_eq!(
        (s.paper_format_id.as_str(), s.paper_format_name.as_str()),
        ("a3", "A3")
    );
    assert_eq!(s.bleed_choice, BleedChoice::Auto);
    assert!(s.page_info_on && s.info_line_on && !s.page_numbers_on);

    let text = fs::read_to_string(&path).unwrap();
    assert_eq!(project.to_json(), text);
}

#[test]
fn festschrift_as_a_job() {
    let path = fixture("festschrift.impo");
    let project = Project::read(&path).unwrap();
    let links = project.page_links_with(Path::new("/irgendwo"), |_| false);
    assert_eq!(links.len(), 15);
    assert_eq!(links[1], PageLink::Blank);
    assert_eq!(
        links[2],
        PageLink::Page {
            path: PathBuf::from("/Auftrag/Festschrift/PDFs/Inhalt.pdf"),
            page: 1
        }
    );
    let job = project.job(&path).unwrap();
    assert_eq!(job.config.document_name.as_deref(), Some("festschrift"));
    let c = &job.config;
    assert!(!c.single);
    assert_eq!(c.signatures, [8, 8]);
    assert_eq!(c.binding, BindingStyle::Saddle);
    assert_eq!(c.fold_scheme, FoldScheme::Simple);
    assert_eq!(c.thickness_mm, 0.1);
    assert_eq!(c.mark_length_mm, 4.5);
    assert_eq!(c.bleed, BleedMode::Auto);
    assert_eq!(
        c.paper,
        PaperSize::Format {
            short_mm: 297.0,
            long_mm: 420.0
        }
    );
    assert_eq!((c.back_offset.x_mm, c.back_offset.y_mm), (0.5, -1.0));
    assert!(c.info_line && !c.page_numbers);
}

#[test]
fn sparse_zine_gets_defaults() {
    let path = fixture("zine-schlank.impo");
    let project = Project::read(&path).unwrap();
    assert_eq!(project.files[0].relative_path, None);
    assert_eq!(project.files[0].stamp, None);
    let numbers: Vec<Option<usize>> = project
        .pages
        .iter()
        .map(|p| match p {
            ProjectPage::Page { page, .. } => Some(*page),
            ProjectPage::Blank => None,
        })
        .collect();
    assert_eq!(
        numbers,
        [
            Some(8),
            Some(7),
            Some(6),
            Some(5),
            None,
            None,
            Some(1),
            Some(2),
            Some(3),
            Some(4)
        ]
    );
    let s = &project.settings;
    assert_eq!(s.mode, ProjectMode::Zine);
    assert!(s.rtl_binding);
    assert_eq!(s.mark_offset_text, "3", "fehlt: Standardwert");
    let c = project.job(&path).unwrap().config;
    assert!(c.single && c.right_to_left);
    assert_eq!(c.fold_scheme, FoldScheme::Cross);
    assert_eq!(c.thickness_mm, 0.08);
    assert!(c.crop_marks && c.fold_marks);
    let again = Project::from_json(project.to_json().as_bytes(), &path).unwrap();
    assert_eq!(again, project);
}

#[test]
fn newer_version_is_rejected_in_three_languages() {
    let path = fixture("neuere-version.impo");
    let error = Project::read(&path).unwrap_err();
    assert_eq!(
        error,
        ProjectError::NewerVersion {
            path: path.clone(),
            version: 2
        }
    );
    let expected = [
        (
            Language::De,
            "„neuere-version.impo“ wurde mit einer neueren Version von ImposeMatic gesichert \
             (Dateiformat 2, diese Version liest bis 1) und kann hier nicht geöffnet werden.",
        ),
        (
            Language::En,
            "“neuere-version.impo” was saved with a newer version of ImposeMatic (file format 2; \
             this version reads up to 1) and cannot be opened here.",
        ),
        (
            Language::Ja,
            "“neuere-version.impo”は新しいバージョンの ImposeMatic で保存されているため、開けません\
             （ファイル形式 2、このバージョンで読めるのは 1 まで）。",
        ),
    ];
    for (language, text) in expected {
        let message = i18n::with_language_override(language, || error.to_string());
        assert_eq!(message, text);
    }
}

#[test]
fn moved_festschrift_is_imposed() {
    let dir = temp_dir("festschrift");
    fs::create_dir_all(dir.join("PDFs")).unwrap();
    let project_path = dir.join("Festschrift.impo");
    fs::copy(fixture("festschrift.impo"), &project_path).unwrap();
    sample::write(
        &SampleSpec {
            pages: 2,
            width_mm: 210.0,
            height_mm: 297.0,
            first_number: 100,
            ..Default::default()
        },
        &dir.join("Umschlag.pdf"),
    )
    .unwrap();
    let inner = dir.join("PDFs").join("Inhalt.pdf");
    sample::write(
        &SampleSpec {
            pages: 12,
            bleed_mm: 3.0,
            ..Default::default()
        },
        &inner,
    )
    .unwrap();

    let project = Project::read(&project_path).unwrap();
    let job = project.job(&project_path).unwrap();
    assert_eq!(job.config.document_name.as_deref(), Some("Festschrift"));
    let found = job.links[2].path().unwrap();
    assert!(found.ends_with(Path::new("PDFs").join("Inhalt.pdf")));
    assert!(found.is_file(), "relativ gefunden: {}", found.display());
    assert_eq!(project.files[1].state_at(found), LinkState::Changed);

    let output = dir.join("Festschrift_imposed.pdf");
    let outcome = impose(
        &job.links,
        &job.config,
        &ExportOptions::default(),
        Some(&output),
    )
    .unwrap();
    assert_eq!(outcome.original_pages, 15);
    assert_eq!(outcome.signatures, [8, 8]);
    assert_eq!(outcome.output_pages, 8);
    let (w, h) = outcome.sheet_size_mm;
    assert!(
        (w - 420.0).abs() < 0.5 && (h - 297.0).abs() < 0.5,
        "{w} × {h}"
    );
    assert!((outcome.bleed_mm - 3.0).abs() < 0.01);
    assert!(output.is_file());
    let _ = fs::remove_dir_all(&dir);
}
