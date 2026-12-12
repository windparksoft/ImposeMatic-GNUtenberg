// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::path::{Path, PathBuf};

use lopdf::{Dictionary, Document, Object, ObjectId};

use super::RenderError;
use super::pdfx::{self, PdfxClaim};
use crate::config::BleedMode;
use crate::geometry::{Affine, Point, Rect};
use crate::links::{PageInfo, reference_geometry};
use crate::metrics::DocumentInfo;
use crate::{MM_TO_PT, links::ReferenceGeometry};

const FALLBACK_MEDIA: Rect = Rect::new(0.0, 0.0, 612.0, 792.0);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageGeometry {
    pub trim_content: Rect,
    pub trim_displayed: (f64, f64),
    pub rotation: i64,
    pub bleed_pt: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageBoxes {
    pub media: Rect,
    pub crop: Rect,
    pub bleed: Rect,
    pub trim: Rect,
    pub rotation: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OutputIntentInfo {
    pub subtype: String,
    pub identifier: Option<String>,
    pub condition: Option<String>,
    pub has_profile: bool,
    pub profile_digest: Option<String>,
}

impl OutputIntentInfo {
    pub fn display_name(&self) -> String {
        if let Some(id) = &self.identifier
            && !id.is_empty()
            && !id.eq_ignore_ascii_case("custom")
        {
            return id.clone();
        }
        if let Some(condition) = &self.condition
            && !condition.is_empty()
        {
            return condition.clone();
        }
        self.identifier
            .clone()
            .unwrap_or_else(|| self.subtype.clone())
    }

    pub fn condition_key(&self) -> String {
        if let Some(id) = &self.identifier {
            let id = id.trim();
            if !id.is_empty() && !id.eq_ignore_ascii_case("custom") {
                return format!("id:{}", id.to_lowercase());
            }
        }
        match &self.profile_digest {
            Some(digest) => format!("icc:{digest}"),
            None => format!("name:{}", self.display_name()),
        }
    }
}

const MAX_PROFILE_SIZE: usize = 64 * 1024 * 1024;

fn fingerprint(data: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in data {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:x}-{}", data.len())
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PrintedAnnotation {
    pub appearance: ObjectId,
    pub placement: Affine,
    pub optional_content: Option<Object>,
}

const ANNOTATION_HIDDEN: i64 = 1 << 1;
const ANNOTATION_PRINT: i64 = 1 << 2;

#[derive(Debug, Clone, PartialEq)]
pub struct SourceInfo {
    pub pages: Vec<PageInfo>,
    pub output_intent: Option<OutputIntentInfo>,
    pub pdfx: Option<PdfxClaim>,
}

impl SourceInfo {
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }
}

pub struct SourceDocument {
    pub path: PathBuf,
    pub(crate) doc: Document,
    pub(crate) pages: Vec<ObjectId>,
}

impl SourceDocument {
    pub fn open(path: &Path) -> Result<Self, RenderError> {
        let doc = match Document::load(path) {
            Ok(doc) => doc,
            Err(lopdf::Error::Decryption(_) | lopdf::Error::InvalidPassword) => {
                return Err(RenderError::Encrypted(path.to_path_buf()));
            }
            Err(_) => return Err(RenderError::CannotOpen(path.to_path_buf())),
        };
        Self::from_document(path, doc)
    }

    pub fn from_document(path: &Path, doc: Document) -> Result<Self, RenderError> {
        if doc.is_encrypted() {
            return Err(RenderError::Encrypted(path.to_path_buf()));
        }
        let pages = doc.get_pages().into_values().collect();
        Ok(SourceDocument {
            path: path.to_path_buf(),
            doc,
            pages,
        })
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    pub fn version(&self) -> (u8, u8) {
        parse_version(&self.doc.version)
    }

    pub(crate) fn page_id(&self, number: usize) -> Option<ObjectId> {
        number
            .checked_sub(1)
            .and_then(|i| self.pages.get(i).copied())
    }

    pub(crate) fn page_dict(&self, number: usize) -> Option<&Dictionary> {
        self.doc.get_dictionary(self.page_id(number)?).ok()
    }

    pub(crate) fn inherited(&self, number: usize, key: &[u8]) -> Option<&Object> {
        let mut dict = self.page_dict(number)?;
        for _ in 0..64 {
            if let Ok(value) = dict.get(key) {
                return Some(value);
            }
            let parent = dict.get(b"Parent").ok()?.as_reference().ok()?;
            dict = self.doc.get_dictionary(parent).ok()?;
        }
        None
    }

    pub(crate) fn printed_annotations(&self, number: usize) -> Vec<PrintedAnnotation> {
        let Some(page) = self.page_dict(number) else {
            return Vec::new();
        };
        let Some(Object::Array(annotations)) = page.get(b"Annots").ok().map(|a| self.deref(a))
        else {
            return Vec::new();
        };
        annotations
            .iter()
            .filter_map(|entry| match self.deref(entry) {
                Object::Dictionary(annotation) => self.printed_annotation(annotation),
                _ => None,
            })
            .collect()
    }

    fn printed_annotation(&self, annotation: &Dictionary) -> Option<PrintedAnnotation> {
        let flags = match annotation.get(b"F").ok().map(|f| self.deref(f)) {
            Some(Object::Integer(flags)) => *flags,
            _ => 0,
        };
        if flags & ANNOTATION_PRINT == 0 || flags & ANNOTATION_HIDDEN != 0 {
            return None;
        }
        let rect = self.rect(annotation.get(b"Rect").ok())?;
        let Object::Dictionary(appearances) = self.deref(annotation.get(b"AP").ok()?) else {
            return None;
        };
        let normal = appearances.get(b"N").ok()?;
        let appearance = match normal {
            Object::Reference(id) => match self.deref(normal) {
                Object::Stream(_) => *id,
                Object::Dictionary(states) => self.state_appearance(annotation, states)?,
                _ => return None,
            },
            Object::Dictionary(states) => self.state_appearance(annotation, states)?,
            _ => return None,
        };
        let Ok(Object::Stream(stream)) = self.doc.get_object(appearance) else {
            return None;
        };
        let matrix = match stream.dict.get(b"Matrix").ok().map(|m| self.deref(m)) {
            Some(Object::Array(items)) if items.len() == 6 => {
                let v: Vec<f64> = items.iter().filter_map(|o| self.number(o)).collect();
                if v.len() != 6 {
                    return None;
                }
                Affine {
                    a: v[0],
                    b: v[1],
                    c: v[2],
                    d: v[3],
                    e: v[4],
                    f: v[5],
                }
            }
            _ => Affine::IDENTITY,
        };
        let bbox = self.rect(stream.dict.get(b"BBox").ok())?;
        let corners = [
            Point::new(bbox.min_x(), bbox.min_y()),
            Point::new(bbox.max_x(), bbox.min_y()),
            Point::new(bbox.min_x(), bbox.max_y()),
            Point::new(bbox.max_x(), bbox.max_y()),
        ]
        .map(|p| matrix.apply(p));
        let min_x = corners.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
        let max_x = corners
            .iter()
            .map(|p| p.x)
            .fold(f64::NEG_INFINITY, f64::max);
        let min_y = corners.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
        let max_y = corners
            .iter()
            .map(|p| p.y)
            .fold(f64::NEG_INFINITY, f64::max);
        let (width, height) = (max_x - min_x, max_y - min_y);
        if width <= 0.0 || height <= 0.0 || rect.is_empty() {
            return None;
        }
        let placement = Affine::translate(-min_x, -min_y)
            .then(&Affine::scale(rect.width / width, rect.height / height))
            .then(&Affine::translate(rect.min_x(), rect.min_y()));
        Some(PrintedAnnotation {
            appearance,
            placement,
            optional_content: annotation.get(b"OC").ok().cloned(),
        })
    }

    fn state_appearance(&self, annotation: &Dictionary, states: &Dictionary) -> Option<ObjectId> {
        let Object::Name(state) = self.deref(annotation.get(b"AS").ok()?) else {
            return None;
        };
        let id = states.get(state).ok()?.as_reference().ok()?;
        matches!(self.doc.get_object(id), Ok(Object::Stream(_))).then_some(id)
    }

    fn deref<'a>(&'a self, object: &'a Object) -> &'a Object {
        self.doc
            .dereference(object)
            .map(|(_, o)| o)
            .unwrap_or(&Object::Null)
    }

    fn number(&self, object: &Object) -> Option<f64> {
        match self.deref(object) {
            Object::Integer(i) => Some(*i as f64),
            Object::Real(r) => Some(f64::from(*r)),
            _ => None,
        }
    }

    fn rect(&self, object: Option<&Object>) -> Option<Rect> {
        let Object::Array(items) = self.deref(object?) else {
            return None;
        };
        if items.len() != 4 {
            return None;
        }
        let v: Vec<f64> = items.iter().filter_map(|o| self.number(o)).collect();
        (v.len() == 4).then(|| Rect::from_corners(v[0], v[1], v[2], v[3]))
    }

    pub fn boxes(&self, number: usize) -> PageBoxes {
        let media = self
            .rect(self.inherited(number, b"MediaBox"))
            .filter(|r| !r.is_empty())
            .unwrap_or(FALLBACK_MEDIA);
        let clip = |r: Option<Rect>, fallback: Rect| {
            r.and_then(|r| r.intersection(&media)).unwrap_or(fallback)
        };
        let crop = clip(self.rect(self.inherited(number, b"CropBox")), media);
        let own = |key: &[u8]| self.rect(self.page_dict(number).and_then(|d| d.get(key).ok()));
        let bleed = clip(own(b"BleedBox"), crop);
        let trim = clip(own(b"TrimBox"), crop);
        let rotation = self
            .inherited(number, b"Rotate")
            .and_then(|o| self.number(o))
            .map(|r| (r as i64).rem_euclid(360))
            .unwrap_or(0);
        PageBoxes {
            media,
            crop,
            bleed,
            trim,
            rotation,
        }
    }

    pub fn geometry(&self, number: usize, mode: BleedMode) -> PageGeometry {
        let boxes = self.boxes(number);
        let trim = boxes.trim;
        let bleed_pt = match mode {
            BleedMode::Off => 0.0,
            BleedMode::Auto => {
                let b = boxes.bleed;
                (trim.min_x() - b.min_x())
                    .max(b.max_x() - trim.max_x())
                    .max(trim.min_y() - b.min_y())
                    .max(b.max_y() - trim.max_y())
                    .max(0.0)
            }
            BleedMode::Manual(mm) => (mm * MM_TO_PT).max(0.0),
        };
        let swapped = boxes.rotation == 90 || boxes.rotation == 270;
        PageGeometry {
            trim_content: trim,
            trim_displayed: if swapped {
                (trim.height, trim.width)
            } else {
                (trim.width, trim.height)
            },
            rotation: boxes.rotation,
            bleed_pt,
        }
    }

    pub fn page_info(&self, number: usize) -> PageInfo {
        let geo = self.geometry(number, BleedMode::Auto);
        let boxes = self.boxes(number);
        let (t, b) = (boxes.trim, boxes.bleed);
        let smallest = (t.min_x() - b.min_x())
            .min(b.max_x() - t.max_x())
            .min(t.min_y() - b.min_y())
            .min(b.max_y() - t.max_y());
        PageInfo {
            trim_width_pt: geo.trim_displayed.0,
            trim_height_pt: geo.trim_displayed.1,
            bleed_pt: geo.bleed_pt,
            min_bleed_pt: smallest.max(0.0),
        }
    }

    pub fn output_intent(&self) -> Option<OutputIntentInfo> {
        let catalog = self.doc.catalog().ok()?;
        let Object::Array(intents) = self.deref(catalog.get(b"OutputIntents").ok()?) else {
            return None;
        };
        intents.iter().find_map(|entry| {
            let Object::Dictionary(d) = self.deref(entry) else {
                return None;
            };
            let subtype = match self.deref(d.get(b"S").ok()?) {
                Object::Name(n) => String::from_utf8_lossy(n).into_owned(),
                _ => return None,
            };
            let text = |key: &[u8]| match d.get(key).ok().map(|o| self.deref(o)) {
                Some(Object::String(bytes, _)) => Some(decode_text_string(bytes)),
                _ => None,
            };
            Some(OutputIntentInfo {
                subtype,
                identifier: text(b"OutputConditionIdentifier"),
                condition: text(b"OutputCondition").or_else(|| text(b"Info")),
                has_profile: d.has(b"DestOutputProfile"),
                profile_digest: d
                    .get(b"DestOutputProfile")
                    .ok()
                    .and_then(|o| self.deref(o).as_stream().ok())
                    .map(|stream| {
                        let data = stream
                            .decompressed_content_with_limit(MAX_PROFILE_SIZE)
                            .unwrap_or_else(|_| stream.content.clone());
                        fingerprint(&data)
                    }),
            })
        })
    }

    pub fn pdfx(&self) -> Option<PdfxClaim> {
        pdfx::read_claim(&self.doc)
    }

    pub fn trapped(&self) -> Option<bool> {
        pdfx::read_trapped(&self.doc)
    }

    pub fn info(&self) -> SourceInfo {
        SourceInfo {
            pages: (1..=self.page_count()).map(|n| self.page_info(n)).collect(),
            output_intent: self.output_intent(),
            pdfx: self.pdfx(),
        }
    }
}

pub(crate) fn parse_version(text: &str) -> (u8, u8) {
    let mut parts = text.trim().split('.');
    let major = parts.next().and_then(|p| p.parse().ok());
    let minor = parts.next().and_then(|p| p.parse().ok());
    match (major, minor) {
        (Some(a), Some(b)) => (a, b),
        _ => (1, 4),
    }
}

pub(crate) fn decode_text_string(bytes: &[u8]) -> String {
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes(*c))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_string();
    }
    bytes.iter().map(|&b| b as char).collect()
}

pub fn inspect_source(path: &Path) -> Result<SourceInfo, RenderError> {
    let source = SourceDocument::open(path)?;
    if source.page_count() == 0 {
        return Err(RenderError::CannotOpen(path.to_path_buf()));
    }
    Ok(source.info())
}

pub fn inspect(path: &Path) -> Result<DocumentInfo, RenderError> {
    let info = inspect_source(path)?;
    let reference: ReferenceGeometry = reference_geometry(&info.pages)
        .ok_or_else(|| RenderError::CannotOpen(path.to_path_buf()))?;
    Ok(DocumentInfo {
        page_count: info.page_count(),
        detected_bleed_mm: reference.auto_bleed_mm(),
        trim_size_mm: reference.trim_size_mm(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_and_strings() {
        assert_eq!(parse_version("1.7"), (1, 7));
        assert_eq!(parse_version("2.0"), (2, 0));
        assert_eq!(parse_version("x"), (1, 4));
        assert_eq!(decode_text_string(b"FOGRA39"), "FOGRA39");
        assert_eq!(
            decode_text_string(&[0xFE, 0xFF, 0x00, 0x41, 0x00, 0xDC]),
            "AÜ"
        );
    }
}
