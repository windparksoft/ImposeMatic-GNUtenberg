// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use imposematic_core::i18n::{Language, with_language_override};
use imposematic_core::sample::{self, SampleSpec};
use imposematic_core::{
    BleedMode, ExportOptions, FoldScheme, GridConfig, GridMode, ImpositionConfig, MM_TO_PT,
    PageLink, impose,
};
use pdfium_render::prelude::*;

fn required() -> bool {
    std::env::var_os("IMPOSEMATIC_REQUIRE_PDFIUM").is_some_and(|v| !v.is_empty() && v != "0")
}

fn pdfium() -> Option<&'static Pdfium> {
    static PDFIUM: OnceLock<Option<Pdfium>> = OnceLock::new();
    PDFIUM
        .get_or_init(|| {
            let bindings = match std::env::var_os("PDFIUM_DYNAMIC_LIB_PATH") {
                Some(dir) => Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(
                    &PathBuf::from(dir),
                )),
                None => Pdfium::bind_to_system_library(),
            };
            match bindings {
                Ok(bindings) => Some(Pdfium::new(bindings)),
                Err(error) => {
                    assert!(!required(), "PDFium nicht gefunden: {error}");
                    eprintln!("PDFium nicht gefunden ({error}); Pixelproben übersprungen.");
                    None
                }
            }
        })
        .as_ref()
}

struct Raster {
    width: usize,
    height: usize,
    px_per_mm: f64,
    rgba: Vec<u8>,
}

impl Raster {
    fn rgb(&self, x_mm: f64, y_mm: f64) -> [u8; 3] {
        let x = ((x_mm * self.px_per_mm) as usize).min(self.width - 1);
        let y_from_top = self.height as f64 - y_mm * self.px_per_mm;
        let y = (y_from_top.max(0.0) as usize).min(self.height - 1);
        let i = (y * self.width + x) * 4;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2]]
    }

    fn gray(&self, x_mm: f64, y_mm: f64) -> u8 {
        let [r, g, b] = self.rgb(x_mm, y_mm);
        ((u16::from(r) + u16::from(g) + u16::from(b)) / 3) as u8
    }

    fn dark_pixels(&self, x0: f64, y0: f64, x1: f64, y1: f64, limit: u8) -> usize {
        let step = 1.0 / self.px_per_mm;
        let mut count = 0;
        let mut y = y0;
        while y < y1 {
            let mut x = x0;
            while x < x1 {
                if self.gray(x, y) < limit {
                    count += 1;
                }
                x += step;
            }
            y += step;
        }
        count
    }

    fn save_ppm(&self, path: &Path) {
        let mut data = format!("P6\n{} {}\n255\n", self.width, self.height).into_bytes();
        for pixel in self.rgba.chunks(4) {
            data.extend_from_slice(&pixel[..3]);
        }
        std::fs::write(path, data).unwrap();
    }
}

fn render(pdfium: &Pdfium, path: &Path, index: PdfPageIndex, px_per_mm: f64) -> Raster {
    let document = pdfium.load_pdf_from_file(path, None).unwrap();
    let page = document.pages().get(index).unwrap();
    let config = PdfRenderConfig::new().scale_page_by_factor((px_per_mm / MM_TO_PT) as f32);
    let bitmap = page.render_with_config(&config).unwrap();
    let raster = Raster {
        width: bitmap.width() as usize,
        height: bitmap.height() as usize,
        px_per_mm,
        rgba: bitmap.as_rgba_bytes(),
    };
    if let Some(dir) = std::env::var_os("IMPOSEMATIC_RENDER_DIR") {
        let name = format!(
            "{}-{}.ppm",
            path.file_stem().unwrap().to_string_lossy(),
            index + 1
        );
        raster.save_ppm(&Path::new(&dir).join(name));
    }
    raster
}

fn page_text(pdfium: &Pdfium, path: &Path, index: PdfPageIndex) -> String {
    let document = pdfium.load_pdf_from_file(path, None).unwrap();
    let page = document.pages().get(index).unwrap();
    page.text().unwrap().all()
}

fn temp_dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("imposematic-render-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_sample(dir: &Path, name: &str, spec: &SampleSpec) -> PathBuf {
    let path = dir.join(name);
    let spec = SampleSpec {
        foot_band: true,
        ..spec.clone()
    };
    sample::write(&spec, &path).unwrap();
    path
}

fn export(links: &[PageLink], config: &ImpositionConfig, out: &Path) {
    impose(links, config, &ExportOptions::default(), Some(out)).unwrap();
}

fn page_level(spec: &SampleSpec, number: usize) -> f64 {
    let i = (number - spec.first_number) as f64;
    let gray = 0.95 - 0.8 * i / (spec.pages.max(2) as f64 - 1.0);
    gray * 255.0
}

