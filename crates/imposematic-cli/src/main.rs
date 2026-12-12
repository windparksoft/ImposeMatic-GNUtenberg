// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

mod args;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use args::{Command, Options, ProfileChoice};
use imposematic_core::i18n::{self, Language};
use imposematic_core::layout::auto_split_signatures;
use imposematic_core::links::{InputSpec, linked_files, page_numbers, parse_input};
use imposematic_core::pdf::{OutputIntentInfo, SourceDocument, default_output_path};
use imposematic_core::profiles;
use imposematic_core::project::{LinkState, Project, ProjectPage};
use imposematic_core::{
    BindingStyle, ExportOptions, IccProfile, ImpositionOutcome, OutputProfile, PageLink, impose,
};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("Fehler: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<String, String> {
    let options = match args::parse(args)? {
        Command::Help => return Ok(args::USAGE.to_string()),
        Command::Version => {
            return Ok(format!("{} {}", i18n::APP_NAME, env!("CARGO_PKG_VERSION")));
        }
        Command::ListProfiles => return Ok(list_profiles()),
        Command::Impose(options) => *options,
    };
    i18n::set_language(options.language.unwrap_or(Language::De));
    impose_with(options)
}

fn list_profiles() -> String {
    let installed = profiles::installed_cmyk_profiles();
    if installed.is_empty() {
        let dirs: Vec<String> = profiles::profile_dirs()
            .iter()
            .map(|d| format!("  {}", d.display()))
            .collect();
        return format!(
            "Keine installierten CMYK-Ausgabeprofile gefunden. Gesucht in:\n{}",
            dirs.join("\n")
        );
    }
    installed
        .iter()
        .map(|p| format!("{}\t{}", p.name, p.path.display()))
        .collect::<Vec<_>>()
        .join("\n")
}

struct Inputs {
    links: Vec<PageLink>,
    intents: HashMap<PathBuf, Option<OutputIntentInfo>>,
}

fn resolve_inputs(inputs: &[String]) -> Result<Inputs, String> {
    let mut links = Vec::new();
    let mut page_counts: HashMap<PathBuf, usize> = HashMap::new();
    let mut intents = HashMap::new();
    for text in inputs {
        let (path, range) = match parse_input(text, |p| p.is_file()) {
            InputSpec::Blank => {
                links.push(PageLink::Blank);
                continue;
            }
            InputSpec::File { path, range } => (path, range),
        };
        let path = std::path::absolute(&path).unwrap_or(path);
        if !path.is_file() {
            return Err(format!("Quelldatei nicht gefunden: {}", path.display()));
        }
        let count = match page_counts.get(&path) {
            Some(&count) => count,
            None => {
                let source = SourceDocument::open(&path).map_err(|e| e.to_string())?;
                let count = source.page_count();
                page_counts.insert(path.clone(), count);
                intents.insert(path.clone(), source.output_intent());
                count
            }
        };
        let numbers = match &range {
            Some(range) => page_numbers(range, count).map_err(|e| match e {
                imposematic_core::links::RangeError::Unreadable => {
                    format!("Seitenbereich nicht lesbar: {text}")
                }
                imposematic_core::links::RangeError::OutOfBounds { page_count } => format!(
                    "Seitenbereich {range} liegt außerhalb von {} ({page_count} Seiten).",
                    path.display()
                ),
            })?,
            None => (1..=count).collect(),
        };
        links.extend(numbers.into_iter().map(|page| PageLink::Page {
            path: path.clone(),
            page,
        }));
    }
    Ok(Inputs { links, intents })
}

fn export_options(profile: &ProfileChoice) -> Result<ExportOptions, String> {
    let output_profile = match profile {
        ProfileChoice::First => OutputProfile::FromFirstPdf,
        ProfileChoice::None => OutputProfile::None,
        ProfileChoice::Given(given) if Path::new(given).is_file() => {
            let path = Path::new(given);
            let unreadable = || {
                format!(
                    "--output-profile: kein lesbares ICC-Profil: {}",
                    path.display()
                )
            };
            let data = std::fs::read(path).map_err(|_| unreadable())?;
            let name = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            OutputProfile::Profile(IccProfile::from_bytes(data, &name).ok_or_else(unreadable)?)
        }
        ProfileChoice::Given(name) => {
            let installed = profiles::installed_cmyk_profiles();
            let profile = profiles::find_profile(&installed, name).ok_or_else(|| {
                format!(
                    "--output-profile: weder eine ICC-Datei noch ein installiertes \
                     CMYK-Profil: {name} (--list-profiles zeigt die installierten)"
                )
            })?;
            OutputProfile::Profile(profile.load().ok_or_else(|| {
                format!(
                    "--output-profile: kein lesbares ICC-Profil: {}",
                    profile.path.display()
                )
            })?)
        }
    };
    Ok(ExportOptions {
        output_profile,
        ..Default::default()
    })
}

