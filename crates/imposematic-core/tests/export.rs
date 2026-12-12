// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::path::{Path, PathBuf};

use imposematic_core::geometry::{Affine, Point};
use imposematic_core::pdf::RenderError;
use imposematic_core::sample::{self, SampleColor, SampleSpec};
use imposematic_core::{
    BindingStyle, BleedMode, Duplex, ExportOptions, FoldScheme, GridConfig, GridMode, ImposeError,
    ImpositionConfig, LayoutError, MM_TO_PT, OutputProfile, PageLink, PaperSize, PreviewGrouping,
    impose, impose_file, impose_pdf,
};
use std::collections::HashMap;

use lopdf::content::Content;
use lopdf::{Dictionary, Document, Object, ObjectId};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("imposematic-tests-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_sample(dir: &Path, name: &str, spec: &SampleSpec) -> PathBuf {
    let path = dir.join(name);
    sample::write(spec, &path).unwrap();
    path
}

fn mm(pt: f64) -> f64 {
    pt / MM_TO_PT
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.05
}

#[derive(Debug, Clone, Copy)]
struct Placement {
    page: usize,
    center: Point,
    rotated: bool,
    scale: f64,
}

#[derive(Debug, Clone, Copy)]
struct Segment {
    from: Point,
    to: Point,
}

#[derive(Default)]
struct Sheet {
    placements: Vec<Placement>,
    segments: Vec<Segment>,
    fills: Vec<(Point, Point)>,
    texts: Vec<String>,
    media_mm: (f64, f64),
    first_cm: Option<Affine>,
}

fn number(o: &Object) -> f64 {
    match o {
        Object::Integer(i) => *i as f64,
        Object::Real(r) => f64::from(*r),
        _ => panic!("Zahl erwartet: {o:?}"),
    }
}

fn to_mm(p: Point) -> Point {
    Point::new(mm(p.x), mm(p.y))
}

fn stream_bytes(doc: &Document, id: ObjectId) -> Vec<u8> {
    let stream = doc.get_object(id).unwrap().as_stream().unwrap();
    stream
        .decompressed_content()
        .unwrap_or_else(|_| stream.content.clone())
}

fn to_unicode(doc: &Document, font: &Dictionary) -> HashMap<u16, String> {
    let id = font.get(b"ToUnicode").unwrap().as_reference().unwrap();
    let cmap = String::from_utf8(stream_bytes(doc, id)).unwrap();
    let mut map = HashMap::new();
    for block in cmap.split("beginbfchar").skip(1) {
        let block = block.split("endbfchar").next().unwrap();
        for line in block.lines().filter(|l| l.starts_with('<')) {
            let hex: Vec<&str> = line
                .split(['<', '>'])
                .filter(|p| !p.trim().is_empty())
                .collect();
            let cid = u16::from_str_radix(hex[0], 16).unwrap();
            let units: Vec<u16> = (0..hex[1].len() / 4)
                .map(|i| u16::from_str_radix(&hex[1][i * 4..i * 4 + 4], 16).unwrap())
                .collect();
            map.insert(cid, String::from_utf16(&units).unwrap());
        }
    }
    map
}

fn page_fonts(doc: &Document, resources: &Dictionary) -> HashMap<Vec<u8>, HashMap<u16, String>> {
    let Ok(fonts) = resources.get(b"Font") else {
        return HashMap::new();
    };
    fonts
        .as_dict()
        .unwrap()
        .iter()
        .map(|(name, font)| {
            let font = doc.get_dictionary(font.as_reference().unwrap()).unwrap();
            assert_eq!(font.get(b"Subtype").unwrap().as_name().unwrap(), b"Type0");
            (name.clone(), to_unicode(doc, font))
        })
        .collect()
}

fn read_sheet(doc: &Document, index: usize, source_trim_center: Point) -> Sheet {
    let page_id = doc.get_pages()[&(index as u32 + 1)];
    let page = doc.get_dictionary(page_id).unwrap();
    let media = page.get(b"MediaBox").unwrap().as_array().unwrap();
    let media_mm = (mm(number(&media[2])), mm(number(&media[3])));
    let resources = page.get(b"Resources").unwrap().as_dict().unwrap();
    let xobjects = resources
        .get(b"XObject")
        .ok()
        .and_then(|o| o.as_dict().ok());
    let contents = page.get(b"Contents").unwrap().as_reference().unwrap();
    let content = Content::decode(&stream_bytes(doc, contents)).unwrap();
    let fonts = page_fonts(doc, resources);
    let mut font: Option<&HashMap<u16, String>> = None;
    let mut text = String::new();

    let mut sheet = Sheet {
        media_mm,
        ..Default::default()
    };
    let mut ctm = Affine::IDENTITY;
    let mut stack = Vec::new();
    let mut start = Point::ZERO;
    for op in &content.operations {
        let n = |i: usize| number(&op.operands[i]);
        match op.operator.as_str() {
            "q" => stack.push(ctm),
            "Q" => ctm = stack.pop().unwrap(),
            "cm" => {
                let m = Affine {
                    a: n(0),
                    b: n(1),
                    c: n(2),
                    d: n(3),
                    e: n(4),
                    f: n(5),
                };
                if sheet.first_cm.is_none() {
                    sheet.first_cm = Some(m);
                }
                ctm = m.then(&ctm);
            }
            "m" => start = ctm.apply(Point::new(n(0), n(1))),
            "l" => {
                let end = ctm.apply(Point::new(n(0), n(1)));
                sheet.segments.push(Segment {
                    from: to_mm(start),
                    to: to_mm(end),
                });
                start = end;
            }
            "re" if op.operands.len() == 4 => {
                let a = ctm.apply(Point::new(n(0), n(1)));
                let b = ctm.apply(Point::new(n(0) + n(2), n(1) + n(3)));
                sheet.fills.push((to_mm(a), to_mm(b)));
            }
            "BT" => text.clear(),
            "Tf" => font = Some(&fonts[op.operands[0].as_name().unwrap()]),
            "Tj" => {
                if let Object::String(bytes, _) = &op.operands[0] {
                    let map = font.expect("Schrift gesetzt");
                    for pair in bytes.chunks(2) {
                        let cid = u16::from_be_bytes([pair[0], pair[1]]);
                        text.push_str(&map[&cid]);
                    }
                }
            }
            "ET" => sheet.texts.push(std::mem::take(&mut text)),
            "Do" => {
                let name = op.operands[0].as_name().unwrap();
                let mut form = xobjects.unwrap().get(name).unwrap().as_reference().unwrap();
                let mut bytes = stream_bytes(doc, form);
                if bytes.starts_with(b"/Page Do") {
                    let wrapper = doc.get_object(form).unwrap().as_stream().unwrap();
                    let resources = wrapper.dict.get(b"Resources").unwrap().as_dict().unwrap();
                    let inner = resources.get(b"XObject").unwrap().as_dict().unwrap();
                    form = inner.get(b"Page").unwrap().as_reference().unwrap();
                    bytes = stream_bytes(doc, form);
                }
                let page = sample::page_of(&bytes).expect("Testseite erkennbar");
                let center = ctm.apply(source_trim_center);
                sheet.placements.push(Placement {
                    page,
                    center: to_mm(center),
                    rotated: ctm.a < 0.0 && ctm.d < 0.0,
                    scale: (ctm.a * ctm.a + ctm.b * ctm.b).sqrt(),
                });
            }
            _ => {}
        }
    }
    sheet
}

