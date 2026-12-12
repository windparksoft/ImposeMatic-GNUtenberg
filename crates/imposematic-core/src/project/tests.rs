// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use super::*;
use crate::config::Duplex;
use crate::i18n::Language;
use crate::i18n::test_support::with_language;
use crate::layout::{BindingStyle, FoldScheme, GridMode};
use crate::sample::{self, SampleSpec};

fn root(path: &str) -> String {
    if cfg!(windows) {
        format!("C:{path}")
    } else {
        path.to_string()
    }
}

fn file(path: &str) -> PathBuf {
    PathBuf::from(root(path))
}

fn temp_dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("imposematic-project-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn a5() -> PageInfo {
    PageInfo {
        trim_width_pt: 419.528,
        trim_height_pt: 595.276,
        bleed_pt: 8.504,
        min_bleed_pt: 0.0,
    }
}

fn a4() -> PageInfo {
    PageInfo {
        trim_width_pt: 595.276,
        trim_height_pt: 841.89,
        bleed_pt: 0.0,
        min_bleed_pt: 0.0,
    }
}

fn sample_project() -> Project {
    let intent = ProjectOutputIntent {
        subtype: "GTS_PDFX".into(),
        identifier: Some("FOGRA39".into()),
        condition: Some("Coated".into()),
        profile_digest: Some("abc-12".into()),
    };
    let stamp = FileStamp {
        modified: Some(SystemTime::UNIX_EPOCH + Duration::from_millis(1_780_000_000_125)),
        size: Some(5803),
    };
    let settings = ProjectSettings {
        mode: ProjectMode::Zine,
        book_binding: BindingStyle::Perfect,
        fold_scheme: FoldScheme::Cross,
        signatures: vec![16, 8, 16],
        signatures_touched: true,
        thickness_text: "0,12".into(),
        duplex: Duplex::ShortEdge,
        bleed_choice: BleedChoice::Manual,
        grid_mode: GridMode::CutStack,
        grid_columns: 3,
        ..Default::default()
    };
    let mut first_pages = vec![a5(); 300];
    first_pages.extend([a4(), a5()]);
    let mut pages = vec![
        ProjectPage::Page { file: 1, page: 1 },
        ProjectPage::Blank,
        ProjectPage::Blank,
    ];
    pages.extend((1..=300).map(|page| ProjectPage::Page { file: 0, page }));
    pages.extend([
        ProjectPage::Page { file: 0, page: 7 },
        ProjectPage::Page { file: 0, page: 6 },
        ProjectPage::Page { file: 1, page: 2 },
    ]);
    Project {
        files: vec![
            ProjectSource {
                relative_path: Some("PDFs/Inhalt.pdf".into()),
                absolute_path: "/Auftrag/PDFs/Inhalt.pdf".into(),
                stamp: Some(stamp),
                digest: Some("00ff".into()),
                pages: first_pages,
                output_intent: Some(intent),
            },
            ProjectSource {
                relative_path: Some("../Umschlag.pdf".into()),
                absolute_path: "/Umschlag.pdf".into(),
                stamp: None,
                digest: None,
                pages: vec![a5(), a5()],
                output_intent: None,
            },
        ],
        pages,
        settings,
    }
}

fn url() -> PathBuf {
    file("/Auftrag/Test.impo")
}

fn failure(json: &str) -> ProjectError {
    Project::from_json(json.as_bytes(), &url()).unwrap_err()
}

