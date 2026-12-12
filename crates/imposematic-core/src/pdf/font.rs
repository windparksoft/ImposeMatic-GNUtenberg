// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::LazyLock;

use lopdf::{Dictionary, Document, Object, ObjectId, Stream};
use skrifa::charmap::Charmap;
use skrifa::instance::{LocationRef, Size};
use skrifa::metrics::{GlyphMetrics, Metrics};
use skrifa::{FontRef, GlyphId, MetadataProvider, Tag};
use subsetter::GlyphRemapper;

const CFF: Tag = Tag::new(b"CFF ");

struct PrintFont {
    data: &'static [u8],
    charmap: Charmap<'static>,
    glyphs: GlyphMetrics<'static>,
    metrics: Metrics,
    name: &'static str,
    cff: bool,
}

impl PrintFont {
    fn load(data: &'static [u8], name: &'static str) -> PrintFont {
        let font = FontRef::new(data).expect("mitgelieferte Schrift ist lesbar");
        PrintFont {
            data,
            charmap: font.charmap(),
            glyphs: font.glyph_metrics(Size::unscaled(), LocationRef::default()),
            metrics: font.metrics(Size::unscaled(), LocationRef::default()),
            name,
            cff: font.table_data(CFF).is_some(),
        }
    }

    fn units_per_em(&self) -> f64 {
        f64::from(self.metrics.units_per_em.max(1))
    }

    fn to_pdf(&self, value: f64) -> f64 {
        value * 1000.0 / self.units_per_em()
    }

    fn glyph(&self, c: char) -> Option<u16> {
        let glyph = self.charmap.map(c)?;
        u16::try_from(glyph.to_u32()).ok().filter(|&g| g != 0)
    }

    fn advance(&self, glyph: u16) -> f64 {
        let advance = self
            .glyphs
            .advance_width(GlyphId::new(u32::from(glyph)))
            .unwrap_or(0.0);
        self.to_pdf(f64::from(advance))
    }
}

static FONTS: LazyLock<[PrintFont; 2]> = LazyLock::new(|| {
    [
        PrintFont::load(imposematic_fonts::NOTO_SANS, "NotoSans-Regular"),
        PrintFont::load(imposematic_fonts::NOTO_SANS_JP, "NotoSansJP-Regular"),
    ]
});

pub(crate) const FONT_COUNT: usize = 2;