fn center_of(spec: &SampleSpec) -> Point {
    let bleed = spec.bleed_mm * MM_TO_PT;
    Point::new(
        bleed + spec.width_mm * MM_TO_PT / 2.0,
        bleed + spec.height_mm * MM_TO_PT / 2.0,
    )
}

fn pages_at(sheet: &Sheet) -> Vec<(usize, f64, f64, bool)> {
    sheet
        .placements
        .iter()
        .map(|p| {
            (
                p.page,
                (p.center.x * 10.0).round() / 10.0,
                (p.center.y * 10.0).round() / 10.0,
                p.rotated,
            )
        })
        .collect()
}

fn zine() -> ImpositionConfig {
    ImpositionConfig {
        single: true,
        thickness_mm: 0.0,
        ..Default::default()
    }
}

fn run(
    links: &[PageLink],
    config: &ImpositionConfig,
    out: &Path,
) -> imposematic_core::ImpositionOutcome {
    impose(links, config, &ExportOptions::default(), Some(out)).unwrap()
}

#[test]
fn test_saddle_zine_pdf() {
    let dir = temp_dir("saddle");
    let spec = SampleSpec::default();
    let src = write_sample(&dir, "zine.pdf", &spec);
    let out = dir.join("zine_out.pdf");
    let outcome = impose_file(&src, &zine(), &ExportOptions::default(), Some(&out)).unwrap();
    assert_eq!(outcome.original_pages, 8);
    assert_eq!(outcome.padded_pages, 8);
    assert_eq!(outcome.signatures, vec![8]);
    assert_eq!(outcome.output_pages, 4);
    assert_eq!(outcome.print_sheets, 2);
    assert!(near(outcome.sheet_size_mm.0, 308.0) && near(outcome.sheet_size_mm.1, 222.0));

    let doc = Document::load(&out).unwrap();
    assert_eq!(doc.get_pages().len(), 4);
    let c = center_of(&spec);
    let expected = [
        [(8, 80.0), (1, 228.0)],
        [(2, 80.0), (7, 228.0)],
        [(6, 80.0), (3, 228.0)],
        [(4, 80.0), (5, 228.0)],
    ];
    for (index, faces) in expected.iter().enumerate() {
        let sheet = read_sheet(&doc, index, c);
        assert!(near(sheet.media_mm.0, 308.0) && near(sheet.media_mm.1, 222.0));
        let got: Vec<(usize, f64)> = sheet
            .placements
            .iter()
            .map(|p| (p.page, (p.center.x * 10.0).round() / 10.0))
            .collect();
        assert_eq!(got, faces.to_vec(), "Bogenseite {}", index + 1);
        assert!(sheet.placements.iter().all(|p| near(p.center.y, 111.0)));
        assert!(
            sheet
                .placements
                .iter()
                .all(|p| !p.rotated && near(p.scale, 1.0))
        );
        assert_eq!(
            sheet.segments.len(),
            10,
            "Marken auf Bogenseite {}",
            index + 1
        );
    }
}

#[test]
fn test_export_unchanged() {
    let dir = temp_dir("unchanged");
    let spec = SampleSpec {
        pages: 4,
        ..Default::default()
    };
    let src = write_sample(&dir, "quelle.pdf", &spec);
    let out = dir.join("unchanged_out.pdf");
    run(&PageLink::all_pages(&src, 4), &zine(), &out);

    let source = Document::load(&src).unwrap();
    let output = Document::load(&out).unwrap();
    let mut source_contents: Vec<Vec<u8>> = source
        .get_pages()
        .values()
        .map(|&id| {
            let page = source.get_dictionary(id).unwrap();
            stream_bytes(
                &source,
                page.get(b"Contents").unwrap().as_reference().unwrap(),
            )
        })
        .collect();
    let mut forms: Vec<Vec<u8>> = output
        .objects
        .values()
        .filter_map(|o| o.as_stream().ok())
        .filter(|s| matches!(s.dict.get(b"Subtype"), Ok(Object::Name(n)) if n == b"Form"))
        .map(|s| s.content.clone())
        .collect();
    source_contents.sort();
    forms.sort();
    assert_eq!(
        forms, source_contents,
        "Inhaltsströme unverändert, je Seite einmal"
    );
    let fonts = output
        .objects
        .values()
        .filter_map(|o| o.as_dict().ok())
        .filter(|d| matches!(d.get(b"BaseFont"), Ok(Object::Name(n)) if n == b"Helvetica-Bold"))
        .count();
    assert_eq!(fonts, 1);
    let pages = output
        .objects
        .values()
        .filter_map(|o| o.as_dict().ok())
        .filter(|d| matches!(d.get(b"Type"), Ok(Object::Name(n)) if n == b"Page"))
        .count();
    assert_eq!(pages, 2);
}

#[test]
fn test_creep_rtl_and_short_edge() {
    let dir = temp_dir("creep");
    let spec = SampleSpec::default();
    let src = write_sample(&dir, "zine.pdf", &spec);
    let links = PageLink::all_pages(&src, 8);
    let c = center_of(&spec);

    let out = dir.join("creep.pdf");
    run(
        &links,
        &ImpositionConfig {
            thickness_mm: 0.5,
            ..zine()
        },
        &out,
    );
    let doc = Document::load(&out).unwrap();
    let outer = read_sheet(&doc, 0, c);
    let inner = read_sheet(&doc, 2, c);
    assert!(near(outer.placements[0].center.x, 80.0));
    assert!(near(inner.placements[0].center.x, 80.5), "links zum Bund");
    assert!(near(inner.placements[1].center.x, 227.5), "rechts zum Bund");

    let out = dir.join("rtl.pdf");
    run(
        &links,
        &ImpositionConfig {
            right_to_left: true,
            ..zine()
        },
        &out,
    );
    let doc = Document::load(&out).unwrap();
    let front = read_sheet(&doc, 0, c);
    assert_eq!(
        front.placements.iter().map(|p| p.page).collect::<Vec<_>>(),
        [1, 8]
    );

    let out = dir.join("short.pdf");
    run(
        &links,
        &ImpositionConfig {
            duplex: Duplex::ShortEdge,
            ..zine()
        },
        &out,
    );
    let doc = Document::load(&out).unwrap();
    let front = read_sheet(&doc, 0, c);
    let back = read_sheet(&doc, 1, c);
    assert!(front.placements.iter().all(|p| !p.rotated));
    assert_eq!(
        pages_at(&back),
        [(2, 228.0, 111.0, true), (7, 80.0, 111.0, true)]
    );
    let first = back.first_cm.unwrap();
    assert!(first.a == -1.0 && first.d == -1.0 && near(mm(first.e), 308.0));
}