#[test]
fn test_project_file_round_trip() {
    let project = sample_project();
    let text = project.to_json();
    let back = Project::from_json(text.as_bytes(), &url()).unwrap();
    assert_eq!(back, project, "Sichern → Öffnen ergibt dasselbe Projekt");
    assert!(text.contains(r#""format" : "imposition-projekt""#));
    assert!(text.contains(r#""version" : 1"#));
    assert!(text.contains(r#""path" : "PDFs/Inhalt.pdf""#));
    assert!(text.contains(r#""absolutePath" : "/Auftrag/PDFs/Inhalt.pdf""#));
    assert!(text.contains(r#""modified" : "2026-05-28T20:26:40.125Z""#));
    assert!(text.contains(r#""profileDigest" : "abc-12""#));
    assert!(text.contains(r#""thickness" : "0,12""#));
    assert!(text.contains(r#""first" : 1"#) && text.contains(r#""last" : 300"#));
    assert!(text.contains(r#""count" : 300"#));
    assert!(
        text.len() < 4096,
        "Datei bleibt klein: {} Bytes",
        text.len()
    );
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    let second = &value["files"][1];
    assert!(second.get("modified").is_none() && second.get("size").is_none());
    assert!(second.get("sha256").is_none() && second.get("outputIntent").is_none());
    assert_eq!(value["pages"][1], serde_json::json!({ "blank": 2 }));
    let runs = value["pages"].as_array().unwrap();
    assert_eq!(runs.len(), 6);
    assert_eq!(
        runs[3],
        serde_json::json!({ "file": 0, "first": 7, "last": 7 })
    );
    assert_eq!(
        runs[4],
        serde_json::json!({ "file": 0, "first": 6, "last": 6 })
    );
    assert_eq!(back.to_json(), text);
}

#[test]
fn test_project_file_defaults_and_unknown_fields() {
    let sparse = r#"{"format":"imposition-projekt","version":1,"zukunft":true,
        "files":[],"pages":[{"blank":2}],
        "settings":{"mode":"zine","nochNichtErfunden":3,"infoSize":null}}"#;
    let lean = Project::from_json(sparse.as_bytes(), &url()).unwrap();
    let expected = ProjectSettings {
        mode: ProjectMode::Zine,
        ..Default::default()
    };
    assert_eq!(
        lean.settings, expected,
        "fehlende Einstellungen: Standardwerte"
    );
    assert_eq!(lean.pages, [ProjectPage::Blank, ProjectPage::Blank]);
    let bare = r#"{"format":"imposition-projekt","version":0,"files":[],"pages":[]}"#;
    let bare = Project::from_json(bare.as_bytes(), &url()).unwrap();
    assert_eq!(bare.settings, ProjectSettings::default());
    let null =
        r#"{"format":"imposition-projekt","version":1,"files":[],"pages":[],"settings":null}"#;
    assert_eq!(
        Project::from_json(null.as_bytes(), &url())
            .unwrap()
            .settings,
        ProjectSettings::default()
    );
    let files = r#"{"format":"imposition-projekt","version":1,"pages":[],"files":[
        {"absolutePath":"/a.pdf","pages":[]},
        {"absolutePath":"/b.pdf","modified":"irgendwann","size":10,"pages":[]}]}"#;
    let project = Project::from_json(files.as_bytes(), &url()).unwrap();
    assert_eq!(project.files[0].stamp, None);
    assert_eq!(project.files[0].relative_path, None);
    assert_eq!(
        project.files[1].stamp,
        Some(FileStamp {
            modified: None,
            size: Some(10)
        })
    );
}

#[test]
fn test_project_file_rejected() {
    assert_eq!(
        failure(r#"{"format":"imposition-projekt","version":99}"#),
        ProjectError::NewerVersion {
            path: url(),
            version: 99
        },
        "neuere Formatversion wird abgelehnt"
    );
    {
        let _g = with_language(Language::De);
        let message = failure(r#"{"format":"imposition-projekt","version":2}"#).to_string();
        assert!(message.contains("neueren Version"), "{message}");
        assert!(message.contains("„Test.impo“"), "{message}");
        assert!(message.contains("Dateiformat 2, diese Version liest bis 1"));
    }
    let not = ProjectError::NotAProject(url());
    assert_eq!(failure(r#"{"hallo":1}"#), not, "fremdes JSON");
    assert_eq!(failure("%PDF-1.4"), not, "kein JSON");
    assert_eq!(failure(r#"["imposition-projekt",1]"#), not, "kein Objekt");
    assert_eq!(failure(r#"{"format":"anderes","version":1}"#), not);
    assert_eq!(
        failure(r#"{"format":"imposition-projekt"}"#),
        not,
        "ohne Version"
    );
    assert_eq!(
        failure(r#"{"format":"imposition-projekt","version":"1"}"#),
        not
    );

    let damaged = ProjectError::Damaged(url());
    let with = |rest: &str| {
        failure(&format!(
            r#"{{"format":"imposition-projekt","version":1,{rest}}}"#
        ))
    };
    assert_eq!(
        with(r#""files":[],"pages":[{"file":0,"first":1,"last":2}]"#),
        damaged,
        "Link auf eine Datei, die es nicht gibt"
    );
    assert_eq!(
        with(r#""files":[],"pages":[{"blank":2000000000}]"#),
        damaged,
        "unsinnige Seitenzahl"
    );
    assert_eq!(with(r#""files":[],"pages":[{"blank":0}]"#), damaged);
    assert_eq!(
        with(r#""files":[],"pages":[{"blank":1},{"blank":9223372036854775807}]"#),
        damaged,
        "kein Überlauf"
    );
    assert_eq!(
        with(
            r#""files":[{"absolutePath":"/a.pdf","pages":[{"count":1,"width":1,"height":1,"bleed":0,"minBleed":0},{"count":9223372036854775807,"width":1,"height":1,"bleed":0,"minBleed":0}]}],"pages":[]"#
        ),
        damaged
    );
    assert_eq!(with(r#""files":[]"#), damaged, "ohne Seitenliste");
    assert_eq!(with(r#""pages":[]"#), damaged, "ohne Dateien");
    let one_file = r#""files":[{"absolutePath":"/a.pdf","pages":[]}]"#;
    assert_eq!(
        with(&format!(
            r#"{one_file},"pages":[{{"file":0,"first":0,"last":2}}]"#
        )),
        damaged
    );
    assert_eq!(
        with(&format!(r#"{one_file},"pages":[{{"file":0,"first":1}}]"#)),
        damaged
    );
    assert_eq!(
        with(&format!(
            r#"{one_file},"pages":[{{"file":0,"first":1,"last":9223372036854775807}}]"#
        )),
        damaged
    );
    assert_eq!(
        with(
            r#""files":[{"absolutePath":"/a.pdf","pages":[{"count":0,"width":1,"height":1,"bleed":0,"minBleed":0}]}],"pages":[]"#
        ),
        damaged,
        "Format ohne Seiten"
    );
    assert_eq!(
        with(r#""files":[{"pages":[]}],"pages":[]"#),
        damaged,
        "Datei ohne Ort"
    );
    assert_eq!(
        with(r#""files":[],"pages":[],"settings":{"mode":"heft"}"#),
        damaged,
        "unbekannte Heftart"
    );
    assert_eq!(
        with(r#""files":[],"pages":[],"settings":{"cropMarks":"ja"}"#),
        damaged
    );
    let down = format!(
        r#"{{"format":"imposition-projekt","version":1,{one_file},"pages":[{{"file":0,"first":3,"last":1}}]}}"#
    );
    let project = Project::from_json(down.as_bytes(), &url()).unwrap();
    assert_eq!(
        project.pages,
        [3, 2, 1].map(|page| ProjectPage::Page { file: 0, page })
    );
}

#[test]
fn test_project_errors_in_three_languages() {
    let path = file("/Auftrag/Fest.impo");
    let errors = [
        ProjectError::CannotRead(path.clone()),
        ProjectError::NotAProject(path.clone()),
        ProjectError::NewerVersion {
            path: path.clone(),
            version: 9,
        },
        ProjectError::Damaged(path.clone()),
        ProjectError::CannotWrite {
            path: path.clone(),
            reason: "x".into(),
        },
    ];
    let mut texts: Vec<Vec<String>> = Vec::new();
    for language in Language::ALL {
        let _g = with_language(language);
        let these: Vec<String> = errors.iter().map(|e| e.to_string()).collect();
        assert!(these.iter().all(|t| t.contains("Fest.impo")), "{these:?}");
        texts.push(these);
    }
    for ((de, en), ja) in texts[0].iter().zip(&texts[1]).zip(&texts[2]) {
        assert!(de != en && en != ja && de != ja, "{de} / {en} / {ja}");
    }
    let _g = with_language(Language::En);
    assert_eq!(
        errors[2].to_string(),
        "“Fest.impo” was saved with a newer version of ImposeMatic (file format 9; this version \
         reads up to 1) and cannot be opened here."
    );
}

#[test]
fn test_project_paths() {
    let rel = |f: &str, d: &str| relative_path(&file(f), &file(d)).unwrap();
    assert_eq!(rel("/Auftrag/PDFs/a.pdf", "/Auftrag"), "PDFs/a.pdf");
    assert_eq!(rel("/Auftrag/a.pdf", "/Auftrag"), "a.pdf");
    assert_eq!(
        rel("/Jobs/Bilder/a.pdf", "/Jobs/Auftrag/Projekt"),
        "../../Bilder/a.pdf"
    );
    assert_eq!(
        rel("/Aufträge/Müller & Co/Über uns.pdf", "/Aufträge"),
        "Müller & Co/Über uns.pdf",
        "Leerzeichen und Umlaute bleiben"
    );
    assert_eq!(rel("/Auftrag/x/../PDFs/./a.pdf", "/Auftrag"), "PDFs/a.pdf");
    if cfg!(windows) {
        assert_eq!(
            relative_path(Path::new(r"D:\Bilder\a.pdf"), Path::new(r"C:\Auftrag")),
            None,
            "anderes Laufwerk"
        );
        assert_eq!(
            relative_path(
                Path::new(r"c:\Auftrag\PDFs\a.pdf"),
                Path::new(r"C:\Auftrag")
            ),
            Some("PDFs/a.pdf".to_string())
        );
        assert_eq!(portable_path(Path::new(r"C:\Jobs\a.pdf")), "C:/Jobs/a.pdf");
    } else {
        assert_eq!(portable_path(Path::new(r"/Jobs/a\b.pdf")), r"/Jobs/a\b.pdf");
    }
    assert_eq!(normalize_path(&file("/a/../../b")), file("/b"));

    let source = ProjectSource {
        relative_path: Some("PDFs/a.pdf".into()),
        absolute_path: root("/Alt/Auftrag/PDFs/a.pdf"),
        stamp: None,
        digest: None,
        pages: Vec::new(),
        output_intent: None,
    };
    let location = |directory: &str, existing: &[&str]| {
        let existing: Vec<PathBuf> = existing.iter().map(|p| file(p)).collect();
        source.location_with(&file(directory), |p| existing.iter().any(|e| e == p))
    };
    assert_eq!(
        location("/Neu/Auftrag", &["/Neu/Auftrag/PDFs/a.pdf"]),
        file("/Neu/Auftrag/PDFs/a.pdf"),
        "Ordner samt PDFs verschoben: der relative Pfad trägt"
    );
    assert_eq!(
        location("/Schreibtisch", &["/Alt/Auftrag/PDFs/a.pdf"]),
        file("/Alt/Auftrag/PDFs/a.pdf"),
        "nur die Projektdatei verschoben: der absolute Pfad trägt"
    );
    assert_eq!(
        location("/Kopie", &["/Kopie/PDFs/a.pdf", "/Alt/Auftrag/PDFs/a.pdf"]),
        file("/Kopie/PDFs/a.pdf"),
        "Ordner kopiert: die Kopie arbeitet mit den kopierten PDFs"
    );
    assert_eq!(
        location("/Neu/Auftrag", &["/Neu/Auftrag/PDFs"]),
        file("/Neu/Auftrag/PDFs/a.pdf"),
        "Datei fehlt im umgezogenen Ordner: gesucht wird dort"
    );
    assert_eq!(
        location("/Schreibtisch", &[]),
        file("/Alt/Auftrag/PDFs/a.pdf"),
        "Datei fehlt überall: gemeldet wird der alte Ort"
    );

    let above = ProjectSource {
        relative_path: Some("../Umschlag.pdf".into()),
        absolute_path: root("/Alt/Umschlag.pdf"),
        ..source.clone()
    };
    assert_eq!(
        above.location_with(&file("/Neu/Auftrag"), |p| p == file("/Neu/Umschlag.pdf")),
        file("/Neu/Umschlag.pdf"),
        "„..“ wird aufgelöst"
    );
    let absolute_only = ProjectSource {
        relative_path: None,
        ..source.clone()
    };
    assert_eq!(
        absolute_only.location_with(&file("/Neu"), |_| true),
        file("/Alt/Auftrag/PDFs/a.pdf")
    );
}

#[test]
fn test_file_stamps() {
    let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_780_000_000);
    let stamp = |seconds: u64, size: u64| FileStamp {
        modified: Some(time + Duration::from_secs(seconds)),
        size: Some(size),
    };
    assert!(stamp(0, 10).matches(&stamp(2, 10), STAMP_TOLERANCE));
    assert!(stamp(2, 10).matches(&stamp(0, 10), STAMP_TOLERANCE));
    assert!(!stamp(0, 10).matches(&stamp(3, 10), STAMP_TOLERANCE));
    assert!(!stamp(0, 10).matches(&stamp(0, 11), STAMP_TOLERANCE));
    let unknown = FileStamp {
        modified: None,
        size: Some(10),
    };
    assert!(!unknown.matches(&unknown, STAMP_TOLERANCE));

    let dir = temp_dir("stamps");
    let path = dir.join("a.pdf");
    fs::write(&path, b"abc").unwrap();
    assert_eq!(
        file_digest(&path).unwrap(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(file_digest(&dir.join("fehlt.pdf")), None);
    let current = FileStamp::current(&path).unwrap();
    assert_eq!(current.size, Some(3));
    assert!(file_is_unchanged(
        &path,
        &current,
        Some(&current),
        None,
        STAMP_TOLERANCE
    ));
    let moved = FileStamp {
        modified: Some(time),
        size: Some(3),
    };
    let digest = file_digest(&path).unwrap();
    assert!(file_is_unchanged(
        &path,
        &current,
        Some(&moved),
        Some(&digest),
        STAMP_TOLERANCE
    ));
    assert!(!file_is_unchanged(
        &path,
        &current,
        Some(&moved),
        Some("00"),
        STAMP_TOLERANCE
    ));
    assert!(!file_is_unchanged(
        &path,
        &current,
        Some(&moved),
        None,
        STAMP_TOLERANCE
    ));
    assert!(!file_is_unchanged(
        &path,
        &current,
        None,
        Some(&digest),
        STAMP_TOLERANCE
    ));
    assert_eq!(FileStamp::current(&dir), None, "ein Ordner ist keine Datei");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_project_from_links_and_back() {
    let dir = temp_dir("links");
    let pdfs = dir.join("PDFs");
    fs::create_dir_all(&pdfs).unwrap();
    let inner = pdfs.join("Inhalt.pdf");
    let cover = dir.join("Umschlag.pdf");
    sample::write(
        &SampleSpec {
            pages: 6,
            bleed_mm: 3.0,
            output_condition: Some("FOGRA39".into()),
            ..Default::default()
        },
        &inner,
    )
    .unwrap();
    sample::write(
        &SampleSpec {
            pages: 2,
            width_mm: 210.0,
            height_mm: 297.0,
            ..Default::default()
        },
        &cover,
    )
    .unwrap();
    let missing = dir.join("Fehlt.pdf");
    let links = vec![
        PageLink::Page {
            path: cover.clone(),
            page: 1,
        },
        PageLink::Blank,
        PageLink::Page {
            path: inner.clone(),
            page: 1,
        },
        PageLink::Page {
            path: pdfs.join("..").join("PDFs").join("Inhalt.pdf"),
            page: 2,
        },
        PageLink::Page {
            path: missing.clone(),
            page: 1,
        },
        PageLink::Page {
            path: cover.clone(),
            page: 2,
        },
    ];
    let project_path = dir.join("Projekt").join("Fest.impo");
    fs::create_dir_all(project_path.parent().unwrap()).unwrap();
    let settings = ProjectSettings {
        mode: ProjectMode::Zine,
        ..Default::default()
    };
    let project = Project::from_links(&links, settings, &project_path);

    assert_eq!(project.files.len(), 3, "dieselbe Datei nur einmal");
    assert_eq!(
        project.pages,
        [
            ProjectPage::Page { file: 0, page: 1 },
            ProjectPage::Blank,
            ProjectPage::Page { file: 1, page: 1 },
            ProjectPage::Page { file: 1, page: 2 },
            ProjectPage::Page { file: 2, page: 1 },
            ProjectPage::Page { file: 0, page: 2 },
        ]
    );
    let [cover_source, inner_source, missing_source] = &project.files[..] else {
        unreachable!()
    };
    assert_eq!(
        cover_source.relative_path.as_deref(),
        Some("../Umschlag.pdf")
    );
    assert_eq!(
        inner_source.relative_path.as_deref(),
        Some("../PDFs/Inhalt.pdf")
    );
    assert!(!inner_source.absolute_path.contains('\\'));
    assert_eq!(inner_source.pages.len(), 6);
    assert!((inner_source.pages[0].bleed_mm() - 3.0).abs() < 0.01);
    let intent = inner_source.output_intent.as_ref().unwrap();
    assert_eq!(intent.display_name(), "FOGRA39");
    assert_eq!(
        intent.profile_digest, None,
        "das Testdokument bettet kein Profil ein"
    );
    assert_eq!(
        inner_source.digest.as_deref(),
        file_digest(&inner).as_deref()
    );
    assert_eq!(inner_source.stamp, FileStamp::current(&inner));
    assert_eq!(cover_source.output_intent, None);
    assert_eq!(missing_source.stamp, None, "nicht lesbar: kein Stand");
    assert_eq!(missing_source.digest, None);
    assert!(missing_source.pages.is_empty());

    project.write(&project_path).unwrap();
    let back = Project::read(&project_path).unwrap();
    assert_eq!(back.pages, project.pages);
    assert_eq!(back.settings, project.settings);
    assert_eq!(back.files[1].pages, project.files[1].pages);
    let job = back.job(&project_path).unwrap();
    assert_eq!(job.config.document_name.as_deref(), Some("Fest"));
    assert!(job.config.single);
    assert_eq!(job.links.len(), 6);
    assert_eq!(job.links[1], PageLink::Blank);
    assert_eq!(job.links[2].path(), Some(normalize_path(&inner).as_path()));
    assert_eq!(back.files[1].state_at(&inner), LinkState::Unchanged);
    assert_eq!(back.files[2].state_at(&missing), LinkState::Missing);

    let moved = temp_dir("links-moved");
    fs::create_dir_all(moved.join("PDFs")).unwrap();
    fs::create_dir_all(moved.join("Projekt")).unwrap();
    fs::copy(&inner, moved.join("PDFs").join("Inhalt.pdf")).unwrap();
    fs::copy(&cover, moved.join("Umschlag.pdf")).unwrap();
    let moved_project = moved.join("Projekt").join("Fest.impo");
    fs::copy(&project_path, &moved_project).unwrap();
    let job = Project::read(&moved_project)
        .unwrap()
        .job(&moved_project)
        .unwrap();
    assert_eq!(
        job.links[0].path(),
        Some(normalize_path(&moved.join("Umschlag.pdf")).as_path())
    );
    let copied = moved.join("PDFs").join("Inhalt.pdf");
    assert_eq!(back.files[1].state_at(&copied), LinkState::Unchanged);
    fs::write(&copied, b"anders").unwrap();
    assert_eq!(back.files[1].state_at(&copied), LinkState::Changed);

    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&moved);
}

#[test]
fn test_project_write_and_read_errors() {
    let dir = temp_dir("write");
    let path = dir.join("Neu.impo");
    let project = sample_project();
    project.write(&path).unwrap();
    project.write(&path).unwrap();
    let names: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, [std::ffi::OsString::from("Neu.impo")]);
    assert_eq!(Project::read(&path).unwrap(), project);

    let nowhere = dir.join("fehlt").join("Neu.impo");
    assert!(matches!(
        project.write(&nowhere),
        Err(ProjectError::CannotWrite { path, .. }) if path == nowhere
    ));
    assert_eq!(
        Project::read(&dir.join("fehlt.impo")),
        Err(ProjectError::CannotRead(dir.join("fehlt.impo")))
    );
    assert!(is_project_path(Path::new("a/Fest.IMPO")));
    assert!(!is_project_path(Path::new("a/Fest.pdf")));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_page_links_of_a_hand_built_project() {
    let project = Project {
        files: vec![],
        pages: vec![ProjectPage::Page { file: 3, page: 1 }],
        ..Default::default()
    };
    assert_eq!(project.page_links(Path::new("/")), [PageLink::Blank]);
}

#[test]
fn test_output_profile_digest() {
    use lopdf::{Dictionary, Object, Stream};
    let fnv = |data: &[u8]| {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for &b in data {
            hash = (hash ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        format!("{hash:x}-{}", data.len())
    };
    assert_eq!(fnv(b"abc"), "e71fa2190541574b-3");
    let large = b"ICC-Profil ".repeat(400);
    let dir = temp_dir("profile");
    for (name, data, compressed) in [
        ("roh.pdf", b"abc".to_vec(), false),
        ("gepackt.pdf", large, true),
    ] {
        let mut doc = sample::build(&SampleSpec {
            pages: 1,
            output_condition: Some("FOGRA39".into()),
            ..Default::default()
        });
        let mut profile = Stream::new(Dictionary::new(), data.clone());
        if compressed {
            let _ = profile.compress();
            assert!(profile.dict.has(b"Filter"));
        }
        let profile_id = doc.add_object(Object::Stream(profile));
        let catalog = doc.catalog_mut().unwrap();
        let Ok(Object::Array(intents)) = catalog.get_mut(b"OutputIntents") else {
            panic!("Druckbedingung erwartet");
        };
        let Object::Dictionary(intent) = &mut intents[0] else {
            panic!("Wörterbuch erwartet");
        };
        intent.set("DestOutputProfile", Object::Reference(profile_id));
        let path = dir.join(name);
        doc.save(&path).unwrap();
        let source = ProjectSource::capture(&path, &dir);
        let intent = source.output_intent.unwrap();
        assert_eq!(intent.profile_digest, Some(fnv(&data)), "{name}");
        assert_eq!(intent.identifier.as_deref(), Some("FOGRA39"));
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn display_names_of_projects() {
    let paths: Vec<PathBuf> = [
        "/auftraege/2025/druck/Heft.impo",
        "/auftraege/2026/druck/Heft.impo",
        "/auftraege/2026/Festschrift.impo",
        "/auftraege/2026/Festschrift.impo",
        "/a/Zine.impo",
        "/b/Zine.impo",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    let names = display_names(&paths);
    assert_eq!(names.len(), 5);
    assert_eq!(names[&paths[0]], "Heft — 2025/druck");
    assert_eq!(names[&paths[1]], "Heft — 2026/druck");
    assert_eq!(names[&paths[2]], "Festschrift");
    assert_eq!(names[&paths[4]], "Zine — a");
    assert_eq!(names[&paths[5]], "Zine — b");
}
