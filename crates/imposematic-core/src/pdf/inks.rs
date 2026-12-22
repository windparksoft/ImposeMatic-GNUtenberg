// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::collections::{BTreeSet, HashMap, HashSet};
use std::num::NonZero;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use lopdf::content::Content;
use lopdf::{Dictionary, Document, Object, ObjectId};

use super::copy::content_streams;
use super::source::SourceDocument;
use crate::i18n::texts;

const MAX_DECODED: usize = 256 * 1024 * 1024;
const MAX_DEPTH: usize = 32;

pub(crate) const PROCESS_NAMES: [&[u8]; 4] = [b"Cyan", b"Magenta", b"Yellow", b"Black"];

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Inks {
    pub process: [bool; 4],
    pub spots: BTreeSet<Vec<u8>>,
    pub registration: bool,
}

impl Inks {
    fn black() -> Inks {
        Inks {
            process: [false, false, false, true],
            ..Default::default()
        }
    }

    fn registration() -> Inks {
        Inks {
            registration: true,
            ..Default::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        !self.registration && self.spots.is_empty() && !self.process.contains(&true)
    }

    pub fn add(&mut self, other: &Inks) {
        for (mine, theirs) in self.process.iter_mut().zip(other.process) {
            *mine |= theirs;
        }
        self.spots.extend(other.spots.iter().cloned());
        self.registration |= other.registration;
    }

    fn add_colorant(&mut self, colorant: &Colorant) {
        match colorant {
            Colorant::Process(i) => self.process[*i] = true,
            Colorant::Spot(name) => {
                self.spots.insert(name.clone());
            }
            Colorant::All => self.registration = true,
            Colorant::None => {}
        }
    }

    pub(crate) fn mark_color(&self) -> MarkColor {
        if self.registration {
            return MarkColor::Registration;
        }
        if self.spots.is_empty() {
            if self.process.contains(&true) {
                return MarkColor::Process(self.process);
            }
            return MarkColor::Process([false, false, false, true]);
        }
        let mut names: Vec<Vec<u8>> = PROCESS_NAMES
            .iter()
            .zip(self.process)
            .filter(|(_, used)| *used)
            .map(|(name, _)| name.to_vec())
            .collect();
        names.extend(self.spots.iter().cloned());
        MarkColor::Colorants(names)
    }

    pub(crate) fn separations_text(&self) -> String {
        if self.registration {
            return texts::separations_all();
        }
        let mut names: Vec<String> = (0..4)
            .filter(|&i| self.process[i])
            .map(texts::process_color)
            .collect();
        names.extend(self.spots.iter().map(|n| spot_name(n)));
        if names.is_empty() {
            names.push(texts::process_color(3));
        }
        texts::separations(&texts::list(&names))
    }
}

pub(crate) fn spot_name(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum MarkColor {
    Process([bool; 4]),
    Colorants(Vec<Vec<u8>>),
    Registration,
}

impl MarkColor {
    pub(crate) fn needs_space(&self) -> bool {
        !matches!(self, MarkColor::Process(_))
    }

    pub(crate) fn operator(&self, tint: f64, stroke: bool, space: &str) -> String {
        let tint = super::painter::num(tint.clamp(0.0, 1.0));
        let zero = "0".to_string();
        match self {
            MarkColor::Process(channels) => {
                let values: Vec<&str> = channels
                    .iter()
                    .map(|&on| if on { tint.as_str() } else { zero.as_str() })
                    .collect();
                format!("{} {}", values.join(" "), if stroke { "K" } else { "k" })
            }
            MarkColor::Colorants(names) => {
                let values = vec![tint.as_str(); names.len()].join(" ");
                if stroke {
                    format!("/{space} CS {values} SCN")
                } else {
                    format!("/{space} cs {values} scn")
                }
            }
            MarkColor::Registration => {
                if stroke {
                    format!("/{space} CS {tint} SCN")
                } else {
                    format!("/{space} cs {tint} scn")
                }
            }
        }
    }

    pub(crate) fn space_object(&self, target: &mut Document) -> Option<Object> {
        let exponential = |c1: [i64; 4]| {
            let mut function = Dictionary::new();
            function.set("FunctionType", Object::Integer(2));
            function.set(
                "Domain",
                Object::Array(vec![Object::Integer(0), Object::Integer(1)]),
            );
            function.set("C0", Object::Array(vec![Object::Integer(0); 4]));
            function.set(
                "C1",
                Object::Array(c1.into_iter().map(Object::Integer).collect()),
            );
            function.set("N", Object::Integer(1));
            Object::Dictionary(function)
        };
        let cmyk = || Object::Name(b"DeviceCMYK".to_vec());
        match self {
            MarkColor::Process(_) => None,
            MarkColor::Registration => Some(Object::Array(vec![
                Object::Name(b"Separation".to_vec()),
                Object::Name(b"All".to_vec()),
                cmyk(),
                exponential([1, 1, 1, 1]),
            ])),
            MarkColor::Colorants(names) if names.len() == 1 => {
                let name = &names[0];
                let mut c1 = [0, 0, 0, 1];
                if let Some(i) = PROCESS_NAMES.iter().position(|p| *p == name.as_slice()) {
                    c1 = [0; 4];
                    c1[i] = 1;
                }
                Some(Object::Array(vec![
                    Object::Name(b"Separation".to_vec()),
                    Object::Name(name.clone()),
                    cmyk(),
                    exponential(c1),
                ]))
            }
            MarkColor::Colorants(names) => {
                let n = names.len();
                let mut dict = Dictionary::new();
                dict.set("FunctionType", Object::Integer(4));
                let unit = |count: usize| {
                    Object::Array(
                        (0..count)
                            .flat_map(|_| [Object::Integer(0), Object::Integer(1)])
                            .collect(),
                    )
                };
                dict.set("Domain", unit(n));
                dict.set("Range", unit(4));
                let program = tint_transform(names);
                let function = target.add_object(lopdf::Stream::new(dict, program.into_bytes()));
                Some(Object::Array(vec![
                    Object::Name(b"DeviceN".to_vec()),
                    Object::Array(names.iter().map(|n| Object::Name(n.clone())).collect()),
                    cmyk(),
                    Object::Reference(function),
                ]))
            }
        }
    }
}

fn tint_transform(names: &[Vec<u8>]) -> String {
    let n = names.len();
    let mut program = String::from("{");
    for channel in 0..4 {
        let sources: Vec<usize> = (0..n)
            .filter(|&i| {
                let process = PROCESS_NAMES.iter().position(|p| *p == names[i].as_slice());
                process == Some(channel) || (process.is_none() && channel == 3)
            })
            .collect();
        if sources.is_empty() {
            program.push_str(" 0");
            continue;
        }
        for (k, &i) in sources.iter().enumerate() {
            let depth = n - 1 - i + channel + usize::from(k > 0);
            program.push_str(&format!(" {depth} index"));
            if k > 0 {
                program.push_str(" max");
            }
        }
    }
    program.push_str(&format!(" {} 4 roll", n + 4));
    for _ in 0..n {
        program.push_str(" pop");
    }
    program.push_str(" }");
    program
}

#[derive(Debug, Clone, PartialEq)]
enum Colorant {
    Process(usize),
    Spot(Vec<u8>),
    All,
    None,
}

fn colorant(name: &[u8]) -> Colorant {
    match name {
        b"All" => Colorant::All,
        b"None" => Colorant::None,
        _ => match PROCESS_NAMES.iter().position(|p| *p == name) {
            Some(i) => Colorant::Process(i),
            None => Colorant::Spot(name.to_vec()),
        },
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Space {
    Gray,
    Rgb,
    Cmyk,
    Unknown,
    Separation(Colorant),
    DeviceN(Vec<Colorant>),
    Indexed { base: Box<Space>, table: Vec<u8> },
    Pattern(Option<Box<Space>>),
    Inherited,
}

impl Space {
    fn components(&self) -> usize {
        match self {
            Space::Gray | Space::Separation(_) | Space::Indexed { .. } => 1,
            Space::Rgb => 3,
            Space::Cmyk => 4,
            Space::DeviceN(c) => c.len(),
            Space::Unknown | Space::Pattern(_) | Space::Inherited => 0,
        }
    }

    fn initial_inks(&self) -> Inks {
        match self {
            Space::Gray => self.inks(&[0.0]),
            Space::Rgb => self.inks(&[0.0, 0.0, 0.0]),
            Space::Cmyk => self.inks(&[0.0, 0.0, 0.0, 1.0]),
            Space::Separation(_) => self.inks(&[1.0]),
            Space::DeviceN(c) => self.inks(&vec![1.0; c.len()]),
            Space::Indexed { .. } => self.inks(&[0.0]),
            Space::Pattern(_) => Inks::default(),
            Space::Unknown | Space::Inherited => Inks::registration(),
        }
    }

    fn inks(&self, values: &[f64]) -> Inks {
        let mut inks = Inks::default();
        let value = |i: usize| values.get(i).copied().unwrap_or(0.0);
        match self {
            Space::Gray => inks.process[3] = value(0) < 1.0,
            Space::Rgb => {
                if (0..3).any(|i| value(i) < 1.0) {
                    inks.registration = true;
                }
            }
            Space::Cmyk => {
                for (i, channel) in inks.process.iter_mut().enumerate() {
                    *channel = value(i) > 0.0;
                }
            }
            Space::Separation(c) => {
                if value(0) > 0.0 {
                    inks.add_colorant(c);
                }
            }
            Space::DeviceN(colorants) => {
                for (i, c) in colorants.iter().enumerate() {
                    if value(i) > 0.0 {
                        inks.add_colorant(c);
                    }
                }
            }
            Space::Indexed { base, table } => {
                let n = base.components().max(1);
                let index = value(0).max(0.0) as usize;
                match table.get(index * n..index * n + n) {
                    Some(entry) => {
                        let decoded: Vec<f64> =
                            entry.iter().map(|&b| f64::from(b) / 255.0).collect();
                        inks = base.inks(&decoded);
                    }
                    None => inks.registration = true,
                }
            }
            Space::Unknown | Space::Pattern(_) | Space::Inherited => inks.registration = true,
        }
        inks
    }

    fn all_inks(&self) -> Inks {
        match self {
            Space::Gray => Inks::black(),
            Space::Cmyk => Inks {
                process: [true; 4],
                ..Default::default()
            },
            Space::Separation(c) => {
                let mut inks = Inks::default();
                inks.add_colorant(c);
                inks
            }
            Space::DeviceN(colorants) => {
                let mut inks = Inks::default();
                for c in colorants {
                    inks.add_colorant(c);
                }
                inks
            }
            Space::Indexed { base, table } => {
                let n = base.components().max(1);
                let mut inks = Inks::default();
                for entry in table.chunks(n) {
                    let decoded: Vec<f64> = entry.iter().map(|&b| f64::from(b) / 255.0).collect();
                    inks.add(&base.inks(&decoded));
                }
                inks
            }
            Space::Rgb | Space::Unknown | Space::Pattern(_) | Space::Inherited => {
                Inks::registration()
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Paint {
    Inherited,
    Known(Inks),
}

#[derive(Debug, Clone)]
struct GraphicsState {
    fill_space: Space,
    stroke_space: Space,
    fill: Paint,
    stroke: Paint,
    text_mode: i64,
    font: Option<Vec<u8>>,
}

impl GraphicsState {
    fn inherited() -> Self {
        GraphicsState {
            fill_space: Space::Inherited,
            stroke_space: Space::Inherited,
            fill: Paint::Inherited,
            stroke: Paint::Inherited,
            text_mode: 0,
            font: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Scan {
    inks: Inks,
    inherits_fill: bool,
    inherits_stroke: bool,
}

impl Scan {
    fn paint(&mut self, paint: &Paint, stroke: bool) {
        match paint {
            Paint::Known(inks) => self.inks.add(inks),
            Paint::Inherited if stroke => self.inherits_stroke = true,
            Paint::Inherited => self.inherits_fill = true,
        }
    }

    fn nest(&mut self, inner: &Scan, state: &GraphicsState) {
        self.inks.add(&inner.inks);
        if inner.inherits_fill {
            self.paint(&state.fill, false);
        }
        if inner.inherits_stroke {
            self.paint(&state.stroke, true);
        }
    }
}

const MAX_WORKERS: usize = 8;

pub(crate) fn scan_pages(
    docs: &[SourceDocument],
    pages: impl Iterator<Item = (usize, usize)>,
) -> HashMap<(usize, usize), Inks> {
    let pages: Vec<(usize, usize)> = pages.collect::<BTreeSet<_>>().into_iter().collect();
    let cores = thread::available_parallelism().map_or(1, NonZero::get);
    let workers = cores.min(MAX_WORKERS).min(pages.len());
    let next = AtomicUsize::new(0);
    let work = || {
        let mut scanners: HashMap<usize, InkScanner> = HashMap::new();
        let mut found = Vec::new();
        while let Some(&(doc, page)) = pages.get(next.fetch_add(1, Ordering::Relaxed)) {
            let scanner = scanners.entry(doc).or_default();
            found.push(((doc, page), scanner.page_inks(&docs[doc], page)));
        }
        found
    };
    thread::scope(|scope| {
        let others: Vec<_> = (1..workers).map(|_| scope.spawn(work)).collect();
        let mut inks: HashMap<_, _> = work().into_iter().collect();
        for other in others {
            match other.join() {
                Ok(found) => inks.extend(found),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
        inks
    })
}

#[derive(Default)]
struct InkScanner {
    streams: HashMap<(ObjectId, Option<*const Dictionary>), Scan>,
    active: HashSet<ObjectId>,
}

impl InkScanner {
    fn page_inks(&mut self, source: &SourceDocument, number: usize) -> Inks {
        let doc = &source.doc;
        match source.page_dict(number) {
            None => Inks::registration(),
            Some(page) => {
                let resources = source
                    .inherited(number, b"Resources")
                    .and_then(|r| dict_of(doc, r));
                let content = match content_streams(doc, page) {
                    Ok(streams) => {
                        let mut data = Vec::new();
                        let mut readable = true;
                        for stream in streams {
                            match stream.decompressed_content_with_limit(MAX_DECODED) {
                                Ok(bytes) => data.extend_from_slice(&bytes),
                                Err(_) if !stream.dict.has(b"Filter") => {
                                    data.extend_from_slice(&stream.content)
                                }
                                Err(_) => readable = false,
                            }
                            data.push(b'\n');
                        }
                        readable.then_some(data)
                    }
                    Err(_) => None,
                };
                match content {
                    None => Inks::registration(),
                    Some(data) => {
                        let scan = self.scan(doc, &data, resources, 0);
                        let mut inks = scan.inks;
                        if scan.inherits_fill || scan.inherits_stroke {
                            inks.add(&Inks::black());
                        }
                        for annotation in source.printed_annotations(number) {
                            let own = doc
                                .get_object(annotation.appearance)
                                .and_then(Object::as_stream)
                                .ok()
                                .and_then(|s| s.dict.get(b"Resources").ok())
                                .and_then(|r| dict_of(doc, r));
                            let scan = self.stream_scan(doc, annotation.appearance, own, 1);
                            inks.add(&scan.inks);
                            if scan.inherits_fill || scan.inherits_stroke {
                                inks.add(&Inks::black());
                            }
                        }
                        inks
                    }
                }
            }
        }
    }

    fn scan(
        &mut self,
        doc: &Document,
        data: &[u8],
        resources: Option<&Dictionary>,
        depth: usize,
    ) -> Scan {
        let mut result = Scan::default();
        if depth > MAX_DEPTH {
            result.inks.registration = true;
            return result;
        }
        let Ok(content) = Content::decode(data) else {
            result.inks.registration = true;
            return result;
        };
        let mut state = GraphicsState::inherited();
        let mut stack: Vec<GraphicsState> = Vec::new();
        for op in &content.operations {
            let numbers = || -> Vec<f64> { op.operands.iter().filter_map(number).collect() };
            match op.operator.as_str() {
                "q" => stack.push(state.clone()),
                "Q" => {
                    if let Some(previous) = stack.pop() {
                        state = previous;
                    }
                }
                "g" | "G" | "rg" | "RG" | "k" | "K" => {
                    let space = match op.operator.as_str() {
                        "g" | "G" => Space::Gray,
                        "rg" | "RG" => Space::Rgb,
                        _ => Space::Cmyk,
                    };
                    let paint = Paint::Known(space.inks(&numbers()));
                    if op.operator.chars().all(|c| c.is_ascii_uppercase()) {
                        state.stroke_space = space;
                        state.stroke = paint;
                    } else {
                        state.fill_space = space;
                        state.fill = paint;
                    }
                }
                "cs" | "CS" => {
                    let space = op
                        .operands
                        .first()
                        .map(|o| resolve_space(doc, o, resources, 0))
                        .unwrap_or(Space::Unknown);
                    let paint = Paint::Known(space.initial_inks());
                    if op.operator == "CS" {
                        state.stroke_space = space;
                        state.stroke = paint;
                    } else {
                        state.fill_space = space;
                        state.fill = paint;
                    }
                }
                "sc" | "scn" | "SC" | "SCN" => {
                    let stroke = op.operator.starts_with('S');
                    let space = if stroke {
                        &state.stroke_space
                    } else {
                        &state.fill_space
                    };
                    let inks = match (space, op.operands.last()) {
                        (Space::Pattern(underlying), Some(Object::Name(name))) => self
                            .pattern_inks(
                                doc,
                                name,
                                underlying.as_deref(),
                                &numbers(),
                                resources,
                                depth,
                            ),
                        (Space::Pattern(_), _) => Inks::default(),
                        (space, _) => space.inks(&numbers()),
                    };
                    if stroke {
                        state.stroke = Paint::Known(inks);
                    } else {
                        state.fill = Paint::Known(inks);
                    }
                }
                "f" | "F" | "f*" => result.paint(&state.fill, false),
                "S" | "s" => result.paint(&state.stroke, true),
                "B" | "B*" | "b" | "b*" => {
                    result.paint(&state.fill, false);
                    result.paint(&state.stroke, true);
                }
                "Tr" => {
                    if let Some(mode) = op.operands.first().and_then(number) {
                        state.text_mode = mode as i64;
                    }
                }
                "Tf" => {
                    if let Some(Object::Name(name)) = op.operands.first() {
                        state.font = Some(name.clone());
                    }
                }
                "Tj" | "TJ" | "'" | "\"" => {
                    self.show_text(doc, &state, resources, depth, &mut result)
                }
                "sh" => {
                    let inks = op
                        .operands
                        .first()
                        .and_then(|o| o.as_name().ok())
                        .and_then(|name| resource(doc, resources, b"Shading", name))
                        .map(|shading| shading_inks(doc, shading, resources))
                        .unwrap_or_else(Inks::registration);
                    result.inks.add(&inks);
                }
                "Do" => {
                    let Some(name) = op.operands.first().and_then(|o| o.as_name().ok()) else {
                        continue;
                    };
                    self.draw_xobject(doc, name, resources, &state, depth, &mut result);
                }
                "BI" => match op.operands.first() {
                    Some(Object::Stream(image)) => {
                        let dict = &image.dict;
                        let mask = dict
                            .get(b"IM")
                            .or_else(|_| dict.get(b"ImageMask"))
                            .and_then(Object::as_bool)
                            .unwrap_or(false);
                        if mask {
                            result.paint(&state.fill, false);
                        } else {
                            let space = dict
                                .get(b"CS")
                                .or_else(|_| dict.get(b"ColorSpace"))
                                .map(|o| resolve_space(doc, o, resources, 0))
                                .unwrap_or(Space::Unknown);
                            result.inks.add(&space.all_inks());
                        }
                    }
                    _ => result.inks.registration = true,
                },
                _ => {}
            }
        }
        result
    }

    fn show_text(
        &mut self,
        doc: &Document,
        state: &GraphicsState,
        resources: Option<&Dictionary>,
        depth: usize,
        result: &mut Scan,
    ) {
        let mode = state.text_mode;
        if mode == 3 || mode == 7 {
            return;
        }
        let font = state
            .font
            .as_deref()
            .and_then(|name| resource_with_id(doc, resources, b"Font", name));
        if let Some((_, Object::Dictionary(font))) = font
            && matches!(font.get(b"Subtype"), Ok(Object::Name(n)) if n == b"Type3")
        {
            let inner = self.type3_inks(doc, font, resources, depth);
            result.nest(&inner, state);
            return;
        }
        if matches!(mode, 0 | 2 | 4 | 6) {
            result.paint(&state.fill, false);
        }
        if matches!(mode, 1 | 2 | 5 | 6) {
            result.paint(&state.stroke, true);
        }
    }

    fn type3_inks(
        &mut self,
        doc: &Document,
        font: &Dictionary,
        resources: Option<&Dictionary>,
        depth: usize,
    ) -> Scan {
        let own = font.get(b"Resources").ok().and_then(|r| dict_of(doc, r));
        let resources = own.or(resources);
        let mut scan = Scan::default();
        let Some(procs) = font.get(b"CharProcs").ok().and_then(|p| dict_of(doc, p)) else {
            return scan;
        };
        for (_, glyph) in procs.iter() {
            match glyph.as_reference() {
                Ok(glyph_id) => {
                    let inner = self.stream_scan(doc, glyph_id, resources, depth + 1);
                    scan.inks.add(&inner.inks);
                    scan.inherits_fill |= inner.inherits_fill;
                    scan.inherits_stroke |= inner.inherits_stroke;
                }
                Err(_) => scan.inks.registration = true,
            }
        }
        scan
    }

    fn draw_xobject(
        &mut self,
        doc: &Document,
        name: &[u8],
        resources: Option<&Dictionary>,
        state: &GraphicsState,
        depth: usize,
        result: &mut Scan,
    ) {
        let Some((id, object)) = resource_with_id(doc, resources, b"XObject", name) else {
            result.inks.registration = true;
            return;
        };
        let Object::Stream(stream) = object else {
            result.inks.registration = true;
            return;
        };
        let dict = &stream.dict;
        match dict.get(b"Subtype").and_then(Object::as_name) {
            Ok(b"Image") => {
                let mask = dict
                    .get(b"ImageMask")
                    .and_then(Object::as_bool)
                    .unwrap_or(false);
                if mask {
                    result.paint(&state.fill, false);
                    return;
                }
                let space = dict
                    .get(b"ColorSpace")
                    .map(|o| resolve_space(doc, o, resources, 0))
                    .unwrap_or(Space::Unknown);
                result.inks.add(&space.all_inks());
            }
            Ok(b"Form") => {
                let inner = match id {
                    Some(id) => {
                        let own = dict.get(b"Resources").ok().and_then(|r| dict_of(doc, r));
                        self.stream_scan(doc, id, own.or(resources), depth + 1)
                    }
                    None => Scan {
                        inks: Inks::registration(),
                        ..Default::default()
                    },
                };
                result.nest(&inner, state);
            }
            Ok(b"PS") => {}
            _ => result.inks.registration = true,
        }
    }

    fn stream_scan(
        &mut self,
        doc: &Document,
        id: ObjectId,
        resources: Option<&Dictionary>,
        depth: usize,
    ) -> Scan {
        let key = (id, resources.map(std::ptr::from_ref));
        if let Some(scan) = self.streams.get(&key) {
            return scan.clone();
        }
        if !self.active.insert(id) {
            return Scan {
                inks: Inks::registration(),
                ..Default::default()
            };
        }
        let scan = match doc.get_object(id).and_then(Object::as_stream) {
            Ok(stream) => match stream.decompressed_content_with_limit(MAX_DECODED) {
                Ok(data) => self.scan(doc, &data, resources, depth),
                Err(_) if !stream.dict.has(b"Filter") => {
                    self.scan(doc, &stream.content, resources, depth)
                }
                Err(_) => Scan {
                    inks: Inks::registration(),
                    ..Default::default()
                },
            },
            Err(_) => Scan {
                inks: Inks::registration(),
                ..Default::default()
            },
        };
        self.active.remove(&id);
        self.streams.insert(key, scan.clone());
        scan
    }

    fn pattern_inks(
        &mut self,
        doc: &Document,
        name: &[u8],
        underlying: Option<&Space>,
        values: &[f64],
        resources: Option<&Dictionary>,
        depth: usize,
    ) -> Inks {
        let Some((id, pattern)) = resource_with_id(doc, resources, b"Pattern", name) else {
            return Inks::registration();
        };
        let dict = match pattern {
            Object::Dictionary(d) => d,
            Object::Stream(s) => &s.dict,
            _ => return Inks::registration(),
        };
        match dict.get(b"PatternType").ok().and_then(integer) {
            Some(1) => {
                let paint_type = dict.get(b"PaintType").ok().and_then(integer);
                if paint_type == Some(2) {
                    return underlying
                        .map(|s| s.inks(values))
                        .unwrap_or_else(Inks::registration);
                }
                let Some(id) = id else {
                    return Inks::registration();
                };
                let own = dict.get(b"Resources").ok().and_then(|r| dict_of(doc, r));
                let scan = self.stream_scan(doc, id, own, depth + 1);
                let mut inks = scan.inks;
                if scan.inherits_fill || scan.inherits_stroke {
                    inks.add(&Inks::black());
                }
                inks
            }
            Some(2) => dict
                .get(b"Shading")
                .ok()
                .and_then(|s| doc.dereference(s).ok().map(|(_, o)| o))
                .map(|shading| shading_inks(doc, shading, resources))
                .unwrap_or_else(Inks::registration),
            _ => Inks::registration(),
        }
    }
}

fn number(object: &Object) -> Option<f64> {
    match object {
        Object::Integer(i) => Some(*i as f64),
        Object::Real(r) => Some(f64::from(*r)),
        _ => None,
    }
}

fn integer(object: &Object) -> Option<i64> {
    number(object)
        .filter(|v| v.fract() == 0.0)
        .map(|v| v as i64)
}

fn deref<'a>(doc: &'a Document, object: &'a Object) -> &'a Object {
    doc.dereference(object)
        .map(|(_, o)| o)
        .unwrap_or(&Object::Null)
}

fn dict_of<'a>(doc: &'a Document, object: &'a Object) -> Option<&'a Dictionary> {
    match deref(doc, object) {
        Object::Dictionary(d) => Some(d),
        _ => None,
    }
}

fn resource_with_id<'a>(
    doc: &'a Document,
    resources: Option<&'a Dictionary>,
    category: &[u8],
    name: &[u8],
) -> Option<(Option<ObjectId>, &'a Object)> {
    let group = dict_of(doc, resources?.get(category).ok()?)?;
    let entry = group.get(name).ok()?;
    doc.dereference(entry).ok()
}

fn resource<'a>(
    doc: &'a Document,
    resources: Option<&'a Dictionary>,
    category: &[u8],
    name: &[u8],
) -> Option<&'a Object> {
    resource_with_id(doc, resources, category, name).map(|(_, o)| o)
}

fn shading_inks(doc: &Document, shading: &Object, resources: Option<&Dictionary>) -> Inks {
    let dict = match shading {
        Object::Dictionary(d) => d,
        Object::Stream(s) => &s.dict,
        _ => return Inks::registration(),
    };
    dict.get(b"ColorSpace")
        .map(|o| resolve_space(doc, o, resources, 0).all_inks())
        .unwrap_or_else(|_| Inks::registration())
}

fn resolve_space(
    doc: &Document,
    object: &Object,
    resources: Option<&Dictionary>,
    depth: usize,
) -> Space {
    if depth > 8 {
        return Space::Unknown;
    }
    match deref(doc, object) {
        Object::Name(name) => match name.as_slice() {
            b"DeviceGray" | b"G" | b"CalGray" => Space::Gray,
            b"DeviceRGB" | b"RGB" | b"CalRGB" => Space::Rgb,
            b"DeviceCMYK" | b"CMYK" => Space::Cmyk,
            b"Pattern" => Space::Pattern(None),
            other => match resource(doc, resources, b"ColorSpace", other) {
                Some(found) => resolve_space(doc, found, resources, depth + 1),
                None => Space::Unknown,
            },
        },
        Object::Array(items) => {
            let family = items.first().and_then(|o| deref(doc, o).as_name().ok());
            let item = |i: usize| items.get(i).map(|o| deref(doc, o));
            match family {
                Some(b"DeviceGray" | b"CalGray" | b"G") => Space::Gray,
                Some(b"DeviceRGB" | b"CalRGB" | b"RGB") => Space::Rgb,
                Some(b"DeviceCMYK" | b"CMYK") => Space::Cmyk,
                Some(b"Lab") => Space::Unknown,
                Some(b"ICCBased") => {
                    let components = match item(1) {
                        Some(Object::Stream(s)) => s.dict.get(b"N").ok().and_then(integer),
                        _ => None,
                    };
                    match components {
                        Some(1) => Space::Gray,
                        Some(3) => Space::Rgb,
                        Some(4) => Space::Cmyk,
                        _ => Space::Unknown,
                    }
                }
                Some(b"Separation") => match item(1) {
                    Some(Object::Name(name)) => Space::Separation(colorant(name)),
                    _ => Space::Unknown,
                },
                Some(b"DeviceN") => match item(1) {
                    Some(Object::Array(names)) => {
                        let colorants: Option<Vec<Colorant>> = names
                            .iter()
                            .map(|n| deref(doc, n).as_name().ok().map(colorant))
                            .collect();
                        colorants.map(Space::DeviceN).unwrap_or(Space::Unknown)
                    }
                    _ => Space::Unknown,
                },
                Some(b"Indexed" | b"I") => {
                    let base = items
                        .get(1)
                        .map(|b| resolve_space(doc, b, resources, depth + 1))
                        .unwrap_or(Space::Unknown);
                    let table = match item(3) {
                        Some(Object::String(bytes, _)) => Some(bytes.clone()),
                        Some(Object::Stream(s)) => s
                            .decompressed_content()
                            .ok()
                            .or_else(|| (!s.dict.has(b"Filter")).then(|| s.content.clone())),
                        _ => None,
                    };
                    match table {
                        Some(table) => Space::Indexed {
                            base: Box::new(base),
                            table,
                        },
                        None => Space::Unknown,
                    }
                }
                Some(b"Pattern") => Space::Pattern(
                    items
                        .get(1)
                        .map(|b| Box::new(resolve_space(doc, b, resources, depth + 1))),
                ),
                _ => Space::Unknown,
            }
        }
        _ => Space::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::Stream;
    use std::path::Path;

    fn page(content: &str, resources: Dictionary, doc: &mut Document) -> SourceDocument {
        let pages_id = doc.new_object_id();
        let content_id =
            doc.add_object(Stream::new(Dictionary::new(), content.as_bytes().to_vec()));
        let mut page = Dictionary::new();
        page.set("Type", Object::Name(b"Page".to_vec()));
        page.set("Parent", Object::Reference(pages_id));
        page.set(
            "MediaBox",
            Object::Array(vec![0.into(), 0.into(), 100.into(), 100.into()]),
        );
        page.set("Resources", Object::Dictionary(resources));
        page.set("Contents", Object::Reference(content_id));
        let page_id = doc.add_object(page);
        let mut pages = Dictionary::new();
        pages.set("Type", Object::Name(b"Pages".to_vec()));
        pages.set("Count", Object::Integer(1));
        pages.set("Kids", Object::Array(vec![Object::Reference(page_id)]));
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let mut catalog = Dictionary::new();
        catalog.set("Type", Object::Name(b"Catalog".to_vec()));
        catalog.set("Pages", Object::Reference(pages_id));
        let catalog_id = doc.add_object(catalog);
        doc.trailer.set("Root", Object::Reference(catalog_id));
        SourceDocument::from_document(Path::new("t.pdf"), doc.clone()).unwrap()
    }

    fn inks_of(content: &str, resources: Dictionary, doc: &mut Document) -> Inks {
        let source = page(content, resources, doc);
        InkScanner::default().page_inks(&source, 1)
    }

    fn simple(content: &str) -> Inks {
        inks_of(
            content,
            Dictionary::new(),
            &mut Document::with_version("1.7"),
        )
    }

    fn process(c: bool, m: bool, y: bool, k: bool) -> Inks {
        Inks {
            process: [c, m, y, k],
            ..Default::default()
        }
    }

    fn name(n: &[u8]) -> Object {
        Object::Name(n.to_vec())
    }

    #[test]
    fn device_colors() {
        assert_eq!(simple("0 0 10 10 re f"), process(false, false, false, true));
        assert_eq!(simple("1 g 0 0 10 10 re f"), Inks::default());
        assert_eq!(simple("0.5 g 0 0 10 10 re f"), Inks::black());
        assert_eq!(
            simple("0.2 0 0.5 0 k 0 1 0 0 K 0 0 10 10 re f"),
            process(true, false, true, false)
        );
        assert_eq!(
            simple("0.2 0 0.5 0 k 0 1 0 0 K 0 0 10 10 re B"),
            process(true, true, true, false)
        );
        assert_eq!(simple("0.2 0 0 0 k 0 0 10 10 re n"), Inks::default());
        assert!(simple("1 0 0 rg 0 0 10 10 re f").registration);
        assert_eq!(simple("1 1 1 rg 0 0 10 10 re f"), Inks::default());
        assert_eq!(
            simple("1 0 0 0 k q 0 1 0 0 k Q 0 0 10 10 re f"),
            process(true, false, false, false)
        );
        assert_eq!(simple("0 1 0 0 k BT 3 Tr (a) Tj ET"), Inks::default());
        assert_eq!(
            simple("0 1 0 0 k BT (a) Tj ET"),
            process(false, true, false, false)
        );
    }

    #[test]
    fn unreadable_content_is_registration() {
        let mut doc = Document::with_version("1.7");
        let source = page("0 0 1 1 re f", Dictionary::new(), &mut doc);
        let mut doc = source.doc.clone();
        let page_id = doc.get_pages()[&1];
        let content_id = doc
            .get_dictionary(page_id)
            .unwrap()
            .get(b"Contents")
            .unwrap()
            .as_reference()
            .unwrap();
        let mut dict = Dictionary::new();
        dict.set("Filter", name(b"Unbekannt"));
        doc.objects.insert(
            content_id,
            Object::Stream(Stream::new(dict, b"0 0 1 1 re f".to_vec())),
        );
        let source = SourceDocument::from_document(Path::new("t.pdf"), doc).unwrap();
        assert!(InkScanner::default().page_inks(&source, 1).registration);
    }

    #[test]
    fn pages_together_and_borrowed_resources() {
        let mut doc = Document::with_version("1.7");
        let mut form = Dictionary::new();
        form.set("Subtype", name(b"Form"));
        let form = doc.add_object(Stream::new(form, b"/CS0 cs 1 scn 0 0 9 9 re f".to_vec()));
        let pages_id = doc.new_object_id();
        let mut kids = Vec::new();
        for index in 0..40 {
            let ink: &[u8] = if index % 2 == 0 { b"Cyan" } else { b"Lack" };
            let mut spaces = Dictionary::new();
            spaces.set(
                "CS0",
                Object::Array(vec![
                    name(b"Separation"),
                    name(ink),
                    name(b"DeviceCMYK"),
                    Object::Null,
                ]),
            );
            let mut xobjects = Dictionary::new();
            xobjects.set("F", Object::Reference(form));
            let mut resources = Dictionary::new();
            resources.set("ColorSpace", Object::Dictionary(spaces));
            resources.set("XObject", Object::Dictionary(xobjects));
            let content = doc.add_object(Stream::new(Dictionary::new(), b"/F Do".to_vec()));
            let mut page = Dictionary::new();
            page.set("Type", name(b"Page"));
            page.set("Parent", Object::Reference(pages_id));
            page.set(
                "MediaBox",
                Object::Array(vec![0.into(), 0.into(), 100.into(), 100.into()]),
            );
            page.set("Resources", Object::Dictionary(resources));
            page.set("Contents", Object::Reference(content));
            kids.push(Object::Reference(doc.add_object(page)));
        }
        let mut pages = Dictionary::new();
        pages.set("Type", name(b"Pages"));
        pages.set("Count", Object::Integer(kids.len() as i64));
        pages.set("Kids", Object::Array(kids));
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let mut catalog = Dictionary::new();
        catalog.set("Type", name(b"Catalog"));
        catalog.set("Pages", Object::Reference(pages_id));
        let catalog = doc.add_object(catalog);
        doc.trailer.set("Root", Object::Reference(catalog));
        let docs = [SourceDocument::from_document(Path::new("t.pdf"), doc).unwrap()];

        let lack = Inks {
            spots: BTreeSet::from([b"Lack".to_vec()]),
            ..Default::default()
        };
        let listed = (1..=40).rev().chain([1]).map(|page| (0, page));
        let inks = scan_pages(&docs, listed);
        assert_eq!(inks.len(), 40);
        for ((_, page), found) in &inks {
            let expected = if page % 2 == 1 {
                &process(true, false, false, false)
            } else {
                &lack
            };
            assert_eq!(found, expected, "Seite {page}");
        }
        assert!(scan_pages(&docs, std::iter::empty()).is_empty());
    }

    #[test]
    fn separations_and_indexed() {
        let mut doc = Document::with_version("1.7");
        let mut spaces = Dictionary::new();
        spaces.set(
            "CS0",
            Object::Array(vec![
                name(b"Separation"),
                name(b"PANTONE 871 C"),
                name(b"DeviceCMYK"),
                Object::Null,
            ]),
        );
        spaces.set(
            "CS1",
            Object::Array(vec![
                name(b"DeviceN"),
                Object::Array(vec![name(b"Cyan"), name(b"Lack"), name(b"None")]),
                name(b"DeviceCMYK"),
                Object::Null,
            ]),
        );
        spaces.set(
            "CS2",
            Object::Array(vec![
                name(b"Indexed"),
                name(b"DeviceCMYK"),
                Object::Integer(1),
                Object::string_literal(vec![0u8, 0, 0, 0, 0, 255, 0, 0]),
            ]),
        );
        spaces.set(
            "CS3",
            Object::Array(vec![
                name(b"Separation"),
                name(b"All"),
                name(b"DeviceCMYK"),
                Object::Null,
            ]),
        );
        let mut resources = Dictionary::new();
        resources.set("ColorSpace", Object::Dictionary(spaces));

        let spot = inks_of("/CS0 cs 0.5 scn 0 0 1 1 re f", resources.clone(), &mut doc);
        assert_eq!(spot.spots.len(), 1);
        assert!(spot.spots.contains(b"PANTONE 871 C".as_slice()));
        assert!(!spot.process.contains(&true));
        assert!(inks_of("/CS0 cs 0 scn 0 0 1 1 re f", resources.clone(), &mut doc).is_empty());

        let n = inks_of(
            "/CS1 CS 0 1 1 SCN 0 0 1 1 re S",
            resources.clone(),
            &mut doc,
        );
        assert_eq!(n.process, [false; 4]);
        assert!(n.spots.contains(b"Lack".as_slice()) && n.spots.len() == 1);

        assert!(inks_of("/CS2 cs 0 sc 0 0 1 1 re f", resources.clone(), &mut doc).is_empty());
        assert_eq!(
            inks_of("/CS2 cs 1 sc 0 0 1 1 re f", resources.clone(), &mut doc),
            process(false, true, false, false)
        );
        assert!(inks_of("/CS3 cs 1 scn 0 0 1 1 re f", resources.clone(), &mut doc).registration);
        assert!(inks_of("/CS9 cs 1 scn 0 0 1 1 re f", resources, &mut doc).registration);
    }

    #[test]
    fn forms_images_and_patterns() {
        let mut doc = Document::with_version("1.7");
        let mut form = Dictionary::new();
        form.set("Type", name(b"XObject"));
        form.set("Subtype", name(b"Form"));
        let form_id = doc.add_object(Stream::new(
            form,
            b"0 0 1 1 re f q 0 0 1 0 k 0 0 1 1 re f Q".to_vec(),
        ));
        let mut image = Dictionary::new();
        image.set("Subtype", name(b"Image"));
        image.set("ColorSpace", name(b"DeviceCMYK"));
        let image_id = doc.add_object(Stream::new(image, vec![0; 4]));
        let mut mask = Dictionary::new();
        mask.set("Subtype", name(b"Image"));
        mask.set("ImageMask", Object::Boolean(true));
        let mask_id = doc.add_object(Stream::new(mask, vec![0]));
        let mut shading = Dictionary::new();
        shading.set("ShadingType", Object::Integer(2));
        shading.set(
            "ColorSpace",
            Object::Array(vec![
                name(b"Separation"),
                name(b"Gold"),
                name(b"DeviceCMYK"),
                Object::Null,
            ]),
        );
        let mut pattern = Dictionary::new();
        pattern.set("PatternType", Object::Integer(2));
        pattern.set("Shading", Object::Dictionary(shading.clone()));

        let mut xobjects = Dictionary::new();
        xobjects.set("Fm", Object::Reference(form_id));
        xobjects.set("Im", Object::Reference(image_id));
        xobjects.set("Mk", Object::Reference(mask_id));
        let mut patterns = Dictionary::new();
        patterns.set("Pa", Object::Dictionary(pattern));
        let mut shadings = Dictionary::new();
        shadings.set("Sh", Object::Dictionary(shading));
        let mut resources = Dictionary::new();
        resources.set("XObject", Object::Dictionary(xobjects));
        resources.set("Pattern", Object::Dictionary(patterns));
        resources.set("Shading", Object::Dictionary(shadings));

        assert_eq!(
            inks_of("0 1 0 0 k /Fm Do", resources.clone(), &mut doc),
            process(false, true, true, false)
        );
        assert_eq!(
            inks_of("/Fm Do", resources.clone(), &mut doc),
            process(false, false, true, true)
        );
        assert_eq!(
            inks_of("/Im Do", resources.clone(), &mut doc),
            process(true, true, true, true)
        );
        assert_eq!(
            inks_of("1 0 0 0 k /Mk Do", resources.clone(), &mut doc),
            process(true, false, false, false)
        );
        let gold = inks_of(
            "/Pattern cs /Pa scn 0 0 1 1 re f",
            resources.clone(),
            &mut doc,
        );
        assert!(gold.spots.contains(b"Gold".as_slice()));
        let gold = inks_of("/Sh sh", resources.clone(), &mut doc);
        assert!(gold.spots.contains(b"Gold".as_slice()));
        assert!(inks_of("/Xx Do", resources, &mut doc).registration);
    }

    #[test]
    fn mark_colors_and_texts() {
        let _g = crate::i18n::test_support::with_language(crate::i18n::Language::De);
        assert_eq!(
            Inks::default().mark_color(),
            MarkColor::Process([false, false, false, true])
        );
        let cmyk = process(true, false, false, true);
        assert_eq!(cmyk.mark_color().operator(0.6, false, "M"), "0.6 0 0 0.6 k");
        assert_eq!(cmyk.separations_text(), "Farbauszüge: Cyan, Schwarz");
        let mut spot = process(false, false, false, true);
        spot.spots.insert(b"Gold".to_vec());
        let color = spot.mark_color();
        assert_eq!(
            color,
            MarkColor::Colorants(vec![b"Black".to_vec(), b"Gold".to_vec()])
        );
        assert_eq!(color.operator(1.0, true, "M"), "/M CS 1 1 SCN");
        assert_eq!(spot.separations_text(), "Farbauszüge: Schwarz, Gold");
        assert_eq!(Inks::registration().separations_text(), "Farbauszüge: alle");
        assert_eq!(
            Inks::registration().mark_color().operator(0.5, false, "M"),
            "/M cs 0.5 scn"
        );
    }

    #[test]
    fn tint_transform_program() {
        assert_eq!(
            tint_transform(&[b"Cyan".to_vec(), b"Gold".to_vec()]),
            "{ 1 index 0 0 3 index 6 4 roll pop pop }"
        );
        assert_eq!(
            tint_transform(&[b"Black".to_vec(), b"A".to_vec(), b"B".to_vec()]),
            "{ 0 0 0 5 index 5 index max 4 index max 7 4 roll pop pop pop }"
        );
    }
}
