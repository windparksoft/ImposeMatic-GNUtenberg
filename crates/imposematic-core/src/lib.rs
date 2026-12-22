// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

pub mod config;
pub mod geometry;
pub mod i18n;
pub mod labels;
pub mod layout;
pub mod links;
pub mod metrics;
mod output;
pub mod paper;
pub mod pdf;
pub mod profiles;
pub mod project;
pub mod sample;

pub const MM_TO_PT: f64 = 72.0 / 25.4;

pub use config::{BleedMode, Duplex, GridConfig, ImpositionConfig, PaperSize, SheetOffset};
pub use layout::{BindingStyle, FoldScheme, GridMode, LayoutError};
pub use links::PageLink;
pub use metrics::{DocumentInfo, SheetMetrics};
pub use output::discard_drafts;
pub use pdf::{
    ExportOptions, IccProfile, ImposeError, ImposedPdf, ImpositionOutcome, OutputProfile,
    PreviewGrouping, RenderError, SheetFace, impose, impose_file, impose_pdf,
};