#[test]
fn test_bleed_and_paper() {
    let dir = temp_dir("bleed");
    let spec = SampleSpec {
        bleed_mm: 3.0,
        ..Default::default()
    };
    let src = write_sample(&dir, "anschnitt.pdf", &spec);
    let links = PageLink::all_pages(&src, 8);

    let out = dir.join("auto.pdf");
    let outcome = run(&links, &zine(), &out);
    assert!(near(outcome.bleed_mm, 3.0));
    assert!(near(outcome.sheet_size_mm.0, 308.0) && near(outcome.sheet_size_mm.1, 222.0));

    let out = dir.join("nomarks.pdf");
    let outcome = run(&links, &zine().without_marks(), &out);
    assert!(near(outcome.sheet_size_mm.0, 302.0) && near(outcome.sheet_size_mm.1, 216.0));
    let doc = Document::load(&out).unwrap();
    let sheet = read_sheet(&doc, 0, center_of(&spec));
    assert!(sheet.segments.is_empty(), "keine Marken");
    assert!(near(sheet.placements[0].center.x, 77.0));
    assert!(near(sheet.placements[1].center.x, 225.0));

    let out = dir.join("off.pdf");
    let outcome = run(
        &links,
        &ImpositionConfig {
            bleed: BleedMode::Off,
            ..zine().without_marks()
        },
        &out,
    );
    assert!(near(outcome.sheet_size_mm.0, 296.0) && near(outcome.sheet_size_mm.1, 210.0));
    assert!(near(outcome.bleed_mm, 0.0));

    let out = dir.join("a3.pdf");
    let outcome = run(
        &links,
        &ImpositionConfig {
            paper: PaperSize::Format {
                short_mm: 297.0,
                long_mm: 420.0,
            },
            ..zine()
        },
        &out,
    );
    assert!(near(outcome.sheet_size_mm.0, 420.0) && near(outcome.sheet_size_mm.1, 297.0));
    assert!(!outcome.overflows_paper);
    let doc = Document::load(&out).unwrap();
    let sheet = read_sheet(&doc, 0, center_of(&spec));
    assert!(near(sheet.media_mm.0, 420.0));
    assert!(near(sheet.placements[0].center.x, 56.0 + 80.0));
    assert!(near(sheet.placements[0].center.y, 37.5 + 111.0));
}

#[test]
fn test_rotated_and_mixed_sources() {
    let dir = temp_dir("rotated");
    let rotated = SampleSpec {
        pages: 4,
        width_mm: 210.0,
        height_mm: 148.0,
        rotate: 90,
        ..Default::default()
    };
    let src = write_sample(&dir, "gedreht.pdf", &rotated);
    let out = dir.join("gedreht_out.pdf");
    let outcome = run(&PageLink::all_pages(&src, 4), &zine(), &out);
    assert!(near(outcome.sheet_size_mm.0, 308.0) && near(outcome.sheet_size_mm.1, 222.0));
    let doc = Document::load(&out).unwrap();
    let sheet = read_sheet(&doc, 0, center_of(&rotated));
    assert_eq!(
        pages_at(&sheet)
            .iter()
            .map(|p| (p.0, p.1, p.2))
            .collect::<Vec<_>>(),
        [(4, 80.0, 111.0), (1, 228.0, 111.0)]
    );

    let a5 = SampleSpec {
        pages: 3,
        ..Default::default()
    };
    let a4 = SampleSpec {
        pages: 1,
        width_mm: 210.0,
        height_mm: 297.0,
        first_number: 50,
        ..Default::default()
    };
    let a5_path = write_sample(&dir, "a5.pdf", &a5);
    let a4_path = write_sample(&dir, "a4.pdf", &a4);
    let mut links = PageLink::all_pages(&a5_path, 3);
    links.push(PageLink::Page {
        path: a4_path,
        page: 1,
    });
    let out = dir.join("gemischt.pdf");
    let outcome = run(&links, &zine(), &out);
    assert!(near(outcome.sheet_size_mm.0, 308.0), "Referenz bleibt A5");
    let doc = Document::load(&out).unwrap();
    let front = read_sheet(&doc, 0, center_of(&a5));
    assert_eq!(front.placements[0].page, 50);
    assert!((front.placements[0].scale - 148.0 / 210.0).abs() < 1e-3);
}

#[test]
fn test_cross_pdf() {
    let dir = temp_dir("cross");
    let spec = SampleSpec::default();
    let src = write_sample(&dir, "kreuz.pdf", &spec);
    let links = PageLink::all_pages(&src, 8);
    let config = ImpositionConfig {
        single: true,
        bleed: BleedMode::Off,
        crop_marks: false,
        fold_marks: false,
        fold_scheme: FoldScheme::Cross,
        thickness_mm: 0.0,
        ..Default::default()
    };
    let out = dir.join("kreuz_out.pdf");
    let outcome = run(&links, &config, &out);
    assert_eq!(outcome.output_pages, 2);
    assert!(near(outcome.sheet_size_mm.0, 296.0) && near(outcome.sheet_size_mm.1, 420.0));

    let doc = Document::load(&out).unwrap();
    let c = center_of(&spec);
    let front = read_sheet(&doc, 0, c);
    let back = read_sheet(&doc, 1, c);
    assert_eq!(
        pages_at(&front),
        [
            (8, 74.0, 105.0, false),
            (1, 222.0, 105.0, false),
            (5, 74.0, 315.0, true),
            (4, 222.0, 315.0, true)
        ]
    );
    assert_eq!(
        pages_at(&back),
        [
            (2, 74.0, 105.0, false),
            (7, 222.0, 105.0, false),
            (3, 74.0, 315.0, true),
            (6, 222.0, 315.0, true)
        ]
    );

    let out = dir.join("kreuz_bleed.pdf");
    let outcome = run(
        &links,
        &ImpositionConfig {
            bleed: BleedMode::Manual(4.0),
            ..config.clone()
        },
        &out,
    );
    assert!(near(outcome.sheet_size_mm.0, 304.0) && near(outcome.sheet_size_mm.1, 436.0));

    let out = dir.join("kreuz_mark.pdf");
    run(
        &links,
        &ImpositionConfig {
            bleed: BleedMode::Manual(4.0),
            signature_marks: true,
            ..config.clone()
        },
        &out,
    );
    let doc = Document::load(&out).unwrap();
    let front = read_sheet(&doc, 0, c);
    let marks: Vec<_> = front
        .fills
        .iter()
        .filter(|(a, b)| b.y - a.y < 3.0)
        .collect();
    assert_eq!(marks.len(), 1);
    let (a, b) = marks[0];
    assert!(near(a.x, 152.0) && near(b.x, 300.0));
    assert!(near((a.y + b.y) / 2.0, 218.0) && near(b.y - a.y, 2.0));
    let back = read_sheet(&doc, 1, c);
    assert!(
        back.fills.iter().all(|(a, b)| b.y - a.y >= 3.0),
        "Signaturmarke nur vorn"
    );
}

