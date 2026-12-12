// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

mod copy;
mod export;
mod font;
mod inks;
mod layers;
mod painter;
mod pdfx;
mod source;

use std::fmt;
use std::path::PathBuf;

use crate::i18n::{APP_NAME, texts};
use crate::layout::LayoutError;

pub use export::{
    ImposedPdf, ImpositionOutcome, PreviewGrouping, SheetFace, default_output_path, impose,
    impose_file, impose_pdf,
};
pub use inks::Inks;
pub use pdfx::PdfxClaim;
pub use source::{
    OutputIntentInfo, PageBoxes, PageGeometry, SourceDocument, SourceInfo, inspect, inspect_source,
};

#[derive(Debug, Clone, PartialEq)]
pub enum RenderError {
    CannotOpen(PathBuf),
    Encrypted(PathBuf),
    MissingPage {
        path: PathBuf,
        page: usize,
        available: usize,
    },
    NoLinkedPages,
    UnreadablePage(usize),
    NegativeThickness,
    InvalidBleed,
    CannotCreateOutput(PathBuf),
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            RenderError::CannotOpen(path) => texts::cannot_open(&path.display().to_string()),
            RenderError::Encrypted(path) => texts::encrypted(&file_name(path)),
            RenderError::MissingPage {
                path,
                page,
                available,
            } => texts::missing_page(*page, &file_name(path), *available),
            RenderError::NoLinkedPages => texts::no_linked_pages(),
            RenderError::UnreadablePage(position) => texts::unreadable_page(*position),
            RenderError::NegativeThickness => texts::negative_thickness(),
            RenderError::InvalidBleed => texts::negative_bleed(),
            RenderError::CannotCreateOutput(path) => {
                texts::cannot_create_output(&path.display().to_string())
            }
        };
        f.write_str(&text)
    }
}

impl std::error::Error for RenderError {}

#[derive(Debug, Clone, PartialEq)]
pub enum ImposeError {
    Layout(LayoutError),
    Render(RenderError),
}

impl fmt::Display for ImposeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImposeError::Layout(e) => e.fmt(f),
            ImposeError::Render(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for ImposeError {}

impl From<LayoutError> for ImposeError {
    fn from(e: LayoutError) -> Self {
        ImposeError::Layout(e)
    }
}

impl From<RenderError> for ImposeError {
    fn from(e: RenderError) -> Self {
        ImposeError::Render(e)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IccProfile {
    pub data: Vec<u8>,
    pub name: String,
    pub components: u8,
}

impl IccProfile {
    pub fn minimum_pdf_version(&self) -> (u8, u8) {
        let major = self.data.get(8).copied().unwrap_or(2);
        let minor = self.data.get(9).copied().unwrap_or(0) >> 4;
        match (major, minor) {
            (0..=3, _) => (1, 3),
            (4, 0) => (1, 5),
            (4, 1) => (1, 6),
            _ => (1, 7),
        }
    }

    pub fn from_bytes(data: Vec<u8>, name: &str) -> Option<IccProfile> {
        if data.len() < 128 || &data[36..40] != b"acsp" {
            return None;
        }
        let components = match &data[16..20] {
            b"GRAY" => 1,
            b"RGB " => 3,
            b"CMYK" => 4,
            _ => return None,
        };
        Some(IccProfile {
            data,
            name: name.to_string(),
            components,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum OutputProfile {
    #[default]
    FromFirstPdf,
    None,
    Profile(IccProfile),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportOptions {
    pub output_profile: OutputProfile,
    pub producer: String,
}

impl Default for ExportOptions {
    fn default() -> Self {
        ExportOptions {
            output_profile: OutputProfile::FromFirstPdf,
            producer: APP_NAME.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icc_header() {
        let mut data = vec![0u8; 128];
        data[16..20].copy_from_slice(b"CMYK");
        data[36..40].copy_from_slice(b"acsp");
        assert_eq!(
            IccProfile::from_bytes(data.clone(), "x")
                .unwrap()
                .components,
            4
        );
        data[36] = b'x';
        assert_eq!(IccProfile::from_bytes(data, "x"), None);
        assert_eq!(IccProfile::from_bytes(vec![0; 10], "x"), None);
    }
}
