// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, ColorImage, Key, Modifiers, Rect, Role, Sense, TextStyle, TextureHandle,
    TextureOptions, Vec2, WidgetInfo, pos2, vec2,
};
use imposematic_core::i18n::{Language, with_language_override};
use imposematic_core::labels::print_sheet_label;
use imposematic_core::project::FileStamp;
use imposematic_core::{
    ExportOptions, ImposedPdf, ImpositionConfig, MM_TO_PT, PageLink, PreviewGrouping, SheetFace,
    impose_pdf,
};
use pdfium_render::prelude::*;

use crate::drawing::{self, BoxPt, Drawing, Mapping};
use crate::texts as t;
use crate::theme;
use crate::widgets::{self, GroupItem};

fn library_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(dir) = std::env::var_os("PDFIUM_DYNAMIC_LIB_PATH") {
        dirs.push(PathBuf::from(dir));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        dirs.push(dir.to_path_buf());
        dirs.push(dir.join("..").join("Frameworks"));
        dirs.push(dir.join("..").join("lib").join(PACKAGE_LIB_DIR));
        dirs.push(dir.join("..").join("lib"));
    }
    dirs
}

const PACKAGE_LIB_DIR: &str = "imposematic-gnutenberg";

pub fn pdfium() -> Option<&'static Pdfium> {
    static PDFIUM: OnceLock<Option<Pdfium>> = OnceLock::new();
    PDFIUM
        .get_or_init(|| {
            let bindings = library_dirs()
                .iter()
                .find_map(|dir| {
                    Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(dir)).ok()
                })
                .or_else(|| Pdfium::bind_to_system_library().ok())?;
            Some(Pdfium::new(bindings))
        })
        .as_ref()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub links: Vec<PageLink>,
    pub config: ImpositionConfig,
    pub options: ExportOptions,
    pub language: Language,
    pub revision: u64,
    pub drawing: Option<Drawing>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sheets {
    pub faces: Vec<SheetFace>,
    pub grouping: PreviewGrouping,
    pub groups: usize,
    pub size_pt: Vec2,
    pub overflows: bool,
    pub drawing: Option<Drawing>,
}

impl Sheets {
    fn from_pdf(pdf: &ImposedPdf, drawing: Option<Drawing>) -> Sheets {
        Sheets {
            faces: pdf.faces.clone(),
            grouping: pdf.grouping,
            groups: pdf.groups,
            size_pt: Vec2::new(pdf.sheet_size_pt.0 as f32, pdf.sheet_size_pt.1 as f32),
            overflows: pdf.outcome.overflows_paper,
            drawing,
        }
    }

    fn bounds(&self) -> BoxPt {
        let paper = BoxPt::new(
            0.0,
            0.0,
            f64::from(self.size_pt.x),
            f64::from(self.size_pt.y),
        );
        match &self.drawing {
            Some(d) if self.matches_drawing() => d.bounds().union(paper),
            _ => paper,
        }
    }

    fn matches_drawing(&self) -> bool {
        self.drawing.as_ref().is_some_and(|d| {
            (d.metrics.print_w - f64::from(self.size_pt.x)).abs() < 0.5
                && (d.metrics.print_h - f64::from(self.size_pt.y)).abs() < 0.5
        })
    }