fn impose_with(mut options: Options) -> Result<String, String> {
    if let Some(project) = options.project.take() {
        return impose_project(&project, &options);
    }
    let Inputs { links, intents } = resolve_inputs(&options.inputs)?;
    if let Some(size) = options.auto_size {
        options.config.signatures =
            auto_split_signatures(links.len(), size, options.config.fold_scheme)
                .map_err(|e| e.to_string())?;
    }
    let export = export_options(&options.profile)?;
    let outcome = impose(&links, &options.config, &export, options.output.as_deref())
        .map_err(|e| e.to_string())?;
    let mut notices = Vec::new();
    if options.profile != ProfileChoice::None
        && let Some(groups) =
            profiles::differing_print_conditions(linked_files(&links).into_iter().map(|path| {
                let intent = intents.get(&path).cloned().flatten();
                (path, intent)
            }))
    {
        notices.push(profiles::print_condition_notice(&groups));
    }
    Ok(summary(&outcome, options.config.binding, &notices))
}

fn impose_project(path: &Path, options: &Options) -> Result<String, String> {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let project = Project::read(&path).map_err(|e| e.to_string())?;
    let job = project.job(&path).map_err(|e| e.to_string())?;

    let mut notices = Vec::new();
    let mut seen = Vec::new();
    for (source, link) in project.pages.iter().zip(&job.links) {
        let (ProjectPage::Page { file, .. }, Some(location)) = (source, link.path()) else {
            continue;
        };
        if seen.contains(file) {
            continue;
        }
        seen.push(*file);
        match project.files[*file].state_at(location) {
            LinkState::Unchanged => {}
            LinkState::Changed => notices.push(format!(
                "{} wurde seit dem Sichern geändert",
                location.display()
            )),
            LinkState::Missing => {
                return Err(format!("Quelldatei nicht gefunden: {}", location.display()));
            }
        }
    }

    let export = export_options(&options.profile)?;
    let output = options
        .output
        .clone()
        .unwrap_or_else(|| default_output_path(&path));
    let outcome =
        impose(&job.links, &job.config, &export, Some(&output)).map_err(|e| e.to_string())?;
    if options.profile == ProfileChoice::First
        && let Some(groups) =
            profiles::differing_print_conditions(linked_files(&job.links).into_iter().map(|path| {
                let intent = SourceDocument::open(&path)
                    .ok()
                    .and_then(|source| source.output_intent());
                (path, intent)
            }))
    {
        notices.push(profiles::print_condition_notice(&groups));
    }
    Ok(summary(&outcome, job.config.binding, &notices))
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

fn summary(outcome: &ImpositionOutcome, binding: BindingStyle, notices: &[String]) -> String {
    let binding_line = match binding {
        BindingStyle::Perfect => format!(
            "Bindung:        Klebebindung ({} Blätter)",
            outcome.padded_pages / 2
        ),
        BindingStyle::Saddle => format!("Signaturen:     {:?}", outcome.signatures),
    };
    let mut lines = vec![
        format!("Fertig: {}", file_name(&outcome.output_path)),
        format!(
            "  Originalseiten: {}  (aufgefüllt auf {})",
            outcome.original_pages, outcome.padded_pages
        ),
        format!("  {binding_line}"),
        format!("  Ausgabeseiten:  {}", outcome.output_pages),
        format!("  Anschnitt:      {:.1} mm", outcome.bleed_mm),
        format!(
            "  Druckbögen:     {} à {:.0} × {:.0} mm",
            outcome.print_sheets, outcome.sheet_size_mm.0, outcome.sheet_size_mm.1
        ),
    ];
    if let Some(profile) = &outcome.output_intent {
        lines.push(format!("  Ausgabeprofil:  {profile}"));
    }
    if let Some(claim) = &outcome.pdfx {
        lines.push(format!("  PDF/X:          {}", claim.display_name()));
    }
    if outcome.overflows_paper {
        lines.push("  Hinweis:        Inhalt größer als der Druckbogen".to_string());
    }
    for notice in notices {
        lines.push(format!("  Hinweis:        {notice}"));
    }
    lines.join("\n")
}
