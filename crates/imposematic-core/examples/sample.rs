// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::path::PathBuf;

use imposematic_core::sample::{self, SampleSpec};

fn main() {
    let mut args = std::env::args().skip(1);
    let path = PathBuf::from(args.next().unwrap_or_else(|| "test.pdf".to_string()));
    let mut spec = SampleSpec::default();
    if let Some(pages) = args.next().and_then(|v| v.parse().ok()) {
        spec.pages = pages;
    }
    if let Some(bleed) = args.next().and_then(|v| v.parse().ok()) {
        spec.bleed_mm = bleed;
    }
    if let Some((w, h)) = args.next().as_deref().and_then(|v| v.split_once('x'))
        && let (Ok(w), Ok(h)) = (w.parse(), h.parse())
    {
        spec.width_mm = w;
        spec.height_mm = h;
    }
    if let Err(error) = sample::write(&spec, &path) {
        eprintln!("Fehler: {error}");
        std::process::exit(1);
    }
    println!(
        "{}: {} Seiten, {} × {} mm, Anschnitt {} mm",
        path.display(),
        spec.pages,
        spec.width_mm,
        spec.height_mm,
        spec.bleed_mm
    );
}
