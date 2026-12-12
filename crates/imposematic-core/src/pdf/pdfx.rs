// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use lopdf::{Document, Object};

use super::source::decode_text_string;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PdfxClaim {
    pub version: String,
    pub conformance: Option<String>,
}

impl PdfxClaim {
    fn uses_pdfxid(&self) -> bool {
        let rest = self.version.trim().strip_prefix("PDF/X-").unwrap_or("");
        rest.chars()
            .next()
            .and_then(|c| c.to_digit(10))
            .is_some_and(|major| major >= 4)
    }

    pub(crate) fn requires_pdf_13(&self) -> bool {
        let version = self.version.trim();
        version == "PDF/X-1:2001"
            || version == "PDF/X-1a:2001"
            || version == "PDF/X-3:2002"
            || self.conformance.as_deref().map(str::trim) == Some("PDF/X-1a:2001")
    }

    pub fn display_name(&self) -> String {
        self.conformance
            .clone()
            .filter(|c| !c.trim().is_empty())
            .unwrap_or_else(|| self.version.clone())
    }
}

fn info_text(doc: &Document, key: &[u8]) -> Option<String> {
    let info = doc.trailer.get(b"Info").ok()?;
    let (_, info) = doc.dereference(info).ok()?;
    let value = info.as_dict().ok()?.get(key).ok()?;
    match doc.dereference(value).ok()?.1 {
        Object::String(bytes, _) => Some(decode_text_string(bytes)),
        Object::Name(name) => Some(String::from_utf8_lossy(name).into_owned()),
        _ => None,
    }
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty())
}

fn xmp(doc: &Document) -> Option<String> {
    let catalog = doc.catalog().ok()?;
    let (_, metadata) = doc.dereference(catalog.get(b"Metadata").ok()?).ok()?;
    let stream = metadata.as_stream().ok()?;
    let data = stream
        .decompressed_content_with_limit(16 * 1024 * 1024)
        .ok()?;
    Some(String::from_utf8_lossy(&data).into_owned())
}

pub(crate) fn read_claim(doc: &Document) -> Option<PdfxClaim> {
    let xml = xmp(doc);
    let from_xmp = |local: &str| xml.as_deref().and_then(|x| xmp_value(x, local));
    let version = from_xmp("GTS_PDFXVersion").or_else(|| info_text(doc, b"GTS_PDFXVersion"))?;
    let conformance = from_xmp("GTS_PDFXConformance")
        .or_else(|| info_text(doc, b"GTS_PDFXConformance"))
        .or_else(|| version.starts_with("PDF/X-1a").then(|| version.clone()));
    Some(PdfxClaim {
        version,
        conformance,
    })
}

pub(crate) fn read_trapped(doc: &Document) -> Option<bool> {
    let text =
        info_text(doc, b"Trapped").or_else(|| xmp(doc).and_then(|x| xmp_value(&x, "Trapped")))?;
    match text.to_ascii_lowercase().as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

pub(crate) fn common_claim<'a>(
    claims: impl IntoIterator<Item = Option<&'a PdfxClaim>>,
) -> Option<PdfxClaim> {
    let mut common: Option<&PdfxClaim> = None;
    for claim in claims {
        let claim = claim?;
        match common {
            None => common = Some(claim),
            Some(c) if c == claim => {}
            Some(_) => return None,
        }
    }
    common.cloned()
}