#[test]
fn test_cross_gap_marks() {
    let dir = temp_dir("gap");
    let spec = SampleSpec::default();
    let src = write_sample(&dir, "steg.pdf", &spec);
    let links = PageLink::all_pages(&src, 8);
    let c = center_of(&spec);
    let base = ImpositionConfig {
        single: true,
        bleed: BleedMode::Off,
        fold_marks: false,
        fold_scheme: FoldScheme::Cross,
        ..Default::default()
    };
    let vertical = |sheet: &Sheet, x: f64, from: f64, to: f64| -> Vec<(f64, f64)> {
        sheet
            .segments
            .iter()
            .filter(|s| near(s.from.x, x) && near(s.to.x, x))
            .map(|s| (s.from.y.min(s.to.y), s.from.y.max(s.to.y)))
            .filter(|(lo, hi)| *hi > from && *lo < to)
            .collect()
    };

    let out = dir.join("weit.pdf");
    let outcome = run(
        &links,
        &ImpositionConfig {
            head_gap_mm: Some(20.0),
            ..base.clone()
        },
        &out,
    );
    assert!(near(outcome.sheet_size_mm.0, 308.0) && near(outcome.sheet_size_mm.1, 452.0));
    let doc = Document::load(&out).unwrap();
    let sheet = read_sheet(&doc, 0, c);
    let marks = vertical(&sheet, 6.0, 216.2, 235.8);
    assert_eq!(marks.len(), 2, "zwei getrennte Marken: {marks:?}");
    assert!(marks.iter().all(|(lo, hi)| *lo >= 218.9 && *hi <= 233.1));
    assert!(vertical(&sheet, 6.0, 223.5, 228.5).is_empty(), "Mitte frei");
    let cross = vertical(&sheet, 154.0, 216.2, 235.8);
    assert_eq!(cross.len(), 1, "Falzkreuz");
    assert!(cross[0].0 >= 218.9 && cross[0].1 <= 233.1);

    let out = dir.join("eng.pdf");
    run(
        &links,
        &ImpositionConfig {
            head_gap_mm: Some(8.0),
            ..base.clone()
        },
        &out,
    );
    let doc = Document::load(&out).unwrap();
    let sheet = read_sheet(&doc, 0, c);
    let marks = vertical(&sheet, 6.0, 216.2, 223.8);
    assert_eq!(marks.len(), 1);
    assert!(near(marks[0].0, 219.0) && near(marks[0].1, 221.0));

    let out = dir.join("ohne.pdf");
    run(
        &links,
        &ImpositionConfig {
            head_gap_mm: Some(0.0),
            ..base.clone()
        },
        &out,
    );
    let doc = Document::load(&out).unwrap();
    let sheet = read_sheet(&doc, 0, c);
    assert!(vertical(&sheet, 154.0, 214.5, 217.5).is_empty());

    let out = dir.join("ohne_kreuz.pdf");
    run(
        &links,
        &ImpositionConfig {
            head_gap_mm: Some(20.0),
            fold_cross: false,
            ..base
        },
        &out,
    );
    let doc = Document::load(&out).unwrap();
    let sheet = read_sheet(&doc, 0, c);
    assert!(vertical(&sheet, 154.0, 216.2, 235.8).is_empty());
}

#[test]
fn test_links_pdf() {
    let dir = temp_dir("links");
    let a = SampleSpec {
        pages: 4,
        ..Default::default()
    };
    let b = SampleSpec {
        pages: 4,
        first_number: 101,
        ..Default::default()
    };
    let a_path = write_sample(&dir, "umschlag.pdf", &a);
    let b_path = write_sample(&dir, "inhalt.pdf", &b);
    let page = |path: &Path, page: usize| PageLink::Page {
        path: path.to_path_buf(),
        page,
    };
    let links = vec![
        page(&a_path, 1),
        page(&a_path, 2),
        PageLink::Blank,
        page(&b_path, 4),
        page(&b_path, 3),
    ];
    let out = dir.join("liste.pdf");
    let outcome = run(
        &links,
        &ImpositionConfig {
            page_numbers: true,
            ..zine()
        },
        &out,
    );
    assert_eq!(outcome.original_pages, 5);
    assert_eq!(outcome.padded_pages, 8);
    assert_eq!(outcome.output_pages, 4);
    let doc = Document::load(&out).unwrap();
    let c = center_of(&a);
    let order: Vec<Vec<usize>> = (0..4)
        .map(|i| {
            read_sheet(&doc, i, c)
                .placements
                .iter()
                .map(|p| p.page)
                .collect()
        })
        .collect();
    assert_eq!(order, vec![vec![1], vec![2], vec![], vec![104, 103]]);
    let texts: Vec<String> = (0..4).flat_map(|i| read_sheet(&doc, i, c).texts).collect();
    assert!(texts.contains(&"Erg\u{e4}nzte Leerseite".to_string()));
    assert!(texts.contains(&"3 \u{b7} Leerseite".to_string()));
    assert!(texts.contains(&"1".to_string()) && texts.contains(&"5".to_string()));
    let page = doc.get_dictionary(doc.get_pages()[&1]).unwrap();
    let fonts = page
        .get(b"Resources")
        .unwrap()
        .as_dict()
        .unwrap()
        .get(b"Font")
        .unwrap()
        .as_dict()
        .unwrap();
    assert!(fonts.has(b"F1"));
}

#[test]
fn test_errors() {
    let dir = temp_dir("errors");
    let src = write_sample(
        &dir,
        "vier.pdf",
        &SampleSpec {
            pages: 4,
            ..Default::default()
        },
    );
    let options = ExportOptions::default();
    let out = dir.join("x.pdf");
    assert_eq!(
        impose(&[], &zine(), &options, Some(&out)),
        Err(ImposeError::Layout(LayoutError::EmptyDocument))
    );
    assert_eq!(
        impose(&[PageLink::Blank], &zine(), &options, Some(&out)),
        Err(ImposeError::Render(RenderError::NoLinkedPages))
    );
    assert_eq!(
        impose(
            &[PageLink::Page {
                path: src.clone(),
                page: 9
            }],
            &zine(),
            &options,
            Some(&out)
        ),
        Err(ImposeError::Render(RenderError::MissingPage {
            path: src.clone(),
            page: 9,
            available: 4
        }))
    );
    let links = PageLink::all_pages(&src, 4);
    assert_eq!(
        impose(
            &links,
            &ImpositionConfig {
                signatures: vec![2],
                ..Default::default()
            },
            &options,
            Some(&out)
        ),
        Err(ImposeError::Layout(LayoutError::InvalidSignatureSize(2)))
    );
    assert_eq!(
        impose(
            &links,
            &ImpositionConfig {
                thickness_mm: -1.0,
                ..zine()
            },
            &options,
            Some(&out)
        ),
        Err(ImposeError::Render(RenderError::NegativeThickness))
    );
    let missing = dir.join("gibt-es-nicht.pdf");
    assert_eq!(
        impose_file(&missing, &zine(), &options, Some(&out)),
        Err(ImposeError::Render(RenderError::CannotOpen(missing)))
    );
    assert_eq!(
        ImposeError::Render(RenderError::MissingPage {
            path: src,
            page: 9,
            available: 4
        })
        .to_string(),
        "Seite 9 gibt es in \u{201e}vier.pdf\u{201c} nicht mehr, die Datei hat 4 Seiten."
    );
}

