// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use lopdf::{Dictionary, Document, Object, ObjectId};

use super::copy::Copier;
use super::source::SourceDocument;

struct SourceLayers {
    label: String,
    groups: Vec<ObjectId>,
    order: Vec<Object>,
    off: Vec<ObjectId>,
    locked: Vec<ObjectId>,
    radio_groups: Vec<Object>,
    auto_states: Vec<Object>,
}

pub(crate) fn merge(
    copier: &Copier,
    sources: &[SourceDocument],
    name: &str,
    text: impl Fn(&str) -> Object,
) -> Option<Dictionary> {
    let layers: Vec<SourceLayers> = sources
        .iter()
        .enumerate()
        .filter_map(|(index, source)| source_layers(copier, index, source))
        .collect();
    if layers.is_empty() {
        return None;
    }
    let mut groups = Vec::new();
    let mut order = Vec::new();
    let mut off = Vec::new();
    let mut locked = Vec::new();
    let mut radio_groups = Vec::new();
    let mut auto_states = Vec::new();
    let several = layers.len() > 1;
    for source in layers {
        groups.extend(source.groups.iter().map(|&id| Object::Reference(id)));
        if several {
            let mut group = vec![text(&source.label)];
            group.extend(source.order);
            order.push(Object::Array(group));
        } else {
            order.extend(source.order);
        }
        off.extend(source.off.into_iter().map(Object::Reference));
        locked.extend(source.locked.into_iter().map(Object::Reference));
        radio_groups.extend(source.radio_groups);
        auto_states.extend(source.auto_states);
    }

    let mut config = Dictionary::new();
    config.set("Name", text(name));
    config.set("BaseState", Object::Name(b"ON".to_vec()));
    config.set("Order", Object::Array(order));
    if !off.is_empty() {
        config.set("OFF", Object::Array(off));
    }
    if !locked.is_empty() {
        config.set("Locked", Object::Array(locked));
    }
    if !radio_groups.is_empty() {
        config.set("RBGroups", Object::Array(radio_groups));
    }
    if !auto_states.is_empty() {
        config.set("AS", Object::Array(auto_states));
    }
    let mut properties = Dictionary::new();
    properties.set("OCGs", Object::Array(groups));
    properties.set("D", Object::Dictionary(config));
    Some(properties)
}

fn deref<'a>(doc: &'a Document, object: &'a Object) -> &'a Object {
    doc.dereference(object)
        .map(|(_, o)| o)
        .unwrap_or(&Object::Null)
}

fn mapped_list(
    copier: &Copier,
    index: usize,
    doc: &Document,
    object: Option<&Object>,
) -> Vec<ObjectId> {
    let Some(Object::Array(items)) = object.map(|o| deref(doc, o)) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| item.as_reference().ok())
        .filter_map(|id| copier.mapped(index, id))
        .collect()
}

fn mapped_order(copier: &Copier, index: usize, doc: &Document, items: &[Object]) -> Vec<Object> {
    let mut result = Vec::new();
    for item in items {
        match item {
            Object::Reference(id) => match deref(doc, item) {
                Object::Array(nested) => {
                    let nested = mapped_order(copier, index, doc, nested);
                    if nested.iter().any(|o| !matches!(o, Object::String(..))) {
                        result.push(Object::Array(nested));
                    }
                }
                _ => {
                    if let Some(mapped) = copier.mapped(index, *id) {
                        result.push(Object::Reference(mapped));
                    }
                }
            },
            Object::Array(nested) => {
                let nested = mapped_order(copier, index, doc, nested);
                if nested.iter().any(|o| !matches!(o, Object::String(..))) {
                    result.push(Object::Array(nested));
                }
            }
            Object::String(..) => result.push(item.clone()),
            _ => {}
        }
    }
    result
}

fn source_layers(copier: &Copier, index: usize, source: &SourceDocument) -> Option<SourceLayers> {
    let doc = &source.doc;
    let catalog = doc.catalog().ok()?;
    let Object::Dictionary(properties) = deref(doc, catalog.get(b"OCProperties").ok()?) else {
        return None;
    };
    let groups = mapped_list(copier, index, doc, properties.get(b"OCGs").ok());
    if groups.is_empty() {
        return None;
    }
    let config = match properties.get(b"D").ok().map(|d| deref(doc, d)) {
        Some(Object::Dictionary(d)) => d.clone(),
        _ => Dictionary::new(),
    };
    let entry = |key: &[u8]| config.get(key).ok();

    let base_off =
        matches!(entry(b"BaseState").map(|o| deref(doc, o)), Some(Object::Name(n)) if n == b"OFF");
    let off = if base_off {
        let on = mapped_list(copier, index, doc, entry(b"ON"));
        groups.iter().copied().filter(|g| !on.contains(g)).collect()
    } else {
        mapped_list(copier, index, doc, entry(b"OFF"))
    };

    let order = match entry(b"Order").map(|o| deref(doc, o)) {
        Some(Object::Array(items)) => mapped_order(copier, index, doc, items),
        _ => groups.iter().map(|&g| Object::Reference(g)).collect(),
    };

    let radio_groups = match entry(b"RBGroups").map(|o| deref(doc, o)) {
        Some(Object::Array(sets)) => sets
            .iter()
            .map(|set| mapped_list(copier, index, doc, Some(set)))
            .filter(|set| !set.is_empty())
            .map(|set| Object::Array(set.into_iter().map(Object::Reference).collect()))
            .collect(),
        _ => Vec::new(),
    };

    let auto_states = match entry(b"AS").map(|o| deref(doc, o)) {
        Some(Object::Array(states)) => states
            .iter()
            .filter_map(|state| {
                let Object::Dictionary(state) = deref(doc, state) else {
                    return None;
                };
                let ocgs = mapped_list(copier, index, doc, state.get(b"OCGs").ok());
                if ocgs.is_empty() {
                    return None;
                }
                let mut copied = Dictionary::new();
                for key in [b"Event".as_slice(), b"Category".as_slice()] {
                    if let Ok(value) = state.get(key) {
                        copied.set(key.to_vec(), deref(doc, value).clone());
                    }
                }
                copied.set(
                    "OCGs",
                    Object::Array(ocgs.into_iter().map(Object::Reference).collect()),
                );
                Some(Object::Dictionary(copied))
            })
            .collect(),
        _ => Vec::new(),
    };

    let label = source
        .path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Some(SourceLayers {
        label,
        locked: mapped_list(copier, index, doc, entry(b"Locked")),
        groups,
        order,
        off,
        radio_groups,
        auto_states,
    })
}