pub(crate) fn xmp_value(xml: &str, local: &str) -> Option<String> {
    let needle = format!(":{local}");
    let mut from = 0;
    while let Some(found) = xml[from..].find(&needle) {
        let start = from + found;
        let end = start + needle.len();
        from = end;
        let prefix_start = xml[..start]
            .rfind(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-' || c == '.'))
            .map(|i| i + 1)
            .unwrap_or(0);
        if prefix_start == start {
            continue;
        }
        let before = xml[..prefix_start].chars().next_back();
        let rest = &xml[end..];
        match before {
            Some('<') => {
                let Some(body) = rest.strip_prefix('>') else {
                    continue;
                };
                let text = body.split('<').next().unwrap_or("");
                return Some(unescape(text.trim()));
            }
            Some(c) if c.is_whitespace() => {
                let rest = rest.trim_start();
                let Some(rest) = rest.strip_prefix('=') else {
                    continue;
                };
                let rest = rest.trim_start();
                let quote = rest.chars().next()?;
                if quote != '"' && quote != '\'' {
                    continue;
                }
                let value = rest[1..].split(quote).next().unwrap_or("");
                return Some(unescape(value.trim()));
            }
            _ => continue,
        }
    }
    None
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub(crate) struct XmpFields<'a> {
    pub title: &'a str,
    pub creator_tool: &'a str,
    pub producer: &'a str,
    pub date: &'a str,
    pub trapped: bool,
    pub document_id: &'a str,
    pub claim: &'a PdfxClaim,
}

pub(crate) fn xmp_packet(fields: &XmpFields<'_>) -> String {
    let claim = fields.claim;
    let mut pdfx = String::new();
    if claim.uses_pdfxid() {
        pdfx.push_str(&format!(
            "   <pdfxid:GTS_PDFXVersion>{}</pdfxid:GTS_PDFXVersion>\n",
            escape(&claim.version)
        ));
    } else {
        pdfx.push_str(&format!(
            "   <pdfx:GTS_PDFXVersion>{}</pdfx:GTS_PDFXVersion>\n",
            escape(&claim.version)
        ));
    }
    if let Some(conformance) = &claim.conformance {
        pdfx.push_str(&format!(
            "   <pdfx:GTS_PDFXConformance>{}</pdfx:GTS_PDFXConformance>\n",
            escape(conformance)
        ));
    }
    format!(
        "<?xpacket begin=\"\u{FEFF}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
 <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
  <rdf:Description rdf:about=\"\"\n\
    xmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n\
    xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\"\n\
    xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\"\n\
    xmlns:xmpMM=\"http://ns.adobe.com/xap/1.0/mm/\"\n\
    xmlns:pdfx=\"http://ns.adobe.com/pdfx/1.3/\"\n\
    xmlns:pdfxid=\"http://www.npes.org/pdfx/ns/id/\">\n\
   <dc:format>application/pdf</dc:format>\n\
   <dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">{title}</rdf:li></rdf:Alt></dc:title>\n\
   <xmp:CreateDate>{date}</xmp:CreateDate>\n\
   <xmp:ModifyDate>{date}</xmp:ModifyDate>\n\
   <xmp:MetadataDate>{date}</xmp:MetadataDate>\n\
   <xmp:CreatorTool>{tool}</xmp:CreatorTool>\n\
   <pdf:Producer>{producer}</pdf:Producer>\n\
   <pdf:Trapped>{trapped}</pdf:Trapped>\n\
   <xmpMM:DocumentID>{id}</xmpMM:DocumentID>\n\
   <xmpMM:InstanceID>{id}</xmpMM:InstanceID>\n\
   <xmpMM:VersionID>1</xmpMM:VersionID>\n\
   <xmpMM:RenditionClass>default</xmpMM:RenditionClass>\n\
{pdfx}\
  </rdf:Description>\n\
 </rdf:RDF>\n\
</x:xmpmeta>\n\
<?xpacket end=\"w\"?>",
        title = escape(fields.title),
        date = fields.date,
        tool = escape(fields.creator_tool),
        producer = escape(fields.producer),
        trapped = if fields.trapped { "True" } else { "False" },
        id = fields.document_id,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{Dictionary, Stream};

    const XMP_X4: &str = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF>
        <rdf:Description rdf:about="" xmlns:pdfxid="http://www.npes.org/pdfx/ns/id/"
            pdf:Trapped='True'>
          <pdfxid:GTS_PDFXVersion>PDF/X-4</pdfxid:GTS_PDFXVersion>
        </rdf:Description></rdf:RDF></x:xmpmeta>"#;

    const XMP_X1A: &str = r#"<rdf:Description rdf:about=""
        pdfx:GTS_PDFXVersion="PDF/X-1:2001" pdfx:GTS_PDFXConformance="PDF/X-1a:2001"/>"#;

    #[test]
    fn xmp_reader() {
        assert_eq!(
            xmp_value(XMP_X4, "GTS_PDFXVersion").as_deref(),
            Some("PDF/X-4")
        );
        assert_eq!(xmp_value(XMP_X4, "Trapped").as_deref(), Some("True"));
        assert_eq!(xmp_value(XMP_X4, "GTS_PDFXConformance"), None);
        assert_eq!(
            xmp_value(XMP_X1A, "GTS_PDFXConformance").as_deref(),
            Some("PDF/X-1a:2001")
        );
        assert_eq!(
            xmp_value("<GTS_PDFXVersion>x</GTS_PDFXVersion>", "GTS_PDFXVersion"),
            None
        );
        assert_eq!(
            xmp_value("<a:T>A &amp; B</a:T>", "T").as_deref(),
            Some("A & B")
        );
    }

    fn doc_with(info: Option<Dictionary>, xmp: Option<&str>) -> Document {
        let mut doc = Document::with_version("1.6");
        let mut catalog = Dictionary::new();
        catalog.set("Type", Object::Name(b"Catalog".to_vec()));
        if let Some(xmp) = xmp {
            let id = doc.add_object(Stream::new(Dictionary::new(), xmp.as_bytes().to_vec()));
            catalog.set("Metadata", Object::Reference(id));
        }
        let catalog_id = doc.add_object(catalog);
        doc.trailer.set("Root", Object::Reference(catalog_id));
        if let Some(info) = info {
            let id = doc.add_object(info);
            doc.trailer.set("Info", Object::Reference(id));
        }
        doc
    }

    #[test]
    fn claims_from_info_and_xmp() {
        let x4 = doc_with(None, Some(XMP_X4));
        assert_eq!(
            read_claim(&x4),
            Some(PdfxClaim {
                version: "PDF/X-4".into(),
                conformance: None
            })
        );
        assert_eq!(read_trapped(&x4), Some(true));

        let mut info = Dictionary::new();
        info.set("GTS_PDFXVersion", Object::string_literal("PDF/X-3:2003"));
        info.set("Trapped", Object::Name(b"False".to_vec()));
        let x3 = doc_with(Some(info), None);
        let claim = read_claim(&x3).unwrap();
        assert_eq!(claim.version, "PDF/X-3:2003");
        assert!(!claim.uses_pdfxid() && !claim.requires_pdf_13());
        assert_eq!(read_trapped(&x3), Some(false));

        let x1a = doc_with(None, Some(XMP_X1A));
        let claim = read_claim(&x1a).unwrap();
        assert!(claim.requires_pdf_13());
        assert_eq!(claim.display_name(), "PDF/X-1a:2001");

        let mut info = Dictionary::new();
        info.set("GTS_PDFXVersion", Object::string_literal("PDF/X-1a:2001"));
        let stage = read_claim(&doc_with(Some(info), None)).unwrap();
        assert_eq!(stage.conformance.as_deref(), Some("PDF/X-1a:2001"));
        assert!(stage.requires_pdf_13());

        let plain = doc_with(None, None);
        assert_eq!(read_claim(&plain), None);
        assert_eq!(read_trapped(&plain), None);

        let a = read_claim(&x4);
        let b = read_claim(&x3);
        assert_eq!(common_claim([a.as_ref(), a.as_ref()]), a);
        assert_eq!(common_claim([a.as_ref(), b.as_ref()]), None);
        assert_eq!(common_claim([a.as_ref(), None]), None);
    }

    #[test]
    fn packet_round_trip() {
        let claim = PdfxClaim {
            version: "PDF/X-4".into(),
            conformance: None,
        };
        let packet = xmp_packet(&XmpFields {
            title: "Zine & Co",
            creator_tool: "ImposeMatic",
            producer: "ImposeMatic",
            date: "2026-11-22T14:30:00+01:00",
            trapped: false,
            document_id: "uuid:0",
            claim: &claim,
        });
        assert_eq!(
            xmp_value(&packet, "GTS_PDFXVersion").as_deref(),
            Some("PDF/X-4")
        );
        assert!(packet.contains("<pdfxid:GTS_PDFXVersion>"));
        assert!(packet.contains(">Zine &amp; Co<"));
        assert_eq!(xmp_value(&packet, "Trapped").as_deref(), Some("False"));
    }
}