#[test]
fn test_perfect_and_grid_pdf() {
    let dir = temp_dir("grid");
    let spec = SampleSpec {
        pages: 16,
        ..Default::default()
    };
    let src = write_sample(&dir, "buch.pdf", &spec);
    let c = center_of(&spec);

    let links5 = PageLink::all_pages(&src, 5);
    let out = dir.join("klebe.pdf");
    let outcome = run(
        &links5,
        &ImpositionConfig {
            binding: BindingStyle::Perfect,
            ..Default::default()
        },
        &out,
    );
    assert_eq!(outcome.output_pages, 6);
    assert_eq!(outcome.padded_pages, 6);
    assert!(near(outcome.sheet_size_mm.0, 160.0) && near(outcome.sheet_size_mm.1, 222.0));
    let doc = Document::load(&out).unwrap();
    let pages: Vec<Vec<usize>> = (0..6)
        .map(|i| {
            read_sheet(&doc, i, c)
                .placements
                .iter()
                .map(|p| p.page)
                .collect()
        })
        .collect();
    assert_eq!(
        pages,
        vec![vec![1], vec![2], vec![3], vec![4], vec![5], vec![]]
    );
    assert_eq!(read_sheet(&doc, 0, c).segments.len(), 8);

    let out = dir.join("einseitig.pdf");
    let outcome = run(
        &links5,
        &ImpositionConfig {
            binding: BindingStyle::Perfect,
            single_sided: true,
            ..Default::default()
        },
        &out,
    );
    assert_eq!(outcome.output_pages, 5);

    let links = PageLink::all_pages(&src, 16);
    let grid = GridConfig {
        mode: GridMode::CutStack,
        columns: 2,
        rows: 1,
        gutter_x_mm: 5.0,
        gutter_y_mm: 5.0,
        unit_marks: true,
        auto_count: false,
    };
    let out = dir.join("stack.pdf");
    let outcome = run(&links, &ImpositionConfig { grid, ..zine() }, &out);
    assert_eq!(outcome.print_sheets, 2);
    assert_eq!(outcome.output_pages, 4);
    assert!(near(outcome.sheet_size_mm.0, 621.0) && near(outcome.sheet_size_mm.1, 222.0));
    let doc = Document::load(&out).unwrap();
    let front = read_sheet(&doc, 0, c);
    assert_eq!(
        front
            .placements
            .iter()
            .map(|p| (p.page, p.center.x.round()))
            .collect::<Vec<_>>(),
        [(16, 80.0), (1, 228.0), (12, 393.0), (5, 541.0)]
    );
    let back = read_sheet(&doc, 1, c);
    assert_eq!(
        back.placements
            .iter()
            .map(|p| (p.page, p.center.x.round()))
            .collect::<Vec<_>>(),
        [(2, 393.0), (15, 541.0), (6, 80.0), (11, 228.0)]
    );
    assert_eq!(front.segments.len(), 2 * (10 + 8));
}

#[test]
fn test_output_intent() {
    let dir = temp_dir("intent");
    let spec = SampleSpec {
        pages: 4,
        output_condition: Some("FOGRA39".to_string()),
        ..Default::default()
    };
    let src = write_sample(&dir, "fogra.pdf", &spec);
    let links = PageLink::all_pages(&src, 4);
    let out = dir.join("intent.pdf");
    let outcome = run(&links, &zine(), &out);
    assert_eq!(outcome.output_intent.as_deref(), Some("FOGRA39"));
    let doc = Document::load(&out).unwrap();
    let intents = doc.catalog().unwrap().get(b"OutputIntents").unwrap();
    let intent = intents.as_array().unwrap()[0].as_dict().unwrap();
    assert_eq!(
        intent
            .get(b"OutputConditionIdentifier")
            .unwrap()
            .as_str()
            .unwrap(),
        b"FOGRA39"
    );

    let out = dir.join("intent_none.pdf");
    let outcome = impose(
        &links,
        &zine(),
        &ExportOptions {
            output_profile: OutputProfile::None,
            ..Default::default()
        },
        Some(&out),
    )
    .unwrap();
    assert_eq!(outcome.output_intent, None);
    let doc = Document::load(&out).unwrap();
    assert!(doc.catalog().unwrap().get(b"OutputIntents").is_err());
}

fn page_content(doc: &Document, index: usize) -> (String, Dictionary) {
    let page_id = doc.get_pages()[&(index as u32 + 1)];
    let page = doc.get_dictionary(page_id).unwrap();
    let contents = page.get(b"Contents").unwrap().as_reference().unwrap();
    let resources = page.get(b"Resources").unwrap().as_dict().unwrap().clone();
    (
        String::from_utf8(stream_bytes(doc, contents)).unwrap(),
        resources,
    )
}

fn mark_space(doc: &Document, resources: &Dictionary) -> Option<Vec<Object>> {
    let spaces = resources.get(b"ColorSpace").ok()?.as_dict().unwrap();
    let id = spaces.get(b"CSMark").unwrap().as_reference().unwrap();
    Some(doc.get_object(id).unwrap().as_array().unwrap().clone())
}

#[test]
fn test_print_inks() {
    let dir = temp_dir("inks");
    let info = ImpositionConfig {
        info_line: true,
        ..zine()
    };
    let sample = |name: &str, color: SampleColor| {
        let spec = SampleSpec {
            pages: 4,
            color,
            ..Default::default()
        };
        write_sample(&dir, name, &spec)
    };
    let texts_of = |doc: &Document| read_sheet(doc, 0, Point::ZERO).texts;

    let gray = sample("grau.pdf", SampleColor::Gray);
    let out = dir.join("grau_out.pdf");
    run(&PageLink::all_pages(&gray, 4), &info, &out);
    let doc = Document::load(&out).unwrap();
    let (content, resources) = page_content(&doc, 0);
    assert!(content.contains("q\n0 0 0 1 K\n"));
    assert!(content.contains("q\n0 0 0 0.6 k\nBT\n"));
    assert!(mark_space(&doc, &resources).is_none());
    assert!(texts_of(&doc)[0].ends_with(" · Farbauszüge: Schwarz"));

    let cyan = sample("cyan.pdf", SampleColor::Cmyk([1.0, 0.0, 0.0, 0.0]));
    let out = dir.join("cyan_out.pdf");
    run(&PageLink::all_pages(&cyan, 4), &info, &out);
    let doc = Document::load(&out).unwrap();
    let (content, _) = page_content(&doc, 0);
    assert!(content.contains("q\n1 0 0 1 K\n"));
    assert!(texts_of(&doc)[0].ends_with(" · Farbauszüge: Cyan, Schwarz"));

    let spot = sample("gold.pdf", SampleColor::Spot("PANTONE 871 C".to_string()));
    let out = dir.join("gold_out.pdf");
    run(&PageLink::all_pages(&spot, 4), &info, &out);
    let doc = Document::load(&out).unwrap();
    let (content, resources) = page_content(&doc, 0);
    assert!(content.contains("q\n/CSMark CS 1 1 SCN\n"));
    let space = mark_space(&doc, &resources).unwrap();
    assert_eq!(space[0].as_name().unwrap(), b"DeviceN");
    let names: Vec<&[u8]> = space[1]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_name().unwrap())
        .collect();
    assert_eq!(names, [b"Black".as_slice(), b"PANTONE 871 C".as_slice()]);
    assert_eq!(space[2].as_name().unwrap(), b"DeviceCMYK");
    assert!(texts_of(&doc)[0].ends_with(" · Farbauszüge: Schwarz, PANTONE 871 C"));

    let rgb = sample("rgb.pdf", SampleColor::Rgb([1.0, 0.5, 0.0]));
    let out = dir.join("rgb_out.pdf");
    run(&PageLink::all_pages(&rgb, 4), &info, &out);
    let doc = Document::load(&out).unwrap();
    let (content, resources) = page_content(&doc, 0);
    assert!(content.contains("q\n/CSMark CS 1 SCN\n"));
    let space = mark_space(&doc, &resources).unwrap();
    assert_eq!(space[0].as_name().unwrap(), b"Separation");
    assert_eq!(space[1].as_name().unwrap(), b"All");
    assert!(texts_of(&doc)[0].ends_with(" · Farbauszüge: alle"));

    let links = vec![
        PageLink::Page {
            path: cyan.clone(),
            page: 1,
        },
        PageLink::Page {
            path: gray.clone(),
            page: 2,
        },
        PageLink::Page {
            path: gray.clone(),
            page: 3,
        },
        PageLink::Page {
            path: gray,
            page: 4,
        },
    ];
    let out = dir.join("gemischt_out.pdf");
    run(&links, &info, &out);
    let doc = Document::load(&out).unwrap();
    assert!(page_content(&doc, 0).0.contains("q\n1 0 0 1 K\n"));
    assert!(page_content(&doc, 1).0.contains("q\n0 0 0 1 K\n"));
}

