// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::collections::HashMap;

use lopdf::{Dictionary, Document, Object, ObjectId, Stream};

use super::painter::num;
use super::source::SourceDocument;

const DROPPED_KEYS: [&[u8]; 3] = [b"PieceInfo", b"StructParent", b"StructParents"];
const MAXIMUM_DEPTH: usize = 120;
const MAX_DECODED_CONTENT: usize = 512 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CopyError {
    Unsupported(&'static str),
    TooDeep,
}

fn is_tree_node(dict: &Dictionary) -> bool {
    matches!(
        dict.get(b"Type"),
        Ok(Object::Name(n)) if n == b"Page" || n == b"Pages" || n == b"Catalog"
    )
}

#[derive(Default)]
pub(crate) struct Copier {
    numbers: HashMap<(usize, ObjectId), ObjectId>,
    journal: Vec<((usize, ObjectId), ObjectId)>,
    page_forms: HashMap<(usize, ObjectId), ObjectId>,
}

impl Copier {
    pub(crate) fn mapped(&self, src_index: usize, id: ObjectId) -> Option<ObjectId> {
        self.numbers.get(&(src_index, id)).copied()
    }

    fn transaction<T>(
        &mut self,
        target: &mut Document,
        body: impl FnOnce(&mut Self, &mut Document) -> Result<T, CopyError>,
    ) -> Result<T, CopyError> {
        let mark = self.journal.len();
        let result = body(self, target);
        if result.is_err() {
            for (key, id) in self.journal.drain(mark..) {
                self.numbers.remove(&key);
                target.objects.remove(&id);
            }
        }
        result
    }

    pub(crate) fn copy(
        &mut self,
        target: &mut Document,
        src_index: usize,
        src: &Document,
        object: &Object,
        depth: usize,
    ) -> Result<Object, CopyError> {
        if depth > MAXIMUM_DEPTH {
            return Err(CopyError::TooDeep);
        }
        Ok(match object {
            Object::Reference(id) => self.copy_reference(target, src_index, src, *id, depth)?,
            Object::Array(items) => Object::Array(
                items
                    .iter()
                    .map(|item| self.copy(target, src_index, src, item, depth + 1))
                    .collect::<Result<_, _>>()?,
            ),
            Object::Dictionary(dict) => {
                if is_tree_node(dict) {
                    Object::Null
                } else {
                    Object::Dictionary(self.copy_dict(target, src_index, src, dict, depth)?)
                }
            }
            Object::Stream(stream) => {
                let copied = self.copy_stream(target, src_index, src, stream, depth)?;
                Object::Reference(target.add_object(copied))
            }
            other => other.clone(),
        })
    }

    fn copy_reference(
        &mut self,
        target: &mut Document,
        src_index: usize,
        src: &Document,
        id: ObjectId,
        depth: usize,
    ) -> Result<Object, CopyError> {
        let key = (src_index, id);
        if let Some(&number) = self.numbers.get(&key) {
            return Ok(Object::Reference(number));
        }
        let Ok(object) = src.get_object(id) else {
            return Ok(Object::Null);
        };
        if let Object::Dictionary(dict) = object
            && is_tree_node(dict)
        {
            return Ok(Object::Null);
        }
        let number = target.new_object_id();
        self.numbers.insert(key, number);
        self.journal.push((key, number));
        let copied = match object {
            Object::Stream(stream) => {
                Object::Stream(self.copy_stream(target, src_index, src, stream, depth)?)
            }
            other => self.copy(target, src_index, src, other, depth + 1)?,
        };
        target.objects.insert(number, copied);
        Ok(Object::Reference(number))
    }

    fn copy_dict(
        &mut self,
        target: &mut Document,
        src_index: usize,
        src: &Document,
        dict: &Dictionary,
        depth: usize,
    ) -> Result<Dictionary, CopyError> {
        let mut result = Dictionary::new();
        for (key, value) in dict.iter() {
            if DROPPED_KEYS.contains(&key.as_slice()) {
                continue;
            }
            let copied = self.copy(target, src_index, src, value, depth + 1)?;
            result.set(key.clone(), copied);
        }
        Ok(result)
    }

    fn copy_stream(
        &mut self,
        target: &mut Document,
        src_index: usize,
        src: &Document,
        stream: &Stream,
        depth: usize,
    ) -> Result<Stream, CopyError> {
        if stream.dict.has(b"F") {
            return Err(CopyError::Unsupported("ausgelagerte Daten"));
        }
        let mut dict = Dictionary::new();
        for (key, value) in stream.dict.iter() {
            if DROPPED_KEYS.contains(&key.as_slice()) || key.as_slice() == b"Length" {
                continue;
            }
            let copied = self.copy(target, src_index, src, value, depth + 1)?;
            dict.set(key.clone(), copied);
        }
        let mut copied = Stream::new(dict, stream.content.clone());
        copied.allows_compression = false;
        Ok(copied)
    }

    pub(crate) fn page_form(
        &mut self,
        target: &mut Document,
        src_index: usize,
        source: &SourceDocument,
        number: usize,
    ) -> Result<ObjectId, CopyError> {
        let page_id = source
            .page_id(number)
            .ok_or(CopyError::Unsupported("Seite fehlt"))?;
        if let Some(&form) = self.page_forms.get(&(src_index, page_id)) {
            return Ok(form);
        }
        let form = self.transaction(target, |copier, target| {
            let content = copier.write_form(target, src_index, source, number)?;
            copier.with_annotations(target, src_index, source, number, content)
        })?;
        self.page_forms.insert((src_index, page_id), form);
        Ok(form)
    }

    fn with_annotations(
        &mut self,
        target: &mut Document,
        src_index: usize,
        source: &SourceDocument,
        number: usize,
        content: ObjectId,
    ) -> Result<ObjectId, CopyError> {
        let annotations = source.printed_annotations(number);
        if annotations.is_empty() {
            return Ok(content);
        }
        let media = source.boxes(number).media;
        let mut xobjects = Dictionary::new();
        xobjects.set("Page", Object::Reference(content));
        let mut properties = Dictionary::new();
        let mut ops = String::from("/Page Do\n");
        for (index, annotation) in annotations.iter().enumerate() {
            let copied = self.transaction(target, |copier, target| {
                let appearance = copier.copy(
                    target,
                    src_index,
                    &source.doc,
                    &Object::Reference(annotation.appearance),
                    1,
                )?;
                let layer = match &annotation.optional_content {
                    Some(oc) => Some(copier.copy(target, src_index, &source.doc, oc, 1)?),
                    None => None,
                };
                Ok((appearance, layer))
            });
            let Ok((appearance, layer)) = copied else {
                continue;
            };
            let name = format!("A{}", index + 1);
            xobjects.set(name.as_str(), appearance);
            let t = annotation.placement;
            let draw = format!(
                "q {} {} {} {} {} {} cm /{name} Do Q",
                num(t.a),
                num(t.b),
                num(t.c),
                num(t.d),
                num(t.e),
                num(t.f)
            );
            match layer {
                Some(layer) => {
                    let property = format!("OC{}", index + 1);
                    properties.set(property.as_str(), layer);
                    ops.push_str(&format!("/OC /{property} BDC {draw} EMC\n"));
                }
                None => {
                    ops.push_str(&draw);
                    ops.push('\n');
                }
            }
        }
        let mut resources = Dictionary::new();
        resources.set("XObject", Object::Dictionary(xobjects));
        if !properties.is_empty() {
            resources.set("Properties", Object::Dictionary(properties));
        }
        let mut form = Dictionary::new();
        form.set("Type", Object::Name(b"XObject".to_vec()));
        form.set("Subtype", Object::Name(b"Form".to_vec()));
        form.set("FormType", Object::Integer(1));
        form.set(
            "BBox",
            Object::Array(
                [media.min_x(), media.min_y(), media.max_x(), media.max_y()]
                    .into_iter()
                    .map(|v| Object::Real(v as f32))
                    .collect(),
            ),
        );
        form.set("Resources", Object::Dictionary(resources));
        let mut stream = Stream::new(form, ops.into_bytes());
        let _ = stream.compress();
        Ok(target.add_object(stream))
    }

    fn write_form(
        &mut self,
        target: &mut Document,
        src_index: usize,
        source: &SourceDocument,
        number: usize,
    ) -> Result<ObjectId, CopyError> {
        let src = &source.doc;
        let page = source
            .page_dict(number)
            .ok_or(CopyError::Unsupported("Seite ohne Wörterbuch"))?;
        let media = source.boxes(number).media;

        let mut form = Dictionary::new();
        form.set("Type", Object::Name(b"XObject".to_vec()));
        form.set("Subtype", Object::Name(b"Form".to_vec()));
        form.set("FormType", Object::Integer(1));
        form.set(
            "BBox",
            Object::Array(
                [media.min_x(), media.min_y(), media.max_x(), media.max_y()]
                    .into_iter()
                    .map(|v| Object::Real(v as f32))
                    .collect(),
            ),
        );
        let resources = match source.inherited(number, b"Resources") {
            Some(resources) => self.copy(target, src_index, src, resources, 1)?,
            None => Object::Dictionary(Dictionary::new()),
        };
        form.set("Resources", resources);
        if let Ok(group) = page.get(b"Group") {
            let copied = self.copy(target, src_index, src, group, 1)?;
            form.set("Group", copied);
        }

        let streams = content_streams(src, page)?;
        let stream = match streams.as_slice() {
            [] => Stream::new(form, Vec::new()),
            [single] => {
                for key in [b"Filter".as_slice(), b"DecodeParms".as_slice()] {
                    if let Ok(value) = single.dict.get(key) {
                        let copied = self.copy(target, src_index, src, value, 1)?;
                        form.set(key.to_vec(), copied);
                    }
                }
                Stream::new(form, single.content.clone())
            }
            several => {
                let mut data = Vec::new();
                for part in several {
                    let decoded = part
                        .decompressed_content_with_limit(MAX_DECODED_CONTENT)
                        .map_err(|_| CopyError::Unsupported("Inhalt nicht lesbar"))?;
                    data.extend_from_slice(&decoded);
                    data.push(b'\n');
                }
                let mut stream = Stream::new(form, data);
                let _ = stream.compress();
                stream
            }
        };
        let mut stream = stream;
        stream.allows_compression = false;
        Ok(target.add_object(stream))
    }
}

pub(crate) fn content_streams<'a>(
    src: &'a Document,
    page: &'a Dictionary,
) -> Result<Vec<&'a Stream>, CopyError> {
    let Ok(contents) = page.get(b"Contents") else {
        return Ok(Vec::new());
    };
    let resolve =
        |object: &'a Object| -> Option<&'a Object> { src.dereference(object).ok().map(|(_, o)| o) };
    match resolve(contents) {
        Some(Object::Stream(stream)) => Ok(vec![stream]),
        Some(Object::Array(items)) => Ok(items
            .iter()
            .filter_map(|item| match resolve(item) {
                Some(Object::Stream(stream)) => Some(stream),
                _ => None,
            })
            .collect()),
        Some(Object::Null) | None => Ok(Vec::new()),
        Some(_) => Err(CopyError::Unsupported("Inhalt ohne Datenstrom")),
    }
}
