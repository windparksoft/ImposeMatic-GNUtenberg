// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::path::Path;

use lopdf::{Dictionary, Document, Object, Stream};

use crate::MM_TO_PT;

#[derive(Debug, Clone, PartialEq, Default)]
pub enum SampleColor {
    #[default]
    Gray,
    Cmyk([f64; 4]),
    Spot(String),
    Rgb([f64; 3]),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SampleSpec {
    pub pages: usize,
    pub width_mm: f64,
    pub height_mm: f64,
    pub bleed_mm: f64,
    pub rotate: i64,
    pub output_condition: Option<String>,
    pub first_number: usize,
    pub color: SampleColor,
    pub pdfx: Option<String>,
    pub layers: bool,
    pub foot_band: bool,
}

impl Default for SampleSpec {
    fn default() -> Self {
        SampleSpec {
            pages: 8,
            width_mm: 148.0,
            height_mm: 210.0,
            bleed_mm: 0.0,
            rotate: 0,
            output_condition: None,
            first_number: 1,
            color: SampleColor::Gray,
            pdfx: None,
            layers: false,
            foot_band: false,
        }
    }
}

pub fn marker(n: usize) -> String {
    format!("% imposematic-sample page {n}")
}

pub fn page_of(content: &[u8]) -> Option<usize> {
    let text = String::from_utf8_lossy(content);
    let rest = text.split("% imposematic-sample page ").nth(1)?;
    rest.split_whitespace().next()?.parse().ok()
}

fn real(v: f64) -> Object {
    Object::Real(v as f32)
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Object {
    Object::Array(vec![real(x0), real(y0), real(x1), real(y1)])
}

pub fn build(spec: &SampleSpec) -> Document {
    let mut doc = Document::with_version("1.6");
    let pages_id = doc.new_object_id();

    let mut font = Dictionary::new();
    font.set("Type", Object::Name(b"Font".to_vec()));
    font.set("Subtype", Object::Name(b"Type1".to_vec()));
    font.set("BaseFont", Object::Name(b"Helvetica-Bold".to_vec()));
    let font_id = doc.add_object(font);
    let mut fonts = Dictionary::new();
    fonts.set("F1", Object::Reference(font_id));
    let mut resources = Dictionary::new();
    resources.set("Font", Object::Dictionary(fonts));
    let layer_names = ["Fläche", "Nummer", "Notiz", "Unbenutzt"];
    let layer_ids: Vec<lopdf::ObjectId> = if spec.layers {
        layer_names
            .iter()
            .map(|name| {
                let mut ocg = Dictionary::new();
                ocg.set("Type", Object::Name(b"OCG".to_vec()));
                ocg.set(
                    "Name",
                    Object::string_literal(name.replace('ä', "ae").as_str()),
                );
                doc.add_object(ocg)
            })
            .collect()
    } else {
        Vec::new()
    };
    if spec.layers {
        let mut properties = Dictionary::new();
        for (i, id) in layer_ids.iter().take(3).enumerate() {
            properties.set(format!("OC{i}"), Object::Reference(*id));
        }
        resources.set("Properties", Object::Dictionary(properties));
    }
    if let SampleColor::Spot(name) = &spec.color {
        let mut function = Dictionary::new();
        function.set("FunctionType", Object::Integer(2));
        function.set("Domain", Object::Array(vec![0.into(), 1.into()]));
        function.set("C0", Object::Array(vec![0.into(); 4]));
        function.set(
            "C1",
            Object::Array(vec![0.into(), real(0.5), 1.into(), 0.into()]),
        );
        function.set("N", Object::Integer(1));
        let mut spaces = Dictionary::new();
        spaces.set(
            "CS0",
            Object::Array(vec![
                Object::Name(b"Separation".to_vec()),
                Object::Name(name.as_bytes().to_vec()),
                Object::Name(b"DeviceCMYK".to_vec()),
                Object::Dictionary(function),
            ]),
        );
        resources.set("ColorSpace", Object::Dictionary(spaces));
    }
    let resources_id = doc.add_object(resources);

    let bleed = spec.bleed_mm.max(0.0) * MM_TO_PT;
    let w = spec.width_mm * MM_TO_PT;
    let h = spec.height_mm * MM_TO_PT;
    let (media_w, media_h) = (w + 2.0 * bleed, h + 2.0 * bleed);

    let mut kids = Vec::new();
    for i in 0..spec.pages {
        let n = spec.first_number + i;
        let gray = 0.95 - 0.8 * i as f64 / (spec.pages.max(2) as f64 - 1.0);
        let background = match &spec.color {
            SampleColor::Gray => format!("{gray:.4} g"),
            SampleColor::Cmyk([c, m, y, k]) => format!("{c:.4} {m:.4} {y:.4} {k:.4} k"),
            SampleColor::Spot(_) => "/CS0 cs 0.5 scn".to_string(),
            SampleColor::Rgb([r, g, b]) => format!("{r:.4} {g:.4} {b:.4} rg"),
        };
        let label = n.to_string();
        let size = (w.min(h) * 0.4).max(12.0);
        let text_w = label.len() as f64 * 0.556 * size;
        let open_close = |i: usize| -> (String, &'static str) {
            if spec.layers {
                (format!("/OC /OC{i} BDC\n"), "EMC\n")
            } else {
                (String::new(), "")
            }
        };
        let note = if spec.layers {
            format!(
                "/OC /OC2 BDC q 0 0 0 1 k {bleed:.4} {y:.4} 20 20 re f Q EMC\n",
                y = bleed + h - 20.0
            )
        } else {
            String::new()
        };
        let band = if spec.foot_band {
            format!("q 1 g {bleed:.4} {bleed:.4} {w:.4} {:.4} re f Q\n", h / 5.0)
        } else {
            String::new()
        };
        let (open0, close0) = open_close(0);
        let (open1, close1) = open_close(1);
        let content = format!(
            "{marker}\n\
             {open0}q {background} 0 0 {media_w:.4} {media_h:.4} re f Q\n\
             {band}{close0}\
             {open1}q 0 g BT /F1 {size:.4} Tf {tx:.4} {ty:.4} Td ({label}) Tj ET Q\n{close1}\
             {note}",
            marker = marker(n),
            tx = bleed + (w - text_w) / 2.0,
            ty = bleed + h / 2.0 - size * 0.35,
        );
        let content_id = doc.add_object(Stream::new(Dictionary::new(), content.into_bytes()));

        let mut page = Dictionary::new();
        page.set("Type", Object::Name(b"Page".to_vec()));
        page.set("Parent", Object::Reference(pages_id));
        page.set("MediaBox", rect(0.0, 0.0, media_w, media_h));
        page.set("BleedBox", rect(0.0, 0.0, media_w, media_h));
        page.set("TrimBox", rect(bleed, bleed, bleed + w, bleed + h));
        if spec.rotate != 0 {
            page.set("Rotate", Object::Integer(spec.rotate));
        }
        page.set("Resources", Object::Reference(resources_id));
        page.set("Contents", Object::Reference(content_id));
        kids.push(Object::Reference(doc.add_object(page)));
    }
    let mut pages = Dictionary::new();
    pages.set("Type", Object::Name(b"Pages".to_vec()));
    pages.set("Count", Object::Integer(kids.len() as i64));
    pages.set("Kids", Object::Array(kids));
    doc.objects.insert(pages_id, Object::Dictionary(pages));

    let mut catalog = Dictionary::new();
    catalog.set("Type", Object::Name(b"Catalog".to_vec()));
    catalog.set("Pages", Object::Reference(pages_id));
    if spec.layers {
        let refs: Vec<Object> = layer_ids.iter().map(|&id| Object::Reference(id)).collect();
        let mut config = Dictionary::new();
        config.set(
            "Order",
            Object::Array(vec![
                refs[0].clone(),
                Object::Array(vec![
                    Object::string_literal("Details"),
                    refs[1].clone(),
                    refs[2].clone(),
                    refs[3].clone(),
                ]),
            ]),
        );
        config.set("OFF", Object::Array(vec![refs[2].clone()]));
        config.set("Locked", Object::Array(vec![refs[1].clone()]));
        let mut properties = Dictionary::new();
        properties.set("OCGs", Object::Array(refs));
        properties.set("D", Object::Dictionary(config));
        catalog.set("OCProperties", Object::Dictionary(properties));
    }
    if let Some(condition) = &spec.output_condition {
        let mut intent = Dictionary::new();
        intent.set("Type", Object::Name(b"OutputIntent".to_vec()));
        intent.set("S", Object::Name(b"GTS_PDFX".to_vec()));
        intent.set(
            "OutputConditionIdentifier",
            Object::string_literal(condition.as_str()),
        );
        intent.set("Info", Object::string_literal(condition.as_str()));
        catalog.set(
            "OutputIntents",
            Object::Array(vec![Object::Dictionary(intent)]),
        );
    }
    if let Some(version) = &spec.pdfx
        && version.starts_with("PDF/X-4")
    {
        let xmp = format!(
            "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF \
             xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
             <rdf:Description rdf:about=\"\" \
             xmlns:pdfxid=\"http://www.npes.org/pdfx/ns/id/\">\
             <pdfxid:GTS_PDFXVersion>{version}</pdfxid:GTS_PDFXVersion>\
             </rdf:Description></rdf:RDF></x:xmpmeta>"
        );
        let mut dict = Dictionary::new();
        dict.set("Type", Object::Name(b"Metadata".to_vec()));
        dict.set("Subtype", Object::Name(b"XML".to_vec()));
        let id = doc.add_object(Stream::new(dict, xmp.into_bytes()));
        catalog.set("Metadata", Object::Reference(id));
    }
    let catalog_id = doc.add_object(catalog);
    doc.trailer.set("Root", Object::Reference(catalog_id));
    if let Some(version) = &spec.pdfx {
        let mut info = Dictionary::new();
        info.set("GTS_PDFXVersion", Object::string_literal(version.as_str()));
        info.set("Trapped", Object::Name(b"False".to_vec()));
        let info_id = doc.add_object(info);
        doc.trailer.set("Info", Object::Reference(info_id));
    }
    doc
}

pub fn add_annotations(path: &Path) -> std::io::Result<()> {
    use lopdf::dictionary;
    let mut doc = Document::load(path).map_err(std::io::Error::other)?;
    let appearance = |doc: &mut Document, content: &str, bbox: [i64; 4]| {
        doc.add_object(Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Form",
                "BBox" => bbox.iter().map(|&v| Object::Integer(v)).collect::<Vec<_>>(),
            },
            content.as_bytes().to_vec(),
        ))
    };
    let stamp = appearance(&mut doc, "0 1 0 0 k 0 0 50 25 re f", [0, 0, 50, 25]);
    let note = appearance(&mut doc, "1 0 0 0 k 0 0 10 10 re f", [0, 0, 10, 10]);
    let hidden = appearance(&mut doc, "0 0 1 0 k 0 0 10 10 re f", [0, 0, 10, 10]);
    let on = appearance(&mut doc, "0 0 1 0 k 0 0 10 10 re f", [0, 0, 10, 10]);
    let off = appearance(&mut doc, "", [0, 0, 10, 10]);
    let layer = doc
        .add_object(dictionary! { "Type" => "OCG", "Name" => Object::string_literal("Formular") });
    let annotation = |subtype: &str, flags: i64, rect: [i64; 4], ap: Object| {
        dictionary! {
            "Type" => "Annot",
            "Subtype" => subtype,
            "F" => flags,
            "Rect" => rect.iter().map(|&v| Object::Integer(v)).collect::<Vec<_>>(),
            "AP" => dictionary! { "N" => ap },
        }
    };
    let mut checkbox = annotation(
        "Widget",
        4,
        [20, 20, 30, 30],
        Object::Dictionary(dictionary! { "On" => on, "Off" => off }),
    );
    checkbox.set("AS", Object::Name(b"Off".to_vec()));
    checkbox.set("OC", Object::Reference(layer));
    let annots = vec![
        Object::Dictionary(annotation("Stamp", 4, [100, 100, 200, 150], stamp.into())),
        Object::Dictionary(annotation("Text", 0, [10, 10, 20, 20], note.into())),
        Object::Dictionary(annotation("Square", 4 | 2, [10, 10, 20, 20], hidden.into())),
        Object::Dictionary(checkbox),
    ];
    let missing = || std::io::Error::other("kein Testdokument");
    let page_id = *doc.get_pages().get(&1).ok_or_else(missing)?;
    doc.get_dictionary_mut(page_id)
        .map_err(|_| missing())?
        .set("Annots", Object::Array(annots));
    let catalog_id = doc
        .trailer
        .get(b"Root")
        .and_then(Object::as_reference)
        .map_err(|_| missing())?;
    doc.get_dictionary_mut(catalog_id)
        .map_err(|_| missing())?
        .set(
            "OCProperties",
            dictionary! {
                "OCGs" => vec![Object::Reference(layer)],
                "D" => dictionary! { "Order" => vec![Object::Reference(layer)] },
            },
        );
    doc.save(path)?;
    Ok(())
}