#[test]
fn test_japanese_print() {
    let dir = temp_dir("japanese");
    let spec = SampleSpec::default();
    let src = write_sample(&dir, "冊子.pdf", &spec);
    let out = dir.join("ja_out.pdf");
    let config = ImpositionConfig {
        info_line: true,
        page_numbers: true,
        ..zine()
    };
    imposematic_core::i18n::with_language_override(imposematic_core::i18n::Language::Ja, || {
        run(&PageLink::all_pages(&src, 8), &config, &out)
    });
    let doc = Document::load(&out).unwrap();
    let texts = read_sheet(&doc, 0, center_of(&spec)).texts;
    let info = &texts[0];
    assert!(info.starts_with("冊子 · "), "{info}");
    assert!(
        info.contains(" · 印刷用紙 1 / 2 · 表面 · 色版: ブラック"),
        "{info}"
    );
    assert!(texts.contains(&"8".to_string()));

    let (_, resources) = page_content(&doc, 0);
    let fonts = resources.get(b"Font").unwrap().as_dict().unwrap();
    let mut kinds = Vec::new();
    for name in [b"F1".as_slice(), b"F2".as_slice()] {
        let font = doc
            .get_dictionary(fonts.get(name).unwrap().as_reference().unwrap())
            .unwrap();
        let cid = doc
            .get_dictionary(
                font.get(b"DescendantFonts").unwrap().as_array().unwrap()[0]
                    .as_reference()
                    .unwrap(),
            )
            .unwrap();
        let descriptor = doc
            .get_dictionary(cid.get(b"FontDescriptor").unwrap().as_reference().unwrap())
            .unwrap();
        let file = if descriptor.has(b"FontFile2") {
            "FontFile2"
        } else {
            "FontFile3"
        };
        kinds.push((
            String::from_utf8_lossy(cid.get(b"Subtype").unwrap().as_name().unwrap()).into_owned(),
            file,
        ));
    }
    assert_eq!(
        kinds,
        [
            ("CIDFontType2".to_string(), "FontFile2"),
            ("CIDFontType0".to_string(), "FontFile3")
        ]
    );
    let helvetica = doc.objects.values().any(|o| {
        o.as_dict()
            .is_ok_and(|d| matches!(d.get(b"BaseFont"), Ok(Object::Name(n)) if n == b"Helvetica"))
    });
    assert!(!helvetica);
}

#[test]
fn test_pdfx_claim() {
    let dir = temp_dir("pdfx");
    let x4 = |first: usize| SampleSpec {
        pages: 4,
        first_number: first,
        output_condition: Some("FOGRA39".to_string()),
        pdfx: Some("PDF/X-4".to_string()),
        ..Default::default()
    };
    let a = write_sample(&dir, "a.pdf", &x4(1));
    let b = write_sample(&dir, "b.pdf", &x4(11));
    let plain = write_sample(
        &dir,
        "ohne.pdf",
        &SampleSpec {
            pages: 4,
            ..Default::default()
        },
    );
    let both: Vec<PageLink> = PageLink::all_pages(&a, 4)
        .into_iter()
        .chain(PageLink::all_pages(&b, 4))
        .collect();

    let out = dir.join("x4.pdf");
    let outcome = run(&both, &zine(), &out);
    assert_eq!(
        outcome.pdfx.as_ref().map(|c| c.version.as_str()),
        Some("PDF/X-4")
    );
    let doc = Document::load(&out).unwrap();
    let info = doc
        .get_dictionary(doc.trailer.get(b"Info").unwrap().as_reference().unwrap())
        .unwrap();
    assert_eq!(
        info.get(b"GTS_PDFXVersion").unwrap().as_str().unwrap(),
        b"PDF/X-4"
    );
    assert_eq!(info.get(b"Trapped").unwrap().as_name().unwrap(), b"False");
    let metadata = doc
        .catalog()
        .unwrap()
        .get(b"Metadata")
        .unwrap()
        .as_reference()
        .unwrap();
    let xmp = String::from_utf8(stream_bytes(&doc, metadata)).unwrap();
    assert!(xmp.contains("<pdfxid:GTS_PDFXVersion>PDF/X-4</pdfxid:GTS_PDFXVersion>"));
    assert!(xmp.contains("<pdf:Trapped>False</pdf:Trapped>"));
    for (_, page_id) in doc.get_pages() {
        let page = doc.get_dictionary(page_id).unwrap();
        assert_eq!(
            page.get(b"TrimBox").unwrap(),
            page.get(b"MediaBox").unwrap()
        );
    }
    let ids = doc.trailer.get(b"ID").unwrap().as_array().unwrap();
    assert_eq!(ids.len(), 2);
    assert_eq!(ids[0].as_str().unwrap().len(), 16);

    let mixed: Vec<PageLink> = PageLink::all_pages(&a, 4)
        .into_iter()
        .chain(PageLink::all_pages(&plain, 4))
        .collect();
    let out = dir.join("gemischt.pdf");
    let outcome = run(&mixed, &zine(), &out);
    assert_eq!(outcome.pdfx, None);
    let doc = Document::load(&out).unwrap();
    assert!(doc.catalog().unwrap().get(b"Metadata").is_err());
    let page = doc.get_dictionary(doc.get_pages()[&1]).unwrap();
    assert!(page.get(b"TrimBox").is_err());
    assert!(doc.trailer.get(b"ID").is_ok());

    let out = dir.join("ohne_profil.pdf");
    let outcome = impose(
        &both,
        &zine(),
        &ExportOptions {
            output_profile: OutputProfile::None,
            ..Default::default()
        },
        Some(&out),
    )
    .unwrap();
    assert_eq!(outcome.pdfx, None);

    let profile = {
        let data = sample::icc_profile(b"CMYK", b"prtr", sample::IccDescription::V2("Druck"));
        imposematic_core::pdf::IccProfile::from_bytes(data, "Druck").unwrap()
    };
    let export_with = |links: &[PageLink], output_profile: OutputProfile, name: &str| {
        let out = dir.join(format!("{name}.pdf"));
        let outcome = impose(
            links,
            &zine(),
            &ExportOptions {
                output_profile,
                ..Default::default()
            },
            Some(&out),
        )
        .unwrap();
        (outcome, Document::load(&out).unwrap())
    };
    let intent_text = |doc: &Document, key: &[u8]| {
        let intents = doc.catalog().unwrap().get(b"OutputIntents").unwrap();
        let intent = intents.as_array().unwrap()[0].as_dict().unwrap();
        intent.get(key).unwrap().as_str().unwrap().to_vec()
    };
    let chosen = OutputProfile::Profile(profile);
    let (outcome, doc) = export_with(&both, chosen.clone(), "gewaehlt_x4");
    assert_eq!(outcome.output_intent.as_deref(), Some("FOGRA39"));
    assert!(outcome.pdfx.is_some());
    assert_eq!(intent_text(&doc, b"OutputConditionIdentifier"), b"FOGRA39");

    let plain_links = PageLink::all_pages(&plain, 4);
    let (outcome, doc) = export_with(&plain_links, chosen.clone(), "gewaehlt_ohne");
    assert_eq!(outcome.output_intent.as_deref(), Some("Druck"));
    assert_eq!(outcome.pdfx, None);
    assert_eq!(intent_text(&doc, b"OutputConditionIdentifier"), b"Custom");
    assert_eq!(intent_text(&doc, b"OutputCondition"), b"Druck");
    assert_eq!(intent_text(&doc, b"RegistryName"), b"");
    assert_eq!(doc.version, "1.6");

    let v4 = {
        let data = sample::icc_profile(b"CMYK", b"prtr", sample::IccDescription::V4("Druck v4"));
        imposematic_core::pdf::IccProfile::from_bytes(data, "Druck v4").unwrap()
    };
    assert_eq!(v4.minimum_pdf_version(), (1, 7));
    let (_, doc) = export_with(&plain_links, OutputProfile::Profile(v4.clone()), "v4_ohne");
    assert_eq!(doc.version, "1.7");
    let (_, doc) = export_with(&both, OutputProfile::Profile(v4), "v4_x4");
    assert_eq!(doc.version, "1.6");

    let (outcome, _) = export_with(&mixed, chosen.clone(), "gewaehlt_gemischt");
    assert_eq!(outcome.output_intent.as_deref(), Some("FOGRA39"));
    let plain_first: Vec<PageLink> = PageLink::all_pages(&plain, 4)
        .into_iter()
        .chain(PageLink::all_pages(&a, 4))
        .collect();
    let (outcome, doc) = export_with(&plain_first, chosen, "gewaehlt_ohne_zuerst");
    assert_eq!(outcome.output_intent, None);
    assert!(doc.catalog().unwrap().get(b"OutputIntents").is_err());

    let x4_with = |name: &str, condition: &str| {
        write_sample(
            &dir,
            name,
            &SampleSpec {
                output_condition: Some(condition.to_string()),
                ..x4(21)
            },
        )
    };
    let fogra51 = x4_with("c.pdf", "FOGRA51");
    let differing: Vec<PageLink> = PageLink::all_pages(&a, 4)
        .into_iter()
        .chain(PageLink::all_pages(&fogra51, 4))
        .collect();
    let (outcome, doc) = export_with(&differing, OutputProfile::FromFirstPdf, "verschieden");
    assert_eq!(outcome.output_intent.as_deref(), Some("FOGRA39"));
    assert_eq!(outcome.pdfx, None);
    assert!(doc.catalog().unwrap().get(b"Metadata").is_err());

    let lower = x4_with("d.pdf", "fogra39");
    let same: Vec<PageLink> = PageLink::all_pages(&a, 4)
        .into_iter()
        .chain(PageLink::all_pages(&lower, 4))
        .collect();
    let (outcome, _) = export_with(&same, OutputProfile::FromFirstPdf, "gleich");
    assert!(outcome.pdfx.is_some());
}