fn page_from_level(spec: &SampleSpec, level: u8) -> Option<usize> {
    let numbers = spec.first_number..spec.first_number + spec.pages;
    let (number, distance) = numbers
        .map(|n| (n, (page_level(spec, n) - f64::from(level)).abs()))
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    (distance <= 4.0).then_some(number)
}

const WHITE: u8 = 250;

fn page_at(raster: &Raster, spec: &SampleSpec, x: f64, y: f64, h: f64) -> (Option<usize>, bool) {
    let low = raster.gray(x, y - 0.4 * h);
    let high = raster.gray(x, y + 0.4 * h);
    if low >= WHITE && high < WHITE {
        (page_from_level(spec, high), true)
    } else if high >= WHITE && low < WHITE {
        (page_from_level(spec, low), false)
    } else {
        (None, false)
    }
}

fn zine() -> ImpositionConfig {
    ImpositionConfig {
        single: true,
        thickness_mm: 0.0,
        ..Default::default()
    }
}

#[test]
fn test_cross_pdf() {
    let dir = temp_dir("cross");
    let spec = SampleSpec::default();
    let src = write_sample(&dir, "kreuz.pdf", &spec);
    let out = dir.join("kreuz_render.pdf");
    export(
        &PageLink::all_pages(&src, 8),
        &ImpositionConfig {
            single: true,
            bleed: BleedMode::Off,
            crop_marks: false,
            fold_marks: false,
            fold_scheme: FoldScheme::Cross,
            thickness_mm: 0.0,
            ..Default::default()
        },
        &out,
    );
    let Some(pdfium) = pdfium() else { return };
    let expected = [
        [(8, true), (1, true), (5, false), (4, false)],
        [(2, true), (7, true), (3, false), (6, false)],
    ];
    let centers = [(74.0, 105.0), (222.0, 105.0), (74.0, 315.0), (222.0, 315.0)];
    for (index, faces) in expected.iter().enumerate() {
        let raster = render(pdfium, &out, index as PdfPageIndex, 2.0);
        assert!(raster.width.abs_diff(592) <= 1 && raster.height.abs_diff(840) <= 1);
        for (&(page, upright), &(x, y)) in faces.iter().zip(&centers) {
            assert_eq!(
                page_at(&raster, &spec, x, y, 210.0),
                (Some(page), upright),
                "Bogenseite {}, Seite {page}",
                index + 1
            );
        }
    }
}

#[test]
fn test_real_bleed() {
    let dir = temp_dir("bleed");
    let spec = SampleSpec {
        bleed_mm: 3.0,
        ..Default::default()
    };
    let src = write_sample(&dir, "anschnitt.pdf", &spec);
    let out = dir.join("anschnitt_render.pdf");
    export(&PageLink::all_pages(&src, 8), &zine(), &out);
    let out_off = dir.join("ohne_anschnitt_render.pdf");
    export(
        &PageLink::all_pages(&src, 8),
        &ImpositionConfig {
            bleed: BleedMode::Off,
            ..zine()
        },
        &out_off,
    );
    let Some(pdfium) = pdfium() else { return };
    let raster = render(pdfium, &out, 0, 4.0);
    let level = |page| page_level(&spec, page);
    let is_page =
        |x: f64, y: f64, page: usize| (f64::from(raster.gray(x, y)) - level(page)).abs() <= 4.0;
    assert!(is_page(4.5, 111.0, 8), "Anschnitt links");
    assert!(raster.gray(1.5, 111.0) >= WHITE, "Bogenrand links");
    assert!(is_page(306.0 - 2.5, 111.0, 1), "Anschnitt rechts");
    assert!(raster.gray(306.5, 111.0) >= WHITE, "Bogenrand rechts");
    assert!(
        is_page(80.0, 4.5, 8) && is_page(80.0, 217.5, 8),
        "Anschnitt Fuß und Kopf"
    );
    assert!(raster.gray(80.0, 1.5) >= WHITE && raster.gray(80.0, 220.5) >= WHITE);
    assert!(
        is_page(152.0, 150.0, 8) && is_page(153.25, 150.0, 8),
        "Bund links"
    );
    assert!(
        is_page(154.75, 150.0, 1) && is_page(156.0, 150.0, 1),
        "Bund rechts"
    );

    let raster = render(pdfium, &out_off, 0, 4.0);
    assert!(raster.gray(5.0, 111.0) >= WHITE, "kein Anschnitt");
    assert!(
        (f64::from(raster.gray(7.0, 111.0)) - level(8)).abs() <= 4.0,
        "Seite beginnt am Endformat"
    );
}

