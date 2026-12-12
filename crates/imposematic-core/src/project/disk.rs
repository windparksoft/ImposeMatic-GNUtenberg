// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::io;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_json::ser::{CompactFormatter, Formatter};

use super::ProjectOutputIntent;

#[derive(Debug, Deserialize)]
pub(super) struct DiskProjectIn {
    pub files: Vec<DiskSource>,
    pub pages: Vec<DiskRun>,
    #[serde(default)]
    pub settings: Option<Value>,
}

#[derive(Debug, Serialize)]
pub(super) struct DiskProjectOut {
    pub format: &'static str,
    pub version: i64,
    pub files: Vec<DiskSource>,
    pub pages: Vec<DiskRun>,
    pub settings: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DiskSource {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    pub absolute_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    pub pages: Vec<DiskFormat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_intent: Option<ProjectOutputIntent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DiskFormat {
    pub count: i64,
    pub width: f64,
    pub height: f64,
    pub bleed: f64,
    pub min_bleed: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct DiskRun {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blank: Option<i64>,
}

pub(super) fn header(value: &Value) -> Option<(&str, i64)> {
    let object = value.as_object()?;
    let format = object.get("format")?.as_str()?;
    let version = object.get("version")?;
    let version = version.as_i64().or_else(|| {
        version
            .as_f64()
            .filter(|v| v.fract() == 0.0 && v.abs() < 1e15)
            .map(|v| v as i64)
    })?;
    Some((format, version))
}

pub(super) fn without_nulls(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            Value::Object(map.into_iter().filter(|(_, v)| !v.is_null()).collect())
        }
        other => other,
    }
}

pub(super) fn to_text(project: &DiskProjectOut) -> String {
    let value = serde_json::to_value(project).unwrap_or(Value::Null);
    let mut out = Vec::new();
    let mut serializer = serde_json::Serializer::with_formatter(&mut out, MacFormatter::default());
    let _ = Sorted(&value).serialize(&mut serializer);
    String::from_utf8(out).unwrap_or_default()
}

struct Sorted<'a>(&'a Value);

impl Serialize for Sorted<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::{SerializeMap, SerializeSeq};
        match self.0 {
            Value::Object(map) => {
                let mut entries: Vec<_> = map.iter().collect();
                entries.sort_by(|a, b| a.0.cmp(b.0));
                let mut out = serializer.serialize_map(Some(entries.len()))?;
                for (key, value) in entries {
                    out.serialize_entry(key, &Sorted(value))?;
                }
                out.end()
            }
            Value::Array(items) => {
                let mut out = serializer.serialize_seq(Some(items.len()))?;
                for item in items {
                    out.serialize_element(&Sorted(item))?;
                }
                out.end()
            }
            other => other.serialize(serializer),
        }
    }
}

#[derive(Default)]
struct MacFormatter {
    indent: usize,
    has_value: bool,
}

impl MacFormatter {
    fn newline<W: ?Sized + io::Write>(&self, writer: &mut W) -> io::Result<()> {
        writer.write_all(b"\n")?;
        for _ in 0..self.indent {
            writer.write_all(b"  ")?;
        }
        Ok(())
    }

    fn open<W: ?Sized + io::Write>(&mut self, writer: &mut W, bracket: &[u8]) -> io::Result<()> {
        self.indent += 1;
        self.has_value = false;
        writer.write_all(bracket)
    }

    fn close<W: ?Sized + io::Write>(&mut self, writer: &mut W, bracket: &[u8]) -> io::Result<()> {
        self.indent -= 1;
        if self.has_value {
            self.newline(writer)?;
        }
        writer.write_all(bracket)
    }

    fn entry<W: ?Sized + io::Write>(&self, writer: &mut W, first: bool) -> io::Result<()> {
        if !first {
            writer.write_all(b",")?;
        }
        self.newline(writer)
    }
}