pub(crate) fn cap_height() -> f64 {
    let font = &FONTS[0];
    let cap = font
        .metrics
        .cap_height
        .map(f64::from)
        .unwrap_or(0.714 * font.units_per_em());
    cap / font.units_per_em()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GlyphRun {
    pub font: usize,
    pub cids: Vec<u16>,
}

impl GlyphRun {
    pub(crate) fn hex(&self) -> String {
        let mut text = String::with_capacity(self.cids.len() * 4 + 2);
        text.push('<');
        for cid in &self.cids {
            let _ = write!(text, "{cid:04X}");
        }
        text.push('>');
        text
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TextLayout {
    pub runs: Vec<GlyphRun>,
    pub width: f64,
}

struct Usage {
    remapper: GlyphRemapper,
    unicode: BTreeMap<u16, char>,
}

impl Default for Usage {
    fn default() -> Self {
        Usage {
            remapper: GlyphRemapper::new(),
            unicode: BTreeMap::new(),
        }
    }
}

#[derive(Default)]
pub(crate) struct FontSet {
    used: [Option<Usage>; FONT_COUNT],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EmbedError;

impl FontSet {
    pub(crate) fn layout(&mut self, text: &str, size: f64) -> TextLayout {
        let fonts = &*FONTS;
        let mut runs: Vec<GlyphRun> = Vec::new();
        let mut width = 0.0;
        for c in text.chars() {
            let c = if c.is_control() { ' ' } else { c };
            let found = fonts
                .iter()
                .enumerate()
                .find_map(|(i, f)| f.glyph(c).map(|g| (i, g, c)));
            let (font, glyph, shown) = found.unwrap_or_else(|| {
                let glyph = fonts[0].glyph('?').unwrap_or(0);
                (0, glyph, '?')
            });
            let usage = self.used[font].get_or_insert_with(Usage::default);
            let cid = usage.remapper.remap(glyph);
            usage.unicode.entry(cid).or_insert(shown);
            width += fonts[font].advance(glyph) * size / 1000.0;
            match runs.last_mut() {
                Some(run) if run.font == font => run.cids.push(cid),
                _ => runs.push(GlyphRun {
                    font,
                    cids: vec![cid],
                }),
            }
        }
        TextLayout { runs, width }
    }

    pub(crate) fn is_used(&self, font: usize) -> bool {
        self.used.get(font).is_some_and(Option::is_some)
    }

    pub(crate) fn write(
        &self,
        target: &mut Document,
        font: usize,
        id: ObjectId,
    ) -> Result<(), EmbedError> {
        let usage = self.used[font].as_ref().ok_or(EmbedError)?;
        let print_font = &FONTS[font];
        let subset =
            subsetter::subset(print_font.data, 0, &usage.remapper).map_err(|_| EmbedError)?;
        let base_font = format!("{}+{}", subset_tag(usage), print_font.name);

        let font_file = if print_font.cff {
            let parsed = FontRef::new(&subset).map_err(|_| EmbedError)?;
            let cff = parsed.table_data(CFF).ok_or(EmbedError)?;
            let mut dict = Dictionary::new();
            dict.set("Subtype", Object::Name(b"CIDFontType0C".to_vec()));
            let mut stream = Stream::new(dict, cff.as_bytes().to_vec());
            let _ = stream.compress();
            stream
        } else {
            let mut dict = Dictionary::new();
            dict.set("Length1", Object::Integer(subset.len() as i64));
            let mut stream = Stream::new(dict, subset);
            let _ = stream.compress();
            stream
        };
        let font_file_id = target.add_object(font_file);

        let metrics = &print_font.metrics;
        let bbox = metrics.bounds.unwrap_or_default();
        let pdf = |v: f32| Object::Integer(print_font.to_pdf(f64::from(v)).round() as i64);
        let mut descriptor = Dictionary::new();
        descriptor.set("Type", Object::Name(b"FontDescriptor".to_vec()));
        descriptor.set("FontName", Object::Name(base_font.as_bytes().to_vec()));
        descriptor.set("Flags", Object::Integer(4));
        descriptor.set(
            "FontBBox",
            Object::Array(vec![
                pdf(bbox.x_min),
                pdf(bbox.y_min),
                pdf(bbox.x_max),
                pdf(bbox.y_max),
            ]),
        );
        descriptor.set("ItalicAngle", Object::Integer(0));
        descriptor.set("Ascent", pdf(metrics.ascent));
        descriptor.set("Descent", pdf(metrics.descent));
        descriptor.set(
            "CapHeight",
            pdf(metrics.cap_height.unwrap_or(metrics.ascent)),
        );
        descriptor.set("StemV", Object::Integer(80));
        let file_key = if print_font.cff {
            "FontFile3"
        } else {
            "FontFile2"
        };
        descriptor.set(file_key, Object::Reference(font_file_id));
        let descriptor_id = target.add_object(descriptor);

        let widths: Vec<Object> = usage
            .remapper
            .remapped_gids()
            .map(|glyph| Object::Integer(print_font.advance(glyph).round() as i64))
            .collect();
        let mut system_info = Dictionary::new();
        system_info.set("Registry", Object::string_literal("Adobe"));
        system_info.set("Ordering", Object::string_literal("Identity"));
        system_info.set("Supplement", Object::Integer(0));
        let mut cid_font = Dictionary::new();
        cid_font.set("Type", Object::Name(b"Font".to_vec()));
        let subtype: &[u8] = if print_font.cff {
            b"CIDFontType0"
        } else {
            b"CIDFontType2"
        };
        cid_font.set("Subtype", Object::Name(subtype.to_vec()));
        cid_font.set("BaseFont", Object::Name(base_font.as_bytes().to_vec()));
        cid_font.set("CIDSystemInfo", Object::Dictionary(system_info));
        cid_font.set("FontDescriptor", Object::Reference(descriptor_id));
        cid_font.set(
            "W",
            Object::Array(vec![Object::Integer(0), Object::Array(widths)]),
        );
        if !print_font.cff {
            cid_font.set("CIDToGIDMap", Object::Name(b"Identity".to_vec()));
        }
        let cid_font_id = target.add_object(cid_font);

        let mut to_unicode = Stream::new(Dictionary::new(), to_unicode_cmap(&usage.unicode));
        let _ = to_unicode.compress();
        let to_unicode_id = target.add_object(to_unicode);

        let mut type0 = Dictionary::new();
        type0.set("Type", Object::Name(b"Font".to_vec()));
        type0.set("Subtype", Object::Name(b"Type0".to_vec()));
        type0.set("BaseFont", Object::Name(base_font.into_bytes()));
        type0.set("Encoding", Object::Name(b"Identity-H".to_vec()));
        type0.set(
            "DescendantFonts",
            Object::Array(vec![Object::Reference(cid_font_id)]),
        );
        type0.set("ToUnicode", Object::Reference(to_unicode_id));
        target.objects.insert(id, Object::Dictionary(type0));
        Ok(())
    }
}

fn subset_tag(usage: &Usage) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for glyph in usage.remapper.remapped_gids() {
        for byte in glyph.to_be_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    (0..6)
        .map(|i| char::from(b'A' + ((hash >> (i * 8)) % 26) as u8))
        .collect()
}

fn to_unicode_cmap(unicode: &BTreeMap<u16, char>) -> Vec<u8> {
    let mut text = String::from(
        "/CIDInit /ProcSet findresource begin\n\
         12 dict begin\n\
         begincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n\
         /CMapType 2 def\n\
         1 begincodespacerange\n\
         <0000> <FFFF>\n\
         endcodespacerange\n",
    );
    let entries: Vec<(&u16, &char)> = unicode.iter().collect();
    for block in entries.chunks(100) {
        let _ = writeln!(text, "{} beginbfchar", block.len());
        for (cid, c) in block {
            let mut units = [0u16; 2];
            let hex: String = c
                .encode_utf16(&mut units)
                .iter()
                .map(|u| format!("{u:04X}"))
                .collect();
            let _ = writeln!(text, "<{cid:04X}> <{hex}>");
        }
        text.push_str("endbfchar\n");
    }
    text.push_str(
        "endcmap\n\
         CMapName currentdict /CMap defineresource pop\n\
         end\n\
         end\n",
    );
    text.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_and_fallback() {
        let mut fonts = FontSet::default();
        let latin = fonts.layout("Bogen 1", 10.0);
        assert_eq!(latin.runs.len(), 1);
        assert_eq!(latin.runs[0].font, 0);
        assert_eq!(latin.runs[0].cids.len(), 7);
        assert!(latin.width > 20.0 && latin.width < 50.0);
        assert!(fonts.is_used(0) && !fonts.is_used(1));

        let ja = fonts.layout("印刷用紙 7 / 10", 10.0);
        assert_eq!(ja.runs[0].font, 1);
        assert_eq!(ja.runs[0].cids.len(), 4);
        assert_eq!(ja.runs[1].font, 0);
        assert!(fonts.is_used(1));
        let one = fonts.layout("印", 10.0);
        assert!((one.width - 10.0).abs() < 0.01);

        let unknown = fonts.layout("\u{E000}", 10.0);
        let question = fonts.layout("?", 10.0);
        assert_eq!(unknown.runs, question.runs);
        assert_eq!(
            GlyphRun {
                font: 0,
                cids: vec![1, 300]
            }
            .hex(),
            "<0001012C>"
        );
    }

    #[test]
    fn embedding() {
        let mut fonts = FontSet::default();
        fonts.layout("Druckbogen 1 · Vorderseite", 6.0);
        fonts.layout("表面 𝄞", 6.0);
        let mut doc = Document::with_version("1.7");
        for font in 0..FONT_COUNT {
            let id = doc.new_object_id();
            fonts.write(&mut doc, font, id).unwrap();
            let type0 = doc.get_dictionary(id).unwrap();
            assert_eq!(
                type0.get(b"Encoding").unwrap().as_name().unwrap(),
                b"Identity-H"
            );
            let base = type0.get(b"BaseFont").unwrap().as_name().unwrap();
            assert_eq!(base[6], b'+');
            let cid_id = type0.get(b"DescendantFonts").unwrap().as_array().unwrap()[0]
                .as_reference()
                .unwrap();
            let cid = doc.get_dictionary(cid_id).unwrap();
            let subtype = cid.get(b"Subtype").unwrap().as_name().unwrap();
            let descriptor = doc
                .get_dictionary(cid.get(b"FontDescriptor").unwrap().as_reference().unwrap())
                .unwrap();
            let (expected, file_key): (&[u8], &[u8]) = if font == 0 {
                (b"CIDFontType2", b"FontFile2")
            } else {
                (b"CIDFontType0", b"FontFile3")
            };
            assert_eq!(subtype, expected);
            let file = doc
                .get_object(descriptor.get(file_key).unwrap().as_reference().unwrap())
                .unwrap()
                .as_stream()
                .unwrap();
            let data = file.decompressed_content().unwrap();
            assert!(data.len() < 40_000, "Teilmenge {} Byte", data.len());
            if font == 1 {
                assert_eq!(data[0], 1);
            }
        }
    }

    #[test]
    fn cmap_entries() {
        let mut map = BTreeMap::new();
        map.insert(1, 'A');
        map.insert(2, '𝄞');
        let cmap = String::from_utf8(to_unicode_cmap(&map)).unwrap();
        assert!(cmap.contains("2 beginbfchar\n<0001> <0041>\n<0002> <D834DD1E>\nendbfchar"));
    }
}
