// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use imposematic_core::MM_TO_PT;
use imposematic_core::sample::{self, IccDescription, SampleSpec};
use lopdf::{Document, Object};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("imposematic-cli-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn sample_pdf(dir: &Path, name: &str, spec: &SampleSpec) -> PathBuf {
    let path = dir.join(name);
    sample::write(spec, &path).unwrap();
    path
}

fn imposematic(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_imposematic"))
        .args(args)
        .output()
        .expect("Programm startet")
}

fn arg(path: &Path) -> &str {
    path.to_str().unwrap()
}

fn sheets(path: &Path) -> Vec<(f64, f64)> {
    let doc = Document::load(path).unwrap();
    doc.get_pages()
        .values()
        .map(|&id| {
            let page = doc.get_dictionary(id).unwrap();
            let media = page.get(b"MediaBox").unwrap().as_array().unwrap();
            let n = |o: &Object| match o {
                Object::Integer(i) => *i as f64,
                Object::Real(r) => f64::from(*r),
                _ => panic!("Zahl erwartet"),
            };
            (
                (n(&media[2]) - n(&media[0])) / MM_TO_PT,
                (n(&media[3]) - n(&media[1])) / MM_TO_PT,
            )
        })
        .collect()
}

fn assert_sheets(path: &Path, count: usize, width_mm: f64, height_mm: f64) {
    let sheets = sheets(path);
    assert_eq!(sheets.len(), count, "Seitenzahl von {}", path.display());
    for (w, h) in sheets {
        assert!(
            (w - width_mm).abs() < 0.1 && (h - height_mm).abs() < 0.1,
            "Bogen {w:.2} × {h:.2} mm, erwartet {width_mm} × {height_mm} mm"
        );
    }
}