#[test]
fn test_printed_annotations() {
    let dir = temp_dir("annots");
    let src = write_sample(
        &dir,
        "anmerkung.pdf",
        &SampleSpec {
            pages: 4,
            ..Default::default()
        },
    );
    sample::add_annotations(&src).unwrap();
    let out = dir.join("anmerkung_out.pdf");
    let info = ImpositionConfig {
        info_line: true,
        ..zine()
    };
    run(&PageLink::all_pages(&src, 4), &info, &out);
    let doc = Document::load(&out).unwrap();

    let wrappers: Vec<String> = doc
        .objects
        .values()
        .filter_map(|o| o.as_stream().ok())
        .filter_map(|s| {
            let data = s
                .decompressed_content()
                .unwrap_or_else(|_| s.content.clone());
            let text = String::from_utf8_lossy(&data).into_owned();
            text.starts_with("/Page Do").then_some(text)
        })
        .collect();
    assert_eq!(wrappers.len(), 1, "{wrappers:?}");
    let wrapper = &wrappers[0];
    assert!(
        wrapper.contains("q 2 0 0 2 100 100 cm /A1 Do Q"),
        "{wrapper}"
    );
    assert!(
        wrapper.contains("/OC /OC2 BDC q 1 0 0 1 20 20 cm /A2 Do Q EMC"),
        "{wrapper}"
    );
    assert!(!wrapper.contains("/A3"), "{wrapper}");
    let properties = doc.catalog().unwrap().get(b"OCProperties").unwrap();
    let ocgs = properties
        .as_dict()
        .unwrap()
        .get(b"OCGs")
        .unwrap()
        .as_array()
        .unwrap();
    let names: Vec<String> = ocgs.iter().map(|o| layer_name(&doc, o)).collect();
    assert_eq!(names, ["Formular"]);

    let (content, _) = page_content(&doc, 0);
    assert!(content.contains("q\n0 1 0 1 K\n"), "{content}");
    let texts = read_sheet(&doc, 0, Point::ZERO).texts;
    assert!(
        texts[0].ends_with(" · Farbauszüge: Magenta, Schwarz"),
        "{texts:?}"
    );
}

fn layer_name(doc: &Document, object: &Object) -> String {
    let ocg = doc.get_dictionary(object.as_reference().unwrap()).unwrap();
    assert_eq!(ocg.get(b"Type").unwrap().as_name().unwrap(), b"OCG");
    String::from_utf8(ocg.get(b"Name").unwrap().as_str().unwrap().to_vec()).unwrap()
}