impl Formatter for MacFormatter {
    fn begin_array<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.open(writer, b"[")
    }

    fn end_array<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.close(writer, b"]")
    }

    fn begin_array_value<W: ?Sized + io::Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        self.entry(writer, first)
    }

    fn end_array_value<W: ?Sized + io::Write>(&mut self, _writer: &mut W) -> io::Result<()> {
        self.has_value = true;
        Ok(())
    }

    fn begin_object<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.open(writer, b"{")
    }

    fn end_object<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.close(writer, b"}")
    }

    fn begin_object_key<W: ?Sized + io::Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        self.entry(writer, first)
    }

    fn begin_object_value<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        writer.write_all(b" : ")
    }

    fn end_object_value<W: ?Sized + io::Write>(&mut self, _writer: &mut W) -> io::Result<()> {
        self.has_value = true;
        Ok(())
    }

    fn write_f64<W: ?Sized + io::Write>(&mut self, writer: &mut W, value: f64) -> io::Result<()> {
        if value.fract() == 0.0 && value.abs() < 1e15 {
            write!(writer, "{}", value as i64)
        } else {
            CompactFormatter.write_f64(writer, value)
        }
    }
}

pub(super) fn date_text(time: SystemTime) -> Option<String> {
    let millis = jiff::Timestamp::try_from(time).ok()?.as_millisecond();
    let seconds = jiff::Timestamp::from_second(millis.div_euclid(1000)).ok()?;
    Some(format!(
        "{}.{:03}Z",
        seconds.strftime("%Y-%m-%dT%H:%M:%S"),
        millis.rem_euclid(1000)
    ))
}

pub(super) fn parse_date(text: &str) -> Option<SystemTime> {
    let nanos = text.parse::<jiff::Timestamp>().ok()?.as_nanosecond();
    let magnitude = std::time::Duration::from_nanos(u64::try_from(nanos.unsigned_abs()).ok()?);
    if nanos >= 0 {
        SystemTime::UNIX_EPOCH.checked_add(magnitude)
    } else {
        SystemTime::UNIX_EPOCH.checked_sub(magnitude)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn dates_with_milliseconds() {
        let time = SystemTime::UNIX_EPOCH + Duration::from_millis(1_780_000_000_125);
        let text = date_text(time).unwrap();
        assert_eq!(text, "2026-05-28T20:26:40.125Z");
        assert_eq!(parse_date(&text), Some(time));
        let fine = time + Duration::from_micros(999);
        assert_eq!(date_text(fine).unwrap(), text);
        assert_eq!(parse_date("2026-05-28T22:26:40.125+02:00"), Some(time));
        assert_eq!(
            parse_date("2026-05-28T20:26:40Z"),
            Some(time - Duration::from_millis(125))
        );
        assert_eq!(parse_date("gestern"), None);
        let early = SystemTime::UNIX_EPOCH - Duration::from_millis(1);
        assert_eq!(date_text(early).unwrap(), "1969-12-31T23:59:59.999Z");
    }

    #[test]
    fn written_like_the_mac_version() {
        let out = DiskProjectOut {
            format: "imposition-projekt",
            version: 1,
            files: vec![DiskSource {
                path: Some("PDFs/a.pdf".into()),
                absolute_path: "/Auftrag/PDFs/a.pdf".into(),
                modified: None,
                size: Some(12),
                sha256: None,
                pages: vec![DiskFormat {
                    count: 2,
                    width: 419.528,
                    height: 595.0,
                    bleed: 0.0,
                    min_bleed: 0.0,
                }],
                output_intent: None,
            }],
            pages: vec![DiskRun {
                blank: Some(1),
                ..Default::default()
            }],
            settings: serde_json::json!({ "mode": "zine", "signatures": [] }),
        };
        let expected = r#"{
  "files" : [
    {
      "absolutePath" : "/Auftrag/PDFs/a.pdf",
      "pages" : [
        {
          "bleed" : 0,
          "count" : 2,
          "height" : 595,
          "minBleed" : 0,
          "width" : 419.528
        }
      ],
      "path" : "PDFs/a.pdf",
      "size" : 12
    }
  ],
  "format" : "imposition-projekt",
  "pages" : [
    {
      "blank" : 1
    }
  ],
  "settings" : {
    "mode" : "zine",
    "signatures" : []
  },
  "version" : 1
}"#;
        assert_eq!(to_text(&out), expected);
    }
}