#[test]
fn test_grid_pdf() {
    let dir = temp_dir("grid");
    let spec = SampleSpec {
        pages: 16,
        ..Default::default()
    };
    let src = write_sample(&dir, "stapel.pdf", &spec);
    let out = dir.join("stapel_render.pdf");
    let grid = GridConfig {
        mode: GridMode::CutStack,
        columns: 2,
        rows: 1,
        gutter_x_mm: 5.0,
        gutter_y_mm: 5.0,
        unit_marks: true,
        auto_count: false,
    };
    export(
        &PageLink::all_pages(&src, 16),
        &ImpositionConfig { grid, ..zine() },
        &out,
    );
    let Some(pdfium) = pdfium() else { return };
    let expected = [
        [(16, 80.0), (1, 228.0), (12, 393.0), (5, 541.0)],
        [(6, 80.0), (11, 228.0), (2, 393.0), (15, 541.0)],
    ];
    for (index, cells) in expected.iter().enumerate() {
        let raster = render(pdfium, &out, index as PdfPageIndex, 2.0);
        assert!(raster.width.abs_diff(1242) <= 1, "621 mm breit");
        for &(page, x) in cells {
            assert_eq!(
                page_at(&raster, &spec, x, 111.0, 210.0),
                (Some(page), true),
                "Bogenseite {}, Seite {page}",
                index + 1
            );
        }
        assert!(raster.gray(310.5, 111.0) >= WHITE);
    }
}

#[test]
fn test_embedded_font_render() {
    let dir = temp_dir("font");
    let spec = SampleSpec::default();
    let src = write_sample(&dir, "heft.pdf", &spec);
    let config = ImpositionConfig {
        info_line: true,
        page_numbers: true,
        info_offset_mm: 1.0,
        mark_offset_mm: 6.0,
        ..zine()
    };
    let cases = [
        (
            Language::De,
            "Druckbogen 1 von 2 · Vorderseite · Farbauszüge: Schwarz",
        ),
        (Language::Ja, "印刷用紙 1 / 2 · 表面 · 色版: ブラック"),
    ];
    let out_of = |language: Language| dir.join(format!("heft_{}.pdf", language.code()));
    for (language, _) in cases {
        with_language_override(language, || {
            export(&PageLink::all_pages(&src, 8), &config, &out_of(language))
        });
    }
    let Some(pdfium) = pdfium() else { return };
    for (language, expected) in cases {
        let out = out_of(language);
        let compact = |t: &str| t.split_whitespace().collect::<String>();
        let text = compact(&page_text(pdfium, &out, 0));
        assert!(text.contains(&compact(expected)), "{language:?}: {text:?}");
        assert!(text.contains("heft·"), "{text:?}");
        let raster = render(pdfium, &out, 0, 8.0);
        let ink = raster.dark_pixels(9.0, 5.5, 140.0, 8.2, 200);
        assert!(ink > 300, "{language:?}: nur {ink} Pixel Text");
    }
}

#[test]
fn test_layers_render() {
    let dir = temp_dir("layers");
    let spec = SampleSpec {
        pages: 4,
        layers: true,
        ..Default::default()
    };
    let src = write_sample(&dir, "ebenen.pdf", &spec);
    let out = dir.join("ebenen_render.pdf");
    export(&PageLink::all_pages(&src, 4), &zine(), &out);
    let Some(pdfium) = pdfium() else { return };
    let raster = render(pdfium, &out, 0, 4.0);
    let level = page_level(&spec, 4);
    assert!(
        (f64::from(raster.gray(9.5, 212.5)) - level).abs() <= 4.0,
        "Notiz ausgeblendet"
    );
    assert_eq!(page_at(&raster, &spec, 80.0, 111.0, 210.0), (Some(4), true));
    assert_eq!(
        page_at(&raster, &spec, 228.0, 111.0, 210.0),
        (Some(1), true)
    );
}

#[test]
fn test_annotations_render() {
    let dir = temp_dir("annots");
    let spec = SampleSpec {
        pages: 4,
        ..Default::default()
    };
    let src = write_sample(&dir, "anmerkung.pdf", &spec);
    sample::add_annotations(&src).unwrap();
    let out = dir.join("anmerkung_render.pdf");
    export(&PageLink::all_pages(&src, 4), &zine(), &out);
    let Some(pdfium) = pdfium() else { return };
    let raster = render(pdfium, &out, 0, 2.0);
    let count = |test: fn([u8; 3]) -> bool| {
        raster
            .rgba
            .chunks(4)
            .filter(|p| test([p[0], p[1], p[2]]))
            .count()
    };
    let magenta = count(|[r, g, b]| r > 180 && g < 90 && b > 90);
    let cyan = count(|[r, g, b]| r < 90 && g > 120 && b > 180);
    let yellow = count(|[r, g, b]| r > 180 && g > 180 && b < 90);
    assert!(magenta > 2000, "Stempel: {magenta} Pixel");
    assert_eq!((cyan, yellow), (0, 0));
}