fn order_text(doc: &Document, items: &[Object]) -> String {
    items
        .iter()
        .map(|item| match item {
            Object::Reference(_) => layer_name(doc, item),
            Object::String(bytes, _) => format!("'{}'", String::from_utf8_lossy(bytes)),
            Object::Array(nested) => format!("[{}]", order_text(doc, nested)),
            other => panic!("unerwartet in /Order: {other:?}"),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn test_optional_content() {
    let dir = temp_dir("layers");
    let spec = |first: usize| SampleSpec {
        pages: 4,
        first_number: first,
        layers: true,
        ..Default::default()
    };
    let a = write_sample(&dir, "ebenen.pdf", &spec(1));
    let b = write_sample(&dir, "mehr.pdf", &spec(11));

    let out = dir.join("eine.pdf");
    run(&PageLink::all_pages(&a, 4), &zine(), &out);
    let doc = Document::load(&out).unwrap();
    let properties = doc
        .catalog()
        .unwrap()
        .get(b"OCProperties")
        .unwrap()
        .as_dict()
        .unwrap();
    let ocgs = properties.get(b"OCGs").unwrap().as_array().unwrap();
    let names: Vec<String> = ocgs.iter().map(|o| layer_name(&doc, o)).collect();
    assert_eq!(names, ["Flaeche", "Nummer", "Notiz"]);
    let config = properties.get(b"D").unwrap().as_dict().unwrap();
    assert_eq!(config.get(b"Name").unwrap().as_str().unwrap(), b"ebenen");
    let order = config.get(b"Order").unwrap().as_array().unwrap();
    assert_eq!(order_text(&doc, order), "Flaeche ['Details' Nummer Notiz]");
    let off = config.get(b"OFF").unwrap().as_array().unwrap();
    assert_eq!(order_text(&doc, off), "Notiz");
    let locked = config.get(b"Locked").unwrap().as_array().unwrap();
    assert_eq!(order_text(&doc, locked), "Nummer");
    let form = doc
        .objects
        .values()
        .filter_map(|o| o.as_stream().ok())
        .find(|s| {
            s.dict
                .get(b"Subtype")
                .is_ok_and(|t| t.as_name().unwrap() == b"Form")
        })
        .unwrap();
    let props = form
        .dict
        .get(b"Resources")
        .unwrap()
        .as_reference()
        .map(|id| doc.get_dictionary(id).unwrap().clone())
        .unwrap()
        .get(b"Properties")
        .unwrap()
        .as_dict()
        .unwrap()
        .clone();
    assert_eq!(props.get(b"OC2").unwrap(), off.first().unwrap());

    let both: Vec<PageLink> = PageLink::all_pages(&a, 4)
        .into_iter()
        .chain(PageLink::all_pages(&b, 4))
        .collect();
    let out = dir.join("zwei.pdf");
    run(&both, &zine(), &out);
    let doc = Document::load(&out).unwrap();
    let properties = doc
        .catalog()
        .unwrap()
        .get(b"OCProperties")
        .unwrap()
        .as_dict()
        .unwrap();
    assert_eq!(
        properties.get(b"OCGs").unwrap().as_array().unwrap().len(),
        6
    );
    let config = properties.get(b"D").unwrap().as_dict().unwrap();
    assert_eq!(
        order_text(&doc, config.get(b"Order").unwrap().as_array().unwrap()),
        "['ebenen.pdf' Flaeche ['Details' Nummer Notiz]] \
         ['mehr.pdf' Flaeche ['Details' Nummer Notiz]]"
    );
    assert_eq!(config.get(b"OFF").unwrap().as_array().unwrap().len(), 2);

    let plain = write_sample(&dir, "ohne.pdf", &SampleSpec::default());
    let out = dir.join("ohne_out.pdf");
    run(&PageLink::all_pages(&plain, 8), &zine(), &out);
    let doc = Document::load(&out).unwrap();
    assert!(doc.catalog().unwrap().get(b"OCProperties").is_err());
}

#[test]
fn test_preview_faces() {
    use imposematic_core::i18n::{Language, with_language_override};
    use imposematic_core::layout::Face;

    let dir = temp_dir("preview");
    let spec = SampleSpec {
        pages: 20,
        ..Default::default()
    };
    let src = write_sample(&dir, "buch.pdf", &spec);
    let links = PageLink::all_pages(&src, 20);
    let options = ExportOptions::default();
    let labels = |pdf: &imposematic_core::ImposedPdf| -> Vec<String> {
        pdf.faces.iter().map(|f| f.label.clone()).collect()
    };

    with_language_override(Language::De, || {
        let sewn = ImpositionConfig {
            signatures: vec![8, 8, 4],
            ..Default::default()
        };
        let pdf = impose_pdf(&links, &sewn, &options).unwrap();
        assert_eq!(pdf.grouping, PreviewGrouping::Signature);
        assert_eq!(pdf.groups, 3);
        assert_eq!(pdf.faces.len(), 10);
        assert_eq!(
            Document::load_mem(&pdf.bytes).unwrap().get_pages().len(),
            10
        );
        assert!(near(mm(pdf.sheet_size_pt.0), 308.0) && near(mm(pdf.sheet_size_pt.1), 222.0));
        let groups: Vec<usize> = pdf.faces.iter().map(|f| f.group).collect();
        assert_eq!(groups, [0, 0, 0, 0, 1, 1, 1, 1, 2, 2]);
        assert_eq!(pdf.faces[1].face, Face::Back);
        assert_eq!(
            labels(&pdf)[..3],
            [
                "Druckbogen 1 von 5 · Vorderseite · Signatur 1 · Bogen I von II",
                "Druckbogen 1 von 5 · Rückseite · Signatur 1 · Bogen I von II",
                "Druckbogen 2 von 5 · Vorderseite · Signatur 1 · Bogen II von II",
            ]
        );
        assert_eq!(
            labels(&pdf)[9],
            "Druckbogen 5 von 5 · Rückseite · Signatur 3 · Bogen I von I"
        );
        let out = dir.join("sewn.pdf");
        let outcome = run(&links, &sewn, &out);
        assert_eq!(outcome.output_path, out);
        assert_eq!(pdf.outcome.output_path, dir.join("buch_imposed.pdf"));
        assert_eq!(outcome.output_pages, pdf.outcome.output_pages);
        assert!(!dir.join("buch_imposed.pdf").exists());

        let pdf = impose_pdf(&links, &zine(), &options).unwrap();
        assert_eq!((pdf.grouping, pdf.groups), (PreviewGrouping::Signature, 1));
        assert_eq!(labels(&pdf)[0], "Druckbogen 1 von 5 · Vorderseite");

        let cross = ImpositionConfig {
            signatures: vec![16, 8],
            fold_scheme: FoldScheme::Cross,
            ..Default::default()
        };
        let pdf = impose_pdf(&PageLink::all_pages(&src, 20), &cross, &options).unwrap();
        assert_eq!((pdf.grouping, pdf.groups), (PreviewGrouping::Signature, 2));
        assert_eq!(
            labels(&pdf),
            [
                "Druckbogen 1 von 3 · Vorderseite · Signatur 1 · Bogen I von II",
                "Druckbogen 1 von 3 · Rückseite · Signatur 1 · Bogen I von II",
                "Druckbogen 2 von 3 · Vorderseite · Signatur 1 · Bogen II von II",
                "Druckbogen 2 von 3 · Rückseite · Signatur 1 · Bogen II von II",
                "Druckbogen 3 von 3 · Vorderseite · Signatur 2 · Bogen I von I",
                "Druckbogen 3 von 3 · Rückseite · Signatur 2 · Bogen I von I",
            ]
        );

        let perfect = ImpositionConfig {
            binding: BindingStyle::Perfect,
            single_sided: true,
            ..Default::default()
        };
        let pdf = impose_pdf(&PageLink::all_pages(&src, 3), &perfect, &options).unwrap();
        assert_eq!((pdf.grouping, pdf.groups), (PreviewGrouping::PrintSheet, 3));
        assert_eq!(
            labels(&pdf),
            [
                "Druckbogen 1 von 3",
                "Druckbogen 2 von 3",
                "Druckbogen 3 von 3"
            ]
        );

        let grid = ImpositionConfig {
            signatures: vec![8, 8, 4],
            grid: GridConfig {
                mode: GridMode::CutStack,
                columns: 2,
                rows: 1,
                ..Default::default()
            },
            ..Default::default()
        };
        let pdf = impose_pdf(&links, &grid, &options).unwrap();
        assert_eq!((pdf.grouping, pdf.groups), (PreviewGrouping::PrintSheet, 3));
        assert_eq!(
            labels(&pdf)[..2],
            [
                "Druckbogen 1 von 3 · Vorderseite",
                "Druckbogen 1 von 3 · Rückseite"
            ]
        );
    });
    with_language_override(Language::En, || {
        let pdf = impose_pdf(
            &links,
            &ImpositionConfig {
                signatures: vec![8, 8, 4],
                ..Default::default()
            },
            &options,
        )
        .unwrap();
        assert_eq!(
            pdf.faces[0].label,
            "Press sheet 1 of 5 · Front · Signature 1 · Sheet I of II"
        );
    });
}