fn ok(output: &Output) -> String {
    assert!(
        output.status.success(),
        "Fehlschlag: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn zine_with_marks_and_bleed() {
    let dir = temp_dir("zine");
    let src = sample_pdf(
        &dir,
        "zine.pdf",
        &SampleSpec {
            pages: 16,
            bleed_mm: 3.0,
            ..Default::default()
        },
    );
    let out = dir.join("zine_druck.pdf");
    let stdout = ok(&imposematic(&[arg(&src), "--single", "-o", arg(&out)]));
    assert!(stdout.contains("Fertig: zine_druck.pdf"), "{stdout}");
    assert!(stdout.contains("Signaturen:     [16]"), "{stdout}");
    assert_sheets(&out, 8, 308.0, 222.0);

    let out = dir.join("zine_ohne.pdf");
    ok(&imposematic(&[
        arg(&src),
        "--single",
        "--no-marks",
        "--duplex",
        "short-edge",
        "-o",
        arg(&out),
    ]));
    assert_sheets(&out, 8, 302.0, 216.0);
}

#[test]
fn book_with_signatures() {
    let dir = temp_dir("buch");
    let src = sample_pdf(
        &dir,
        "buch.pdf",
        &SampleSpec {
            pages: 40,
            ..Default::default()
        },
    );
    let out = dir.join("buch_16_16_8.pdf");
    let stdout = ok(&imposematic(&[
        arg(&src),
        "--signatures",
        "16,16,8",
        "--thickness",
        "0.1",
        "-o",
        arg(&out),
    ]));
    assert!(stdout.contains("[16, 16, 8]"), "{stdout}");
    assert_sheets(&out, 20, 308.0, 222.0);

    let out = dir.join("buch_auto.pdf");
    let stdout = ok(&imposematic(&[arg(&src), "--auto", "12", "-o", arg(&out)]));
    assert!(stdout.contains("[12, 12, 12, 4]"), "{stdout}");
    assert_sheets(&out, 20, 308.0, 222.0);

    let out = dir.join("buch_kreuz.pdf");
    ok(&imposematic(&[
        arg(&src),
        "--auto",
        "8",
        "--cross-fold",
        "--bleed",
        "3",
        "--signature-marks",
        "-o",
        arg(&out),
    ]));
    assert_sheets(&out, 10, 308.0, 438.0);

    let out = dir.join("buch_klebe.pdf");
    ok(&imposematic(&[
        arg(&src),
        "--binding",
        "perfect",
        "--paper",
        "SRA3",
        "--nup",
        "auto",
        "--nup-mode",
        "stack",
        "--gutter",
        "0",
        "-o",
        arg(&out),
    ]));
    assert_sheets(&out, 10, 320.0, 450.0);
}

#[test]
fn page_list_and_paper() {
    let dir = temp_dir("liste");
    let cover = sample_pdf(
        &dir,
        "umschlag.pdf",
        &SampleSpec {
            pages: 4,
            ..Default::default()
        },
    );
    let body = sample_pdf(
        &dir,
        "inhalt.pdf",
        &SampleSpec {
            pages: 10,
            first_number: 101,
            ..Default::default()
        },
    );
    let out = dir.join("liste.pdf");
    let cover_front = format!("{}:1-2", arg(&cover));
    let body_desc = format!("{}:10-5", arg(&body));
    let body_open = format!("{}:9-", arg(&body));
    let cover_back = format!("{}:3-4", arg(&cover));
    let stdout = ok(&imposematic(&[
        &cover_front,
        &body_desc,
        "leer",
        &body_open,
        &cover_back,
        "--single",
        "--paper",
        "A3",
        "-o",
        arg(&out),
    ]));
    assert!(
        stdout.contains("Originalseiten: 13  (aufgefüllt auf 16)"),
        "{stdout}"
    );
    assert_sheets(&out, 8, 420.0, 297.0);

    let out = dir.join("eigen.pdf");
    ok(&imposematic(&[
        arg(&cover),
        "--single",
        "--paper",
        "320x450",
        "-o",
        arg(&out),
    ]));
    assert_sheets(&out, 2, 320.0, 450.0);
}

#[test]
fn errors_go_to_stderr() {
    let dir = temp_dir("fehler");
    let src = sample_pdf(
        &dir,
        "vier.pdf",
        &SampleSpec {
            pages: 4,
            ..Default::default()
        },
    );
    let missing = dir.join("fehlt.pdf");
    let output = imposematic(&[arg(&missing), "--single"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.starts_with("Fehler: Quelldatei nicht gefunden:"),
        "{stderr}"
    );

    let range = format!("{}:3-9", arg(&src));
    let output = imposematic(&[&range, "--single"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("liegt außerhalb"), "{stderr}");

    let output = imposematic(&[arg(&src), "--signatures", "6"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.trim(),
        "Fehler: Signatur mit 6 Seiten: jede Signatur muss ein Vielfaches von 4 sein."
    );

    let output = imposematic(&[arg(&src), "--signatures", "6", "--lang", "en"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Signature with 6 pages: every signature must be a multiple of 4."),
        "{stderr}"
    );

    let output = imposematic(&["--help"]);
    assert!(ok(&output).contains("--cross-fold"));
}

#[test]
fn project_file_as_input() {
    let dir = temp_dir("projekt");
    std::fs::create_dir_all(dir.join("PDFs")).unwrap();
    let project = dir.join("Festschrift.impo");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../imposematic-core/tests/fixtures/festschrift.impo");
    std::fs::copy(&fixture, &project).unwrap();
    sample_pdf(
        &dir,
        "Umschlag.pdf",
        &SampleSpec {
            pages: 2,
            width_mm: 210.0,
            height_mm: 297.0,
            ..Default::default()
        },
    );
    sample_pdf(
        &dir.join("PDFs"),
        "Inhalt.pdf",
        &SampleSpec {
            pages: 12,
            bleed_mm: 3.0,
            ..Default::default()
        },
    );

    let stdout = ok(&imposematic(&[arg(&project)]));
    assert!(
        stdout.contains("Fertig: Festschrift_imposed.pdf"),
        "{stdout}"
    );
    assert!(
        stdout.contains("Originalseiten: 15  (aufgefüllt auf 16)"),
        "{stdout}"
    );
    assert!(stdout.contains("Signaturen:     [8, 8]"), "{stdout}");
    assert!(
        stdout.contains("Hinweis:") && stdout.contains("seit dem Sichern geändert"),
        "{stdout}"
    );
    assert_sheets(&dir.join("Festschrift_imposed.pdf"), 8, 420.0, 297.0);

    let out = dir.join("eigen.pdf");
    ok(&imposematic(&[
        arg(&project),
        "-o",
        arg(&out),
        "--lang",
        "en",
    ]));
    assert_sheets(&out, 8, 420.0, 297.0);

    let output = imposematic(&[arg(&project), "--single"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("erlaubt sind nur -o"));

    std::fs::remove_file(dir.join("Umschlag.pdf")).unwrap();
    let output = imposematic(&[arg(&project)]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.starts_with("Fehler: Quelldatei nicht gefunden:") && stderr.contains("Umschlag.pdf"),
        "{stderr}"
    );

    let newer = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../imposematic-core/tests/fixtures/neuere-version.impo");
    let output = imposematic(&[arg(&newer), "--lang", "en"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("was saved with a newer version of ImposeMatic (file format 2"),
        "{stderr}"
    );
    let not_json = dir.join("kaputt.impo");
    std::fs::write(&not_json, "%PDF-1.4").unwrap();
    let stderr = String::from_utf8_lossy(&imposematic(&[arg(&not_json)]).stderr).into_owned();
    assert_eq!(
        stderr.trim(),
        "Fehler: „kaputt.impo“ ist kein ImposeMatic-Projekt."
    );
}

fn imposematic_with_profiles(dirs: &[&Path], args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_imposematic"))
        .args(args)
        .env(
            "IMPOSEMATIC_PROFILE_DIRS",
            std::env::join_paths(dirs).unwrap(),
        )
        .output()
        .expect("Programm startet")
}

#[test]
fn installed_profiles() {
    let dir = temp_dir("profile");
    let icc = dir.join("icc");
    let nested = icc.join("Hersteller");
    std::fs::create_dir_all(&nested).unwrap();
    let cmyk = nested.join("testdruck.icc");
    std::fs::write(
        &cmyk,
        sample::icc_profile(b"CMYK", b"prtr", IccDescription::V4("Testdruck CMYK")),
    )
    .unwrap();
    std::fs::write(
        icc.join("srgb.icc"),
        sample::icc_profile(b"RGB ", b"mntr", IccDescription::V2("sRGB")),
    )
    .unwrap();

    let listed = ok(&imposematic_with_profiles(&[&icc], &["--list-profiles"]));
    assert_eq!(
        listed.trim_end(),
        format!("Testdruck CMYK\t{}", cmyk.display())
    );
    let empty = dir.join("leer");
    std::fs::create_dir_all(&empty).unwrap();
    let listed = ok(&imposematic_with_profiles(&[&empty], &["--list-profiles"]));
    assert!(
        listed.starts_with("Keine installierten CMYK-Ausgabeprofile gefunden."),
        "{listed}"
    );

    let src = sample_pdf(
        &dir,
        "vier.pdf",
        &SampleSpec {
            pages: 4,
            ..Default::default()
        },
    );
    let out = dir.join("profil.pdf");
    let stdout = ok(&imposematic_with_profiles(
        &[&icc],
        &[
            arg(&src),
            "--single",
            "--output-profile",
            "testdruck cmyk",
            "-o",
            arg(&out),
        ],
    ));
    assert!(
        stdout.contains("Ausgabeprofil:  Testdruck CMYK"),
        "{stdout}"
    );
    let doc = Document::load(&out).unwrap();
    let intents = doc.catalog().unwrap().get(b"OutputIntents").unwrap();
    let intent = intents.as_array().unwrap()[0].as_dict().unwrap();
    assert_eq!(
        intent
            .get(b"OutputConditionIdentifier")
            .unwrap()
            .as_str()
            .unwrap(),
        b"Custom"
    );
    assert_eq!(
        intent.get(b"OutputCondition").unwrap().as_str().unwrap(),
        b"Testdruck CMYK"
    );
    let profile_id = intent
        .get(b"DestOutputProfile")
        .unwrap()
        .as_reference()
        .unwrap();
    let stream = doc.get_object(profile_id).unwrap().as_stream().unwrap();
    let data = stream
        .decompressed_content()
        .unwrap_or_else(|_| stream.content.clone());
    assert_eq!(data, std::fs::read(&cmyk).unwrap());

    for name in ["sRGB", "Unbekannt"] {
        let output =
            imposematic_with_profiles(&[&icc], &[arg(&src), "--single", "--output-profile", name]);
        assert!(!output.status.success());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("weder eine ICC-Datei noch ein installiertes CMYK-Profil")
                && stderr.contains("--list-profiles"),
            "{stderr}"
        );
    }
}

#[test]
fn different_print_conditions() {
    let dir = temp_dir("druckbedingung");
    let coated = sample_pdf(
        &dir,
        "gestrichen.pdf",
        &SampleSpec {
            pages: 4,
            output_condition: Some("FOGRA39".to_string()),
            ..Default::default()
        },
    );
    let plain = sample_pdf(
        &dir,
        "ohne.pdf",
        &SampleSpec {
            pages: 4,
            ..Default::default()
        },
    );
    let out = dir.join("gemischt.pdf");
    let stdout = ok(&imposematic(&[
        arg(&coated),
        arg(&plain),
        "--single",
        "-o",
        arg(&out),
    ]));
    assert!(
        stdout.contains(
            "Hinweis:        Unterschiedliche Ausgabeprofile: FOGRA39 (gestrichen.pdf) · \
             kein Profil (ohne.pdf). Das Druck-PDF übernimmt das Ausgabeprofil des ersten PDFs, \
             ohne PDF/X-Kennzeichnung."
        ),
        "{stdout}"
    );
    assert!(stdout.contains("Ausgabeprofil:  FOGRA39"), "{stdout}");

    let range = format!("{}:1-2", arg(&coated));
    let stdout = ok(&imposematic(&[
        arg(&coated),
        &range,
        "--single",
        "-o",
        arg(&out),
    ]));
    assert!(!stdout.contains("Unterschiedliche"), "{stdout}");
    let stdout = ok(&imposematic(&[
        arg(&coated),
        arg(&plain),
        "--single",
        "--output-profile",
        "none",
        "-o",
        arg(&out),
    ]));
    assert!(!stdout.contains("Unterschiedliche"), "{stdout}");
}

#[cfg(unix)]
#[test]
fn full_disk_keeps_the_previous_pdf() {
    let dir = temp_dir("volle-platte");
    let source = sample_pdf(
        &dir,
        "a.pdf",
        &SampleSpec {
            pages: 200,
            ..SampleSpec::default()
        },
    );
    let folder = dir.join("ziel");
    std::fs::create_dir_all(&folder).unwrap();
    let output = folder.join("druck.pdf");
    std::fs::write(&output, "das vorige Druck-PDF").unwrap();
    let export = |target: &Path| {
        Command::new("sh")
            .arg("-c")
            .arg("trap '' XFSZ; ulimit -f 32; exec \"$0\" \"$@\"")
            .arg(env!("CARGO_BIN_EXE_imposematic"))
            .args([arg(&source), "--single", "--lang", "de", "-o", arg(target)])
            .output()
            .unwrap()
    };
    let failed = export(&output);
    assert!(!failed.status.success());
    assert!(
        String::from_utf8_lossy(&failed.stderr).contains("kann nicht geschrieben werden"),
        "{}",
        String::from_utf8_lossy(&failed.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(&output).unwrap(),
        "das vorige Druck-PDF"
    );
    assert!(!export(&folder.join("neu.pdf")).status.success());
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn endless_numbers_are_an_error() {
    let dir = temp_dir("ziffern");
    let source = sample_pdf(&dir, "a.pdf", &SampleSpec::default());
    let output = dir.join("druck.pdf");
    for (option, value, message) in [
        ("--signatures", "400000000000", "höchstens 9600 Seiten"),
        ("--nup", "99999999999x2", "--nup: höchstens 50"),
    ] {
        let mut args = vec![arg(&source), option, value, "--lang", "de"];
        if option == "--nup" {
            args.push("--single");
        }
        args.extend(["-o", arg(&output)]);
        let failed = imposematic(&args);
        assert_eq!(failed.status.code(), Some(1), "{option}");
        let text = String::from_utf8_lossy(&failed.stderr).into_owned();
        assert!(text.contains(message), "{option}: {text}");
    }
    assert!(!output.exists());
    let _ = std::fs::remove_dir_all(&dir);
}