pub fn write(spec: &SampleSpec, path: &Path) -> std::io::Result<()> {
    let mut doc = build(spec);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes)
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    std::fs::write(path, bytes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IccDescription<'a> {
    None,
    V2(&'a str),
    V4(&'a str),
}

pub fn icc_profile(
    color_space: &[u8; 4],
    device_class: &[u8; 4],
    description: IccDescription<'_>,
) -> Vec<u8> {
    let mut data = vec![0u8; 128];
    let version: [u8; 4] = match description {
        IccDescription::V4(_) => [4, 0x30, 0, 0],
        _ => [2, 0x10, 0, 0],
    };
    data[8..12].copy_from_slice(&version);
    data[12..16].copy_from_slice(device_class);
    data[16..20].copy_from_slice(color_space);
    data[20..24].copy_from_slice(b"Lab ");
    data[36..40].copy_from_slice(b"acsp");
    let tag = match description {
        IccDescription::None => None,
        IccDescription::V2(text) => {
            let mut tag = b"desc\0\0\0\0".to_vec();
            tag.extend_from_slice(&(text.len() as u32 + 1).to_be_bytes());
            tag.extend_from_slice(text.as_bytes());
            tag.push(0);
            tag.extend_from_slice(&[0; 8]);
            tag.extend_from_slice(&[0; 3 + 67]);
            Some(tag)
        }
        IccDescription::V4(text) => {
            let text: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
            let mut tag = b"mluc\0\0\0\0".to_vec();
            tag.extend_from_slice(&1u32.to_be_bytes());
            tag.extend_from_slice(&12u32.to_be_bytes());
            tag.extend_from_slice(b"enUS");
            tag.extend_from_slice(&(text.len() as u32).to_be_bytes());
            tag.extend_from_slice(&28u32.to_be_bytes());
            tag.extend_from_slice(&text);
            Some(tag)
        }
    };
    match tag {
        None => data.extend_from_slice(&0u32.to_be_bytes()),
        Some(mut tag) => {
            while tag.len() % 4 != 0 {
                tag.push(0);
            }
            data.extend_from_slice(&1u32.to_be_bytes());
            data.extend_from_slice(b"desc");
            data.extend_from_slice(&144u32.to_be_bytes());
            data.extend_from_slice(&(tag.len() as u32).to_be_bytes());
            data.extend_from_slice(&tag);
        }
    }
    let len = data.len() as u32;
    data[..4].copy_from_slice(&len.to_be_bytes());
    data
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf::SourceDocument;

    #[test]
    fn sample_round_trip() {
        let spec = SampleSpec {
            pages: 3,
            bleed_mm: 3.0,
            ..Default::default()
        };
        let doc = build(&spec);
        let source = SourceDocument::from_document(Path::new("sample.pdf"), doc).unwrap();
        assert_eq!(source.page_count(), 3);
        let info = source.page_info(1);
        assert!((info.width_mm() - 148.0).abs() < 0.01);
        assert!((info.height_mm() - 210.0).abs() < 0.01);
        assert!((info.bleed_mm() - 3.0).abs() < 0.01);
        assert_eq!(page_of(marker(12).as_bytes()), Some(12));
    }
}