    pub fn pages_in_group(&self, group: usize) -> Vec<usize> {
        self.faces
            .iter()
            .enumerate()
            .filter(|(_, face)| face.group == group)
            .map(|(page, _)| page)
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tile {
    pub page: usize,
    pub px_per_pt: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ThumbKey {
    pub path: PathBuf,
    pub page: usize,
    pub stamp: Option<FileStamp>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThumbJob {
    pub key: ThumbKey,
    pub bleed_pt: f32,
    pub height_px: u32,
}

pub struct ThumbImage {
    pub image: ColorImage,
    pub trim_pt: Vec2,
    pub bleed_pt: f32,
}

enum ToWorker {
    Impose(u64, Box<Request>),
    Render(u64, Vec<Tile>),
    Thumbs(Vec<ThumbJob>),
}

pub enum FromWorker {
    Imposed(u64, Sheets),
    Failed(u64, String),
    Rendered(u64, Tile, ColorImage),
    Thumb(ThumbKey, Option<ThumbImage>),
}

pub struct Worker {
    tx: Sender<ToWorker>,
    rx: Receiver<FromWorker>,
}

impl Worker {
    pub fn spawn(repaint: Option<egui::Context>) -> Worker {
        let (tx, jobs) = mpsc::channel();
        let (results, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("vorschau".to_string())
            .spawn(move || run(&jobs, &results, repaint.as_ref()))
            .expect("Thread der Vorschau");
        Worker { tx, rx }
    }

    fn impose(&self, generation: u64, request: Request) {
        let _ = self
            .tx
            .send(ToWorker::Impose(generation, Box::new(request)));
    }

    fn render(&self, generation: u64, tiles: Vec<Tile>) {
        let _ = self.tx.send(ToWorker::Render(generation, tiles));
    }

    fn thumbs(&self, jobs: Vec<ThumbJob>) {
        let _ = self.tx.send(ToWorker::Thumbs(jobs));
    }

    pub fn try_recv(&self) -> Option<FromWorker> {
        self.rx.try_recv().ok()
    }

    #[cfg(test)]
    fn recv_timeout(&self, timeout: Duration) -> Option<FromWorker> {
        self.rx.recv_timeout(timeout).ok()
    }
}

fn run(jobs: &Receiver<ToWorker>, results: &Sender<FromWorker>, repaint: Option<&egui::Context>) {
    let pdfium = pdfium();
    let mut document: Option<(u64, PdfDocument<'static>)> = None;
    let mut queue: VecDeque<Tile> = VecDeque::new();
    let mut thumbs: VecDeque<ThumbJob> = VecDeque::new();
    let mut sources = SourceCache::default();
    loop {
        let mut messages = Vec::new();
        if queue.is_empty() && thumbs.is_empty() {
            match jobs.recv() {
                Ok(message) => messages.push(message),
                Err(_) => return,
            }
        }
        loop {
            match jobs.try_recv() {
                Ok(message) => messages.push(message),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        let last_impose = messages
            .iter()
            .rposition(|m| matches!(m, ToWorker::Impose(..)));
        let mut sent = Vec::new();
        for (index, message) in messages.into_iter().enumerate() {
            match message {
                ToWorker::Impose(generation, request) if Some(index) == last_impose => {
                    queue.clear();
                    let result = with_language_override(request.language, || {
                        impose_pdf(&request.links, &request.config, &request.options)
                    });
                    sent.push(match result {
                        Ok(pdf) => {
                            let sheets = Sheets::from_pdf(&pdf, request.drawing.clone());
                            drop(document.take());
                            document = pdfium
                                .and_then(|p| p.load_pdf_from_byte_vec(pdf.bytes, None).ok())
                                .map(|doc| (generation, doc));
                            FromWorker::Imposed(generation, sheets)
                        }
                        Err(error) => FromWorker::Failed(generation, error.to_string()),
                    });
                }
                ToWorker::Impose(..) => {}
                ToWorker::Render(generation, tiles) => {
                    if document.as_ref().is_some_and(|(g, _)| *g == generation) {
                        queue = tiles.into();
                    }
                }
                ToWorker::Thumbs(jobs) => thumbs = jobs.into(),
            }
        }
        if let Some(tile) = queue.pop_front()
            && let Some((generation, doc)) = &document
            && let Some(image) = render_tile(doc, tile)
        {
            sent.push(FromWorker::Rendered(*generation, tile, image));
        }
        if let Some(job) = thumbs.pop_front()
            && let Some(pdfium) = pdfium
        {
            let image = sources
                .get(pdfium, &job.key)
                .and_then(|doc| render_thumb(doc, &job));
            sent.push(FromWorker::Thumb(job.key, image));
        }
        for result in sent {
            if results.send(result).is_err() {
                return;
            }
            if let Some(ctx) = repaint {
                ctx.request_repaint();
            }
        }
    }
}

fn render_tile(doc: &PdfDocument<'_>, tile: Tile) -> Option<ColorImage> {
    let index = PdfPageIndex::try_from(tile.page).ok()?;
    let page = doc.pages().get(index).ok()?;
    let config = PdfRenderConfig::new()
        .scale_page_by_factor(tile.px_per_pt)
        .render_form_data(false);
    let bitmap = page.render_with_config(&config).ok()?;
    let size = [bitmap.width() as usize, bitmap.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(
        size,
        &bitmap.as_rgba_bytes(),
    ))
}

#[derive(Default)]
struct SourceCache {
    open: Vec<(PathBuf, Option<FileStamp>, PdfDocument<'static>)>,
}

impl SourceCache {
    const LIMIT: usize = 4;

    fn get(&mut self, pdfium: &'static Pdfium, key: &ThumbKey) -> Option<&PdfDocument<'static>> {
        self.open
            .retain(|(path, stamp, _)| path != &key.path || *stamp == key.stamp);
        let index = match self.open.iter().position(|(path, ..)| *path == key.path) {
            Some(index) => index,
            None => {
                let doc = pdfium.load_pdf_from_file(&key.path, None).ok()?;
                if self.open.len() >= Self::LIMIT {
                    self.open.remove(0);
                }
                self.open.push((key.path.clone(), key.stamp, doc));
                self.open.len() - 1
            }
        };
        Some(&self.open[index].2)
    }
}

type PageBox = [f32; 4];

fn page_box(boundary: Result<PdfPageBoundaryBox, PdfiumError>) -> Option<PageBox> {
    let r = boundary.ok()?.bounds;
    Some([
        r.left().value,
        r.bottom().value,
        r.right().value,
        r.top().value,
    ])
}

pub fn region_on_screen(region: PageBox, crop: PageBox, rotation: u16) -> [f32; 4] {
    let [l, b, r, t] = region;
    let [cl, cb, cr, ct] = crop;
    let (x0, y0, x1, y1) = match rotation {
        90 => (b - cb, l - cl, t - cb, r - cl),
        180 => (cr - r, b - cb, cr - l, t - cb),
        270 => (ct - t, cr - r, ct - b, cr - l),
        _ => (l - cl, ct - t, r - cl, ct - b),
    };
    [x0, y0, x1 - x0, y1 - y0]
}

fn render_thumb(doc: &PdfDocument<'_>, job: &ThumbJob) -> Option<ThumbImage> {
    let index = PdfPageIndex::try_from(job.key.page.checked_sub(1)?).ok()?;
    let page = doc.pages().get(index).ok()?;
    let boundaries = page.boundaries();
    let crop = page_box(boundaries.bounding())
        .or_else(|| page_box(boundaries.crop()))
        .or_else(|| page_box(boundaries.media()))?;
    let trim = page_box(boundaries.trim()).unwrap_or(crop);
    let bleed = job.bleed_pt.max(0.0);
    let wanted = [
        trim[0] - bleed,
        trim[1] - bleed,
        trim[2] + bleed,
        trim[3] + bleed,
    ];
    let region = [
        wanted[0].max(crop[0]),
        wanted[1].max(crop[1]),
        wanted[2].min(crop[2]),
        wanted[3].min(crop[3]),
    ];
    let rotation = match page.rotation().unwrap_or(PdfPageRenderRotation::None) {
        PdfPageRenderRotation::None => 0,
        PdfPageRenderRotation::Degrees90 => 90,
        PdfPageRenderRotation::Degrees180 => 180,
        PdfPageRenderRotation::Degrees270 => 270,
    };
    let [x, y, w, h] = region_on_screen(region, crop, rotation);
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let scale = job.height_px.max(1) as f32 / h;
    let config = PdfRenderConfig::new()
        .scale_page_by_factor(scale)
        .render_form_data(false);
    let bitmap = page.render_with_config(&config).ok()?;
    let (bw, bh) = (bitmap.width() as usize, bitmap.height() as usize);
    let rgba = bitmap.as_rgba_bytes();
    let px = |v: f32, limit: usize| ((v * scale).round().max(0.0) as usize).min(limit);
    let (x0, y0) = (px(x, bw), px(y, bh));
    let (x1, y1) = (
        px(x + w, bw).max(x0 + 1).min(bw),
        px(y + h, bh).max(y0 + 1).min(bh),
    );
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let mut pixels = Vec::with_capacity((x1 - x0) * (y1 - y0) * 4);
    for row in y0..y1 {
        pixels.extend_from_slice(&rgba[(row * bw + x0) * 4..(row * bw + x1) * 4]);
    }
    let (tw, th) = (trim[2] - trim[0], trim[3] - trim[1]);
    let trim_pt = if rotation % 180 == 90 {
        Vec2::new(th, tw)
    } else {
        Vec2::new(tw, th)
    };
    Some(ThumbImage {
        image: ColorImage::from_rgba_unmultiplied([x1 - x0, y1 - y0], &pixels),
        trim_pt,
        bleed_pt: ((w - trim_pt.x) / 2.0).min((h - trim_pt.y) / 2.0).max(0.0),
    })
}

pub const MIN_ZOOM: f32 = 0.5;
pub const MAX_ZOOM: f32 = 4.0;
const ZOOM_STEP: f32 = 1.25;
const DEBOUNCE: Duration = Duration::from_millis(200);
const MAX_PIXELS: f32 = 24_000_000.0;
const TEXTURE_BUDGET: usize = 96_000_000;

pub fn zoom_in(zoom: f32) -> f32 {
    (zoom * ZOOM_STEP).min(MAX_ZOOM)
}

pub fn zoom_out(zoom: f32) -> f32 {
    (zoom / ZOOM_STEP).max(MIN_ZOOM)
}

pub fn base_scale(pane_width: f32, width_mm: f32) -> f32 {
    let fit = (pane_width - 2.0 * theme::PREVIEW_SIDE).max(120.0) / width_mm.max(1.0);
    theme::PX_PER_MM.min(fit)
}

pub fn side_by_side(pane_width: f32, face_width: f32) -> bool {
    2.0 * face_width + theme::FACE_GAP + 2.0 * theme::PREVIEW_SIDE <= pane_width
}

pub fn caption_lines(label: &str, fits: impl Fn(&str) -> bool) -> Vec<String> {
    let upper = label.to_uppercase();
    if fits(&upper) {
        return vec![upper];
    }
    let parts: Vec<&str> = upper.split(" · ").collect();
    if parts.len() <= 2 {
        return vec![upper];
    }
    vec![parts[..2].join(" · "), parts[2..].join(" · ")]
}

pub fn raster_scale(px_per_pt: f32, size_pt: Vec2, max_side: usize) -> f32 {
    let stepped = 2f32.powf((px_per_pt.max(0.01).log2() * 4.0).ceil() / 4.0);
    let side = max_side as f32;
    let area = (MAX_PIXELS / (size_pt.x * size_pt.y).max(1.0)).sqrt();
    stepped
        .min(side / size_pt.x.max(1.0))
        .min(side / size_pt.y.max(1.0))
        .min(area)
}

struct Texture {
    handle: TextureHandle,
    tile: Tile,
    generation: u64,
}

impl Texture {
    fn pixels(&self) -> usize {
        let [w, h] = self.handle.size();
        w * h
    }
}

pub struct Preview {
    worker: Worker,
    pdfium: bool,
    generation: u64,
    answered: u64,
    sent: Option<Request>,
    waiting: Option<(Request, Instant)>,
    sheets: Option<Sheets>,
    shown: u64,
    error: Option<String>,
    textures: HashMap<usize, Texture>,
    requested: Vec<Tile>,
    pub zoom: f32,
    pub group: usize,
    thumbs: HashMap<ThumbKey, Thumb>,
    thumbs_failed: HashSet<ThumbKey>,
    thumbs_requested: Vec<ThumbJob>,
}

pub struct Thumb {
    pub texture: TextureHandle,
    pub trim_pt: Vec2,
    pub bleed_pt: f32,
    height_px: u32,
}

pub enum ThumbState<'a> {
    Ready(&'a Thumb),
    Pending,
    Unavailable,
}

impl Preview {
    pub fn new(repaint: Option<egui::Context>) -> Preview {
        Preview {
            worker: Worker::spawn(repaint),
            pdfium: pdfium().is_some(),
            generation: 0,
            answered: 0,
            sent: None,
            waiting: None,
            sheets: None,
            shown: 0,
            error: None,
            textures: HashMap::new(),
            requested: Vec::new(),
            zoom: 1.0,
            group: 0,
            thumbs: HashMap::new(),
            thumbs_failed: HashSet::new(),
            thumbs_requested: Vec::new(),
        }
    }

    pub fn has_pdfium(&self) -> bool {
        self.pdfium
    }

    pub fn clear(&mut self) {
        self.generation += 1;
        self.answered = self.generation;
        self.sent = None;
        self.waiting = None;
        self.sheets = None;
        self.error = None;
        self.textures.clear();
        self.requested.clear();
        self.group = 0;
    }

    pub fn update(&mut self, request: Request, now: Instant) -> Option<Duration> {
        if self.sent.as_ref() == Some(&request) {
            self.waiting = None;
            return None;
        }
        let new_document = self
            .sent
            .as_ref()
            .is_none_or(|sent| first_file(&sent.links) != first_file(&request.links));
        let since = match &self.waiting {
            Some((waiting, since)) if *waiting == request => *since,
            _ => now,
        };
        let rest = DEBOUNCE.saturating_sub(now.duration_since(since));
        if new_document || rest.is_zero() {
            if new_document {
                self.group = 0;
            }
            self.generation += 1;
            self.worker.impose(self.generation, request.clone());
            self.sent = Some(request);
            self.waiting = None;
            None
        } else {
            self.waiting = Some((request, since));
            Some(rest)
        }
    }

    pub fn busy(&self) -> bool {
        self.answered != self.generation || self.waiting.is_some()
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Some(result) = self.worker.try_recv() {
            match result {
                FromWorker::Imposed(generation, sheets) if generation == self.generation => {
                    self.answered = generation;
                    self.shown = generation;
                    self.group = self.group.min(sheets.groups.saturating_sub(1));
                    self.sheets = Some(sheets);
                    self.error = None;
                    self.requested.clear();
                }
                FromWorker::Failed(generation, message) if generation == self.generation => {
                    self.answered = generation;
                    self.error = Some(message);
                }
                FromWorker::Thumb(key, image) => {
                    self.thumbs_requested.retain(|job| job.key != key);
                    match image {
                        Some(thumb) => {
                            let height_px = thumb.image.size[1] as u32;
                            let texture = ctx.load_texture(
                                format!("miniatur-{}-{}", key.path.display(), key.page),
                                thumb.image,
                                TextureOptions::LINEAR,
                            );
                            self.thumbs.insert(
                                key,
                                Thumb {
                                    texture,
                                    trim_pt: thumb.trim_pt,
                                    bleed_pt: thumb.bleed_pt,
                                    height_px,
                                },
                            );
                        }
                        None => {
                            self.thumbs_failed.insert(key);
                        }
                    }
                }
                FromWorker::Rendered(generation, tile, image) if generation == self.shown => {
                    let handle = ctx.load_texture(
                        format!("vorschau-{}", tile.page),
                        image,
                        TextureOptions::LINEAR,
                    );
                    self.textures.insert(
                        tile.page,
                        Texture {
                            handle,
                            tile,
                            generation,
                        },
                    );
                }
                _ => {}
            }
        }
    }

    pub fn thumbnails(&mut self, jobs: &[ThumbJob]) -> Vec<ThumbState<'_>> {
        if !self.pdfium {
            return jobs.iter().map(|_| ThumbState::Unavailable).collect();
        }
        let missing: Vec<ThumbJob> = jobs
            .iter()
            .filter(|job| {
                !self.thumbs_failed.contains(&job.key)
                    && self
                        .thumbs
                        .get(&job.key)
                        .is_none_or(|t| t.height_px + 2 < job.height_px)
            })
            .cloned()
            .collect();
        if missing != self.thumbs_requested {
            self.worker.thumbs(missing.clone());
            self.thumbs_requested = missing;
        }
        const KEEP: usize = 48;
        if self.thumbs.len() > KEEP {
            self.thumbs
                .retain(|key, _| jobs.iter().any(|job| job.key == *key));
        }
        jobs.iter()
            .map(|job| match self.thumbs.get(&job.key) {
                Some(thumb) => ThumbState::Ready(thumb),
                None if self.thumbs_failed.contains(&job.key) => ThumbState::Unavailable,
                None => ThumbState::Pending,
            })
            .collect()
    }

    pub fn groups(&self) -> usize {
        self.sheets.as_ref().map_or(0, |s| s.groups)
    }

    pub fn step_group(&mut self, delta: isize) {
        let groups = self.groups();
        if groups > 0 {
            self.group = self.group.saturating_add_signed(delta).min(groups - 1);
        }
    }

    pub fn handle_keys(&mut self, ctx: &egui::Context) {
        let typing = ctx.egui_wants_keyboard_input();
        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::COMMAND, Key::Plus)
                || i.consume_key(Modifiers::COMMAND, Key::Equals)
            {
                self.zoom = zoom_in(self.zoom);
            }
            if i.consume_key(Modifiers::COMMAND, Key::Minus) {
                self.zoom = zoom_out(self.zoom);
            }
            if i.consume_key(Modifiers::COMMAND, Key::Num0) {
                self.zoom = 1.0;
            }
            if !typing {
                if i.consume_key(Modifiers::NONE, Key::PageDown) {
                    self.step_group(1);
                }
                if i.consume_key(Modifiers::NONE, Key::PageUp) {
                    self.step_group(-1);
                }
            }
        });
    }

    pub fn header(&mut self, ui: &mut egui::Ui) {
        let title = t::sheet_preview();
        let title_font = theme::font(ui, theme::text_style(theme::TITLE));
        let p = theme::palette(ui.visuals());
        let full = ui.max_rect();
        let mut free_right = full.right();
        if let Some(sheets) = self.sheets.clone() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = theme::GROUP_GAP;
                self.paging_group(ui, &sheets);
                self.zoom_group(ui);
                free_right = ui.min_rect().left() - theme::GROUP_GAP;
            });
        }
        let galley = ui
            .painter()
            .layout_no_wrap(title.clone(), title_font, p.text);
        if full.left() + galley.size().x <= free_right {
            let pos = pos2(full.left(), full.center().y - galley.size().y / 2.0);
            ui.painter().galley(pos, galley, p.text);
        }
    }

    fn zoom_group(&mut self, ui: &mut egui::Ui) {
        let responses = widgets::button_group(
            ui,
            "zoom",
            &[
                GroupItem::Symbol {
                    symbol: "−",
                    label: t::zoom_out(),
                    enabled: self.zoom > MIN_ZOOM,
                },
                GroupItem::Text {
                    text: t::percent((self.zoom * 100.0).round() as i64),
                    min_width: 52.0,
                    sense: Sense::click(),
                },
                GroupItem::Symbol {
                    symbol: "+",
                    label: t::zoom_in(),
                    enabled: self.zoom < MAX_ZOOM,
                },
            ],
        );
        if responses[0].clicked() {
            self.zoom = zoom_out(self.zoom);
        }
        if responses[1].double_clicked() {
            self.zoom = 1.0;
        }
        responses[1].clone().on_hover_text(t::reset_zoom());
        if responses[2].clicked() {
            self.zoom = zoom_in(self.zoom);
        }
    }

    fn paging_group(&mut self, ui: &mut egui::Ui, sheets: &Sheets) {
        let groups = sheets.groups.max(1);
        let (label, previous, next) = match sheets.grouping {
            PreviewGrouping::Signature => (
                t::signature_of(self.group + 1, groups),
                t::previous_signature(),
                t::next_signature(),
            ),
            PreviewGrouping::PrintSheet => (
                print_sheet_label(self.group + 1, groups),
                t::previous_print_sheet(),
                t::next_print_sheet(),
            ),
        };
        let responses = widgets::button_group(
            ui,
            "blaettern",
            &[
                GroupItem::Symbol {
                    symbol: "‹",
                    label: previous,
                    enabled: self.group > 0,
                },
                GroupItem::Text {
                    text: label,
                    min_width: 0.0,
                    sense: Sense::hover(),
                },
                GroupItem::Symbol {
                    symbol: "›",
                    label: next,
                    enabled: self.group + 1 < groups,
                },
            ],
        );
        if responses[0].clicked() {
            self.step_group(-1);
        }
        if responses[2].clicked() {
            self.step_group(1);
        }
    }

    pub fn canvas(&mut self, ui: &mut egui::Ui, note: Option<String>) {
        let p = theme::palette(ui.visuals());
        let Some(sheets) = self.sheets.clone() else {
            let (text, color) = match &self.error {
                Some(error) => (error.clone(), p.error),
                None => (t::preview_after_loading(), p.text_on_surface),
            };
            let rect = ui.available_rect_before_wrap();
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                text,
                theme::body_font(),
                color,
            );
            return;
        };
        if ui.ui_contains_pointer() {
            let delta = ui.input(|i| i.zoom_delta());
            if delta != 1.0 {
                self.zoom = (self.zoom * delta).clamp(MIN_ZOOM, MAX_ZOOM);
            }
        }
        let pane = ui.available_size();
        let bounds = sheets.bounds();
        let px_per_mm = base_scale(pane.x, (bounds.w / MM_TO_PT) as f32) * self.zoom;
        let face_size = drawing::size_px(bounds, px_per_mm);
        let paper_scale = px_per_mm / MM_TO_PT as f32;
        let max_side = ui.ctx().input(|i| i.max_texture_side);
        let px_per_pt = raster_scale(
            paper_scale * ui.ctx().pixels_per_point(),
            sheets.size_pt,
            max_side,
        );
        let pages = sheets.pages_in_group(self.group);
        let two = side_by_side(pane.x, face_size.x);
        let rows: Vec<Vec<usize>> = if two {
            let mut rows: Vec<Vec<usize>> = Vec::new();
            for &page in &pages {
                match rows.last_mut() {
                    Some(row)
                        if sheets.faces[row[0]].print_sheet == sheets.faces[page].print_sheet =>
                    {
                        row.push(page)
                    }
                    _ => rows.push(vec![page]),
                }
            }
            rows
        } else {
            pages.iter().map(|&page| vec![page]).collect()
        };
        let row_width = |row: &[usize]| {
            row.len() as f32 * face_size.x + (row.len().saturating_sub(1)) as f32 * theme::FACE_GAP
        };
        let widest = rows.iter().map(|r| row_width(r)).fold(0.0, f32::max);
        let caption_font = theme::font(ui, theme::text_style(theme::SHEET_CAPTION));
        let caption_line = 15.0;
        let caption_job = |text: &str, color: Color32| {
            let mut job = egui::text::LayoutJob::default();
            job.append(
                text,
                0.0,
                egui::TextFormat {
                    font_id: caption_font.clone(),
                    color,
                    extra_letter_spacing: theme::CAPTION_LETTER_SPACING,
                    ..Default::default()
                },
            );
            job
        };
        let captions: Vec<Vec<String>> = sheets
            .faces
            .iter()
            .map(|face| {
                caption_lines(&face.label, |line| {
                    ui.painter()
                        .layout_job(caption_job(line, p.text_on_surface))
                        .size()
                        .x
                        <= face_size.x
                })
            })
            .collect();
        let mut wanted = Vec::new();
        let paper = BoxPt::new(
            0.0,
            0.0,
            f64::from(sheets.size_pt.x),
            f64::from(sheets.size_pt.y),
        );
        let matches_drawing = sheets.matches_drawing();

        egui::ScrollArea::both()
            .id_salt(("vorschau", self.group))
            .auto_shrink(false)
            .show(ui, |ui| {
                let content_width = pane.x.max(widest + 2.0 * theme::PREVIEW_SIDE);
                ui.set_min_width(content_width);
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let mut top = theme::PREVIEW_TOP;
                if let Some(note) = &note {
                    ui.add_space(theme::PREVIEW_TOP / 2.0);
                    ui.horizontal(|ui| {
                        ui.add_space(theme::PREVIEW_SIDE);
                        ui.label(
                            egui::RichText::new(note)
                                .text_style(TextStyle::Small)
                                .color(p.text_on_surface),
                        );
                    });
                    top = theme::PREVIEW_TOP / 2.0;
                }
                ui.add_space(top);
                let mut previous: Option<usize> = None;
                for row in &rows {
                    let sheet = sheets.faces[row[0]].print_sheet;
                    if let Some(previous) = previous {
                        ui.add_space(if previous == sheet {
                            theme::FACE_GAP
                        } else {
                            theme::SHEET_GAP
                        });
                    }
                    previous = Some(sheet);
                    let lines = row.iter().map(|&i| captions[i].len()).max().unwrap_or(1);
                    let caption_height = lines as f32 * caption_line;
                    let (rect, _) = ui.allocate_exact_size(
                        vec2(
                            content_width,
                            caption_height + theme::CAPTION_GAP + face_size.y,
                        ),
                        Sense::hover(),
                    );
                    let mut x = (rect.left() + (content_width - row_width(row)) / 2.0).round();
                    for &page in row {
                        let face = &sheets.faces[page];
                        for (n, line) in captions[page].iter().enumerate() {
                            let galley = ui
                                .painter()
                                .layout_job(caption_job(line, p.text_on_surface));
                            ui.painter().galley(
                                pos2(x, rect.top() + n as f32 * caption_line),
                                galley,
                                p.text_on_surface,
                            );
                        }
                        let face_rect = Rect::from_min_size(
                            pos2(
                                x,
                                (rect.top() + caption_height + theme::CAPTION_GAP).round(),
                            ),
                            face_size,
                        );
                        x += face_size.x + theme::FACE_GAP;
                        let near = ui.clip_rect().expand(ui.clip_rect().height());
                        if !near.intersects(face_rect) {
                            continue;
                        }
                        let id = ui.make_persistent_id(("bogenseite", page));
                        let response = ui.interact(face_rect, id, Sense::hover());
                        response
                            .widget_info(|| WidgetInfo::labeled(Role::Image, true, &face.label));
                        wanted.push(Tile { page, px_per_pt });
                        let map = Mapping {
                            rect: face_rect,
                            bounds,
                        };
                        let geometry = sheets
                            .drawing
                            .as_ref()
                            .filter(|_| matches_drawing)
                            .map(|d| d.face(face.print_sheet, face.face));
                        let paper_rect = map.rect(paper);
                        let painter = ui.painter();
                        match (self.textures.get(&page), &geometry) {
                            (Some(texture), _) => {
                                let tint =
                                    if texture.generation == self.shown && self.error.is_none() {
                                        Color32::WHITE
                                    } else {
                                        Color32::from_white_alpha(140)
                                    };
                                painter.rect_filled(paper_rect, 0.0, theme::sheet::PAPER);
                                painter.image(
                                    texture.handle.id(),
                                    paper_rect,
                                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                    tint,
                                );
                            }
                            (None, Some(geometry)) => {
                                drawing::paint_paper(painter, &map, geometry);
                                drawing::paint_face(painter, &map, geometry);
                            }
                            (None, None) => {
                                painter.rect_filled(paper_rect, 0.0, theme::sheet::PAPER);
                            }
                        }
                        if sheets.overflows
                            && let Some(geometry) = &geometry
                        {
                            drawing::paint_overflow(painter, &map, geometry, p.warn);
                        }
                    }
                }
                ui.add_space(theme::PREVIEW_TOP);
            });
        if let Some(error) = &self.error {
            let rect = ui.min_rect();
            ui.painter().text(
                pos2(rect.left() + theme::PREVIEW_SIDE, rect.top() + 4.0),
                Align2::LEFT_TOP,
                error,
                theme::small_font(),
                p.error,
            );
        }
        self.request_tiles(wanted, &pages);
    }

    fn request_tiles(&mut self, wanted: Vec<Tile>, group_pages: &[usize]) {
        let missing: Vec<Tile> = wanted
            .iter()
            .copied()
            .filter(|tile| {
                !self.textures.get(&tile.page).is_some_and(|texture| {
                    texture.generation == self.shown && texture.tile == *tile
                })
            })
            .collect();
        let pending: Vec<Tile> = self
            .requested
            .iter()
            .copied()
            .filter(|tile| missing.contains(tile))
            .collect();
        if missing != pending {
            self.worker.render(self.shown, missing.clone());
            self.requested = missing;
        }
        self.textures.retain(|page, _| group_pages.contains(page));
        let mut total: usize = self.textures.values().map(Texture::pixels).sum();
        if total > TEXTURE_BUDGET {
            let hidden: Vec<usize> = self
                .textures
                .keys()
                .copied()
                .filter(|page| !wanted.iter().any(|tile| tile.page == *page))
                .collect();
            for page in hidden {
                if total <= TEXTURE_BUDGET {
                    break;
                }
                if let Some(texture) = self.textures.remove(&page) {
                    total -= texture.pixels();
                }
            }
        }
    }
}

fn first_file(links: &[PageLink]) -> Option<&std::path::Path> {
    links.iter().find_map(|link| match link {
        PageLink::Page { path, .. } => Some(path.as_path()),
        PageLink::Blank => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use imposematic_core::sample::{self, SampleSpec};

    #[test]
    fn zoom_and_scale() {
        assert_eq!(zoom_in(1.0), 1.25);
        assert_eq!(zoom_in(3.9), MAX_ZOOM);
        assert_eq!(zoom_out(1.25), 1.0);
        assert_eq!(zoom_out(0.55), MIN_ZOOM);
        assert_eq!(base_scale(856.0, 308.0), theme::PX_PER_MM);
        assert!((base_scale(376.0, 308.0) * 308.0 - 352.0).abs() < 1e-3);
        assert!(side_by_side(856.0, 360.0));
        assert!(!side_by_side(376.0, 352.0));
        let a3 = Vec2::new(1191.0, 842.0);
        assert_eq!(raster_scale(1.0, a3, 8192), 1.0);
        assert!((raster_scale(1.1, a3, 8192) - 2f32.powf(0.25)).abs() < 1e-5);
        assert!(raster_scale(20.0, a3, 8192) * 1191.0 <= 8192.0 + 0.5);
        let big = raster_scale(20.0, a3, 100_000);
        assert!(big * big * 1191.0 * 842.0 <= MAX_PIXELS * 1.001);
    }

    #[test]
    fn captions() {
        let label = "Druckbogen 1 von 5 · Vorderseite · Signatur 1 · Bogen I von II";
        assert_eq!(
            caption_lines(label, |_| true),
            ["DRUCKBOGEN 1 VON 5 · VORDERSEITE · SIGNATUR 1 · BOGEN I VON II"]
        );
        assert_eq!(
            caption_lines(label, |_| false),
            [
                "DRUCKBOGEN 1 VON 5 · VORDERSEITE",
                "SIGNATUR 1 · BOGEN I VON II"
            ]
        );
        assert_eq!(
            caption_lines("印刷用紙 1 / 5 · 表面", |_| false),
            ["印刷用紙 1 / 5 · 表面"]
        );
    }

    fn faces(groups: &[usize]) -> Vec<SheetFace> {
        groups
            .iter()
            .enumerate()
            .map(|(page, &group)| SheetFace {
                print_sheet: page / 2,
                face: imposematic_core::layout::Face::Front,
                group,
                label: String::new(),
            })
            .collect()
    }

    #[test]
    fn groups_and_paging() {
        let sheets = Sheets {
            faces: faces(&[0, 0, 0, 0, 1, 1]),
            grouping: PreviewGrouping::Signature,
            groups: 2,
            size_pt: Vec2::new(100.0, 100.0),
            overflows: false,
            drawing: None,
        };
        assert_eq!(sheets.pages_in_group(0), [0, 1, 2, 3]);
        assert_eq!(sheets.pages_in_group(1), [4, 5]);
        let mut preview = Preview::new(None);
        preview.sheets = Some(sheets);
        preview.step_group(1);
        assert_eq!(preview.group, 1);
        preview.step_group(5);
        assert_eq!(preview.group, 1);
        preview.step_group(-3);
        assert_eq!(preview.group, 0);
    }

    fn request(path: &std::path::Path, pages: usize, thickness_mm: f64) -> Request {
        Request {
            links: PageLink::all_pages(path, pages),
            config: ImpositionConfig {
                single: true,
                thickness_mm,
                ..Default::default()
            },
            options: ExportOptions::default(),
            language: Language::De,
            revision: 0,
            drawing: None,
        }
    }

    #[test]
    fn debounce() {
        let mut preview = Preview::new(None);
        let start = Instant::now();
        let a = request(std::path::Path::new("a.pdf"), 8, 0.0);
        assert_eq!(preview.update(a.clone(), start), None);
        assert_eq!(preview.generation, 1);
        assert_eq!(preview.update(a.clone(), start), None);
        assert_eq!(preview.generation, 1);
        let b = request(std::path::Path::new("a.pdf"), 8, 0.1);
        assert_eq!(preview.update(b.clone(), start), Some(DEBOUNCE));
        let later = start + Duration::from_millis(50);
        assert_eq!(
            preview.update(b.clone(), later),
            Some(DEBOUNCE - Duration::from_millis(50))
        );
        assert_eq!(preview.generation, 1);
        assert!(preview.busy());
        assert_eq!(preview.update(b.clone(), start + DEBOUNCE), None);
        assert_eq!(preview.generation, 2);
        preview.group = 3;
        let c = request(std::path::Path::new("c.pdf"), 8, 0.1);
        assert_eq!(preview.update(c, start + DEBOUNCE), None);
        assert_eq!((preview.generation, preview.group), (3, 0));
        preview.clear();
        assert!(!preview.busy());
    }

    fn required() -> bool {
        std::env::var_os("IMPOSEMATIC_REQUIRE_PDFIUM").is_some_and(|v| !v.is_empty() && v != "0")
    }

    #[test]
    fn worker_renders_print_pdf() {
        if pdfium().is_none() {
            assert!(!required(), "PDFium nicht gefunden");
            eprintln!("PDFium nicht gefunden; Probe der Vorschau übersprungen.");
            return;
        }
        let dir = std::env::temp_dir().join(format!("imposematic-gui-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("zine.pdf");
        sample::write(&SampleSpec::default(), &path).unwrap();

        let worker = Worker::spawn(None);
        let wait = Duration::from_secs(30);
        worker.impose(1, request(&path, 8, 0.0));
        worker.impose(2, request(&path, 8, 0.0));
        let sheets = loop {
            match worker.recv_timeout(wait).expect("Antwort des Threads") {
                FromWorker::Imposed(2, sheets) => break sheets,
                FromWorker::Imposed(1, _) => {}
                FromWorker::Failed(_, message) => panic!("{message}"),
                _ => panic!("unerwartete Antwort"),
            }
        };
        assert_eq!(sheets.groups, 1);
        assert_eq!(sheets.faces.len(), 4);
        assert_eq!(sheets.faces[0].label, "Druckbogen 1 von 2 · Vorderseite");
        assert!((sheets.size_pt.x - 873.07).abs() < 0.5);

        worker.render(
            2,
            vec![Tile {
                page: 0,
                px_per_pt: 0.5,
            }],
        );
        let FromWorker::Rendered(2, tile, image) = worker.recv_timeout(wait).unwrap() else {
            panic!("Rasterbild erwartet");
        };
        assert_eq!(tile.page, 0);
        assert_eq!(image.size[0], (sheets.size_pt.x * 0.5).round() as usize);
        let at = |x: usize, y: usize| image.pixels[y * image.size[0] + x];
        assert_eq!(at(1, 1), Color32::WHITE);
        let gray = at(image.size[0] / 4, image.size[1] / 2);
        assert!(gray.r() < 250, "Seite nicht gerastert: {gray:?}");

        let mut broken = request(&path, 8, 0.0);
        broken.config.single = false;
        broken.config.signatures = vec![4];
        worker.impose(3, broken);
        match worker.recv_timeout(wait).unwrap() {
            FromWorker::Failed(3, message) => assert!(!message.is_empty()),
            _ => panic!("Fehler erwartet"),
        }
        worker.render(
            2,
            vec![Tile {
                page: 1,
                px_per_pt: 0.25,
            }],
        );
        assert!(matches!(
            worker.recv_timeout(wait),
            Some(FromWorker::Rendered(2, Tile { page: 1, .. }, _))
        ));

        let bled = dir.join("anschnitt.pdf");
        sample::write(
            &SampleSpec {
                pages: 2,
                bleed_mm: 3.0,
                ..SampleSpec::default()
            },
            &bled,
        )
        .unwrap();
        let key = ThumbKey {
            path: bled.clone(),
            page: 2,
            stamp: imposematic_core::project::FileStamp::current(&bled),
        };
        let bleed_pt = (3.0 * imposematic_core::MM_TO_PT) as f32;
        worker.thumbs(vec![ThumbJob {
            key: key.clone(),
            bleed_pt,
            height_px: 216,
        }]);
        let FromWorker::Thumb(got, Some(thumb)) = worker.recv_timeout(wait).unwrap() else {
            panic!("Miniatur erwartet");
        };
        assert_eq!(got, key);
        assert_eq!(thumb.image.size[1], 216);
        assert!((thumb.image.size[0] as f32 - 216.0 * 154.0 / 216.0).abs() <= 1.0);
        assert!((thumb.trim_pt.x - 419.5).abs() < 0.5, "{:?}", thumb.trim_pt);
        assert!((thumb.bleed_pt - bleed_pt).abs() < 0.5);
        let gone = ThumbKey { page: 9, ..key };
        worker.thumbs(vec![ThumbJob {
            key: gone.clone(),
            bleed_pt: 0.0,
            height_px: 50,
        }]);
        assert!(matches!(
            worker.recv_timeout(wait),
            Some(FromWorker::Thumb(k, None)) if k == gone
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn thumb_with_inherited_media_box() {
        let Some(pdfium) = pdfium() else {
            assert!(!required(), "PDFium nicht gefunden");
            return;
        };
        let (w, h) = (306.14, 501.73);
        let content = "0 0 0 rg 20 20 100 100 re f";
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            format!("<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 {w} {h}] >>"),
            "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources << >> >>".to_string(),
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ),
        ];
        let mut pdf = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            pdf.extend(format!("{} 0 obj\n{object}\nendobj\n", index + 1).bytes());
        }
        let xref = pdf.len();
        pdf.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
        for offset in offsets {
            pdf.extend(format!("{offset:010} 00000 n \n").bytes());
        }
        pdf.extend(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len() + 1
            )
            .bytes(),
        );
        let dir = std::env::temp_dir().join(format!("imposematic-erbt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("geerbt.pdf");
        std::fs::write(&path, pdf).unwrap();

        let doc = pdfium.load_pdf_from_file(&path, None).unwrap();
        let job = ThumbJob {
            key: ThumbKey {
                path: path.clone(),
                page: 1,
                stamp: None,
            },
            bleed_pt: 0.0,
            height_px: 177,
        };
        let thumb = render_thumb(&doc, &job).expect("Miniatur trotz geerbter MediaBox");
        assert_eq!(thumb.image.size[1], 177);
        assert!((thumb.image.size[0] as f32 - 108.0).abs() <= 1.0);
        assert!((thumb.trim_pt.x - w).abs() < 0.5, "{:?}", thumb.trim_pt);
        drop(doc);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn region_and_rotation() {
        let crop = [0.0, 0.0, 100.0, 200.0];
        let region = [10.0, 20.0, 40.0, 60.0];
        assert_eq!(region_on_screen(region, crop, 0), [10.0, 140.0, 30.0, 40.0]);
        assert_eq!(region_on_screen(region, crop, 90), [20.0, 10.0, 40.0, 30.0]);
        assert_eq!(
            region_on_screen(region, crop, 180),
            [60.0, 20.0, 30.0, 40.0]
        );
        assert_eq!(
            region_on_screen(region, crop, 270),
            [140.0, 60.0, 40.0, 30.0]
        );
        let shifted = [50.0, 50.0, 150.0, 250.0];
        assert_eq!(
            region_on_screen([60.0, 70.0, 90.0, 110.0], shifted, 0),
            [10.0, 140.0, 30.0, 40.0]
        );
    }
}
