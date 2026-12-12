// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

mod disk;
mod settings;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::config::ImpositionConfig;
use crate::i18n::texts;
use crate::links::{PageInfo, PageLink};
use crate::pdf::{OutputIntentInfo, SourceDocument};

pub use settings::{BleedChoice, PaperMode, ProjectMode, ProjectSettings, SettingsError};

pub const PROJECT_FILE_EXTENSION: &str = "impo";
pub const PROJECT_FORMAT_NAME: &str = "imposition-projekt";
pub const PROJECT_FORMAT_VERSION: i64 = 1;
const MAXIMUM_PROJECT_PAGES: i64 = 100_000;
pub const STAMP_TOLERANCE: Duration = Duration::from_secs(2);

pub fn is_project_path(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(PROJECT_FILE_EXTENSION))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileStamp {
    pub modified: Option<SystemTime>,
    pub size: Option<u64>,
}

impl FileStamp {
    pub fn current(path: &Path) -> Option<FileStamp> {
        let metadata = fs::metadata(path).ok()?;
        metadata.is_file().then(|| FileStamp {
            modified: metadata.modified().ok(),
            size: Some(metadata.len()),
        })
    }

    pub fn matches(&self, other: &FileStamp, tolerance: Duration) -> bool {
        let (Some(size), Some(other_size)) = (self.size, other.size) else {
            return false;
        };
        let (Some(modified), Some(other_modified)) = (self.modified, other.modified) else {
            return false;
        };
        let difference = modified
            .duration_since(other_modified)
            .or_else(|_| other_modified.duration_since(modified))
            .unwrap_or(Duration::MAX);
        size == other_size && difference <= tolerance
    }
}

pub fn file_digest(path: &Path) -> Option<String> {
    let mut file = fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => hasher.update(&buffer[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
    Some(
        hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}

pub fn file_is_unchanged(
    path: &Path,
    current: &FileStamp,
    saved: Option<&FileStamp>,
    digest: Option<&str>,
    tolerance: Duration,
) -> bool {
    let Some(saved) = saved else {
        return false;
    };
    if saved.matches(current, tolerance) {
        return true;
    }
    let (Some(digest), Some(size)) = (digest, saved.size) else {
        return false;
    };
    current.size == Some(size) && file_digest(path).as_deref() == Some(digest)
}

pub fn normalize_path(path: &Path) -> PathBuf {
    let mut parts: Vec<Component> = Vec::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => match parts.last() {
                Some(Component::Normal(_)) => {
                    parts.pop();
                }
                Some(Component::RootDir | Component::Prefix(_)) => {}
                _ => parts.push(component),
            },
            other => parts.push(other),
        }
    }
    parts.iter().collect()
}

pub fn portable_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    if cfg!(windows) {
        text.replace('\\', "/")
    } else {
        text.into_owned()
    }
}

fn same_component(a: &Component, b: &Component) -> bool {
    match (a, b) {
        (Component::Prefix(a), Component::Prefix(b)) => a
            .as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case(&b.as_os_str().to_string_lossy()),
        _ => a == b,
    }
}

pub fn relative_path(file: &Path, directory: &Path) -> Option<String> {
    let target = normalize_path(file);
    let base = normalize_path(directory);
    let target: Vec<Component> = target.components().collect();
    let base: Vec<Component> = base.components().collect();
    let shared = target
        .iter()
        .zip(&base)
        .take_while(|(a, b)| same_component(a, b))
        .count();
    if shared == 0 && !(target.is_empty() || base.is_empty()) {
        return None;
    }
    let up = std::iter::repeat_n("..".to_string(), base.len() - shared);
    let down = target[shared..]
        .iter()
        .map(|c| c.as_os_str().to_string_lossy().into_owned());
    Some(up.chain(down).collect::<Vec<_>>().join("/"))
}

fn absolute_path(path: &Path) -> PathBuf {
    normalize_path(&std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()))
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectOutputIntent {
    pub subtype: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identifier: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_digest: Option<String>,
}

impl ProjectOutputIntent {
    pub fn from_info(info: &OutputIntentInfo) -> Self {
        ProjectOutputIntent {
            subtype: info.subtype.clone(),
            identifier: info.identifier.clone(),
            condition: info.condition.clone(),
            profile_digest: info.profile_digest.clone(),
        }
    }

    pub fn to_info(&self) -> OutputIntentInfo {
        OutputIntentInfo {
            subtype: self.subtype.clone(),
            identifier: self.identifier.clone(),
            condition: self.condition.clone(),
            has_profile: self.profile_digest.is_some(),
            profile_digest: self.profile_digest.clone(),
        }
    }

    pub fn display_name(&self) -> String {
        self.to_info().display_name()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkState {
    Unchanged,
    Changed,
    Missing,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectSource {
    pub relative_path: Option<String>,
    pub absolute_path: String,
    pub stamp: Option<FileStamp>,
    pub digest: Option<String>,
    pub pages: Vec<PageInfo>,
    pub output_intent: Option<ProjectOutputIntent>,
}

impl ProjectSource {
    pub fn capture(path: &Path, project_dir: &Path) -> ProjectSource {
        let file = absolute_path(path);
        let directory = absolute_path(project_dir);
        let (pages, output_intent, readable) = match SourceDocument::open(&file) {
            Ok(source) => {
                let info = source.info();
                let intent = info
                    .output_intent
                    .as_ref()
                    .map(ProjectOutputIntent::from_info);
                (info.pages, intent, true)
            }
            Err(_) => (Vec::new(), None, false),
        };
        let stamp = if readable {
            FileStamp::current(&file)
        } else {
            None
        };
        ProjectSource {
            relative_path: relative_path(&file, &directory),
            absolute_path: portable_path(&file),
            digest: stamp.and_then(|_| file_digest(&file)),
            stamp,
            pages,
            output_intent,
        }
    }

    pub fn location(&self, project_dir: &Path) -> PathBuf {
        self.location_with(project_dir, |p| p.exists())
    }

    pub fn location_with(&self, project_dir: &Path, exists: impl Fn(&Path) -> bool) -> PathBuf {
        let absolute = normalize_path(Path::new(&self.absolute_path));
        let Some(relative_path) = &self.relative_path else {
            return absolute;
        };
        let relative = normalize_path(&project_dir.join(relative_path));
        if exists(&relative) {
            return relative;
        }
        if exists(&absolute) {
            return absolute;
        }
        match relative.parent() {
            Some(folder) if exists(folder) => relative,
            _ => absolute,
        }
    }

    pub fn state_at(&self, location: &Path) -> LinkState {
        let Some(current) = FileStamp::current(location) else {
            return LinkState::Missing;
        };
        if file_is_unchanged(
            location,
            &current,
            self.stamp.as_ref(),
            self.digest.as_deref(),
            STAMP_TOLERANCE,
        ) {
            LinkState::Unchanged
        } else {
            LinkState::Changed
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProjectPage {
    Page { file: usize, page: usize },
    Blank,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectError {
    CannotRead(PathBuf),
    NotAProject(PathBuf),
    NewerVersion { path: PathBuf, version: i64 },
    Damaged(PathBuf),
    CannotWrite { path: PathBuf, reason: String },
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            ProjectError::CannotRead(path) => texts::cannot_read(&file_name(path)),
            ProjectError::NotAProject(path) => texts::not_a_project(&file_name(path)),
            ProjectError::NewerVersion { path, version } => {
                texts::newer_version(&file_name(path), *version, PROJECT_FORMAT_VERSION)
            }
            ProjectError::Damaged(path) => texts::damaged(&file_name(path)),
            ProjectError::CannotWrite { path, reason } => {
                texts::cannot_write(&file_name(path), reason)
            }
        };
        f.write_str(&text)
    }
}

impl std::error::Error for ProjectError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectJob {
    pub links: Vec<PageLink>,
    pub config: ImpositionConfig,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Project {
    pub files: Vec<ProjectSource>,
    pub pages: Vec<ProjectPage>,
    pub settings: ProjectSettings,
}

pub fn project_name(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub fn display_names(paths: &[PathBuf]) -> HashMap<PathBuf, String> {
    let mut groups: BTreeMap<String, Vec<&PathBuf>> = BTreeMap::new();
    for path in paths {
        let group = groups.entry(project_name(path)).or_default();
        if !group.contains(&path) {
            group.push(path);
        }
    }
    let mut result = HashMap::new();
    for (title, group) in groups {
        if let [only] = group[..] {
            result.insert(only.clone(), title);
            continue;
        }
        let folders: Vec<Vec<String>> = group
            .iter()
            .map(|path| {
                normalize_path(path.parent().unwrap_or(Path::new("")))
                    .components()
                    .filter_map(|c| match c {
                        Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
                        _ => None,
                    })
                    .collect()
            })
            .collect();
        let deepest = folders.iter().map(Vec::len).max().unwrap_or(1).max(1);
        let mut labels = Vec::new();
        for depth in 1..=deepest {
            labels = folders
                .iter()
                .map(|parts| parts[parts.len().saturating_sub(depth)..].join("/"))
                .collect();
            let distinct: HashSet<&String> = labels.iter().collect();
            if distinct.len() == group.len() {
                break;
            }
        }
        for (path, label) in group.into_iter().zip(labels) {
            result.insert(path.clone(), format!("{title} — {label}"));
        }
    }
    result
}

impl Project {
    pub fn from_links(links: &[PageLink], settings: ProjectSettings, project_path: &Path) -> Self {
        let project_path = absolute_path(project_path);
        let directory = project_path.parent().unwrap_or(Path::new("/"));
        let mut order: Vec<PathBuf> = Vec::new();
        let pages = links
            .iter()
            .map(|link| match link {
                PageLink::Blank => ProjectPage::Blank,
                PageLink::Page { path, page } => {
                    let path = absolute_path(path);
                    let file = order.iter().position(|p| *p == path).unwrap_or_else(|| {
                        order.push(path);
                        order.len() - 1
                    });
                    ProjectPage::Page { file, page: *page }
                }
            })
            .collect();
        Project {
            files: order
                .iter()
                .map(|path| ProjectSource::capture(path, directory))
                .collect(),
            pages,
            settings,
        }
    }

    pub fn read(path: &Path) -> Result<Project, ProjectError> {
        let data = fs::read(path).map_err(|_| ProjectError::CannotRead(path.to_path_buf()))?;
        Project::from_json(&data, path)
    }

    pub fn from_json(data: &[u8], path: &Path) -> Result<Project, ProjectError> {
        let not_a_project = || ProjectError::NotAProject(path.to_path_buf());
        let damaged = || ProjectError::Damaged(path.to_path_buf());
        let value: serde_json::Value = serde_json::from_slice(data).map_err(|_| not_a_project())?;
        let (format, version) = disk::header(&value).ok_or_else(not_a_project)?;
        if format != PROJECT_FORMAT_NAME {
            return Err(not_a_project());
        }
        if version > PROJECT_FORMAT_VERSION {
            return Err(ProjectError::NewerVersion {
                path: path.to_path_buf(),
                version,
            });
        }
        let disk: disk::DiskProjectIn = serde_json::from_value(value).map_err(|_| damaged())?;

        let mut files = Vec::with_capacity(disk.files.len());
        for source in disk.files {
            let mut pages: Vec<PageInfo> = Vec::new();
            for format in &source.pages {
                if format.count < 1 || format.count > MAXIMUM_PROJECT_PAGES - pages.len() as i64 {
                    return Err(damaged());
                }
                let info = PageInfo {
                    trim_width_pt: format.width,
                    trim_height_pt: format.height,
                    bleed_pt: format.bleed,
                    min_bleed_pt: format.min_bleed,
                };
                pages.extend(std::iter::repeat_n(info, format.count as usize));
            }
            let known = source.modified.is_some() || source.size.is_some();
            let stamp = known.then(|| FileStamp {
                modified: source.modified.as_deref().and_then(disk::parse_date),
                size: source.size,
            });
            files.push(ProjectSource {
                relative_path: source.path,
                absolute_path: source.absolute_path,
                stamp,
                digest: source.sha256,
                pages,
                output_intent: source.output_intent,
            });
        }

        let mut pages: Vec<ProjectPage> = Vec::new();
        for run in disk.pages {
            if let Some(blank) = run.blank {
                if blank < 1 || blank > MAXIMUM_PROJECT_PAGES - pages.len() as i64 {
                    return Err(damaged());
                }
                pages.extend(std::iter::repeat_n(ProjectPage::Blank, blank as usize));
                continue;
            }
            let (Some(file), Some(first), Some(last)) = (run.file, run.first, run.last) else {
                return Err(damaged());
            };
            let count = (i128::from(last) - i128::from(first)).abs() + 1;
            if file < 0
                || file as usize >= files.len()
                || first < 1
                || last < 1
                || pages.len() as i128 + count > i128::from(MAXIMUM_PROJECT_PAGES)
            {
                return Err(damaged());
            }
            let file = file as usize;
            let numbers: Box<dyn Iterator<Item = i64>> = if first <= last {
                Box::new(first..=last)
            } else {
                Box::new((last..=first).rev())
            };
            pages.extend(numbers.map(|page| ProjectPage::Page {
                file,
                page: page as usize,
            }));
        }

        let settings = match disk.settings.map(disk::without_nulls) {
            None | Some(serde_json::Value::Null) => ProjectSettings::default(),
            Some(value) => serde_json::from_value(value).map_err(|_| damaged())?,
        };
        Ok(Project {
            files,
            pages,
            settings,
        })
    }

    pub fn to_json(&self) -> String {
        let out = disk::DiskProjectOut {
            format: PROJECT_FORMAT_NAME,
            version: PROJECT_FORMAT_VERSION,
            files: self.files.iter().map(disk_source).collect(),
            pages: runs(&self.pages),
            settings: serde_json::to_value(&self.settings).unwrap_or_default(),
        };
        disk::to_text(&out)
    }

    pub fn write(&self, path: &Path) -> Result<(), ProjectError> {
        let cannot_write = |error: std::io::Error| ProjectError::CannotWrite {
            path: path.to_path_buf(),
            reason: error.to_string(),
        };
        let temporary =
            path.with_file_name(format!(".{}.{}.tmp", file_name(path), std::process::id()));
        fs::write(&temporary, self.to_json()).map_err(cannot_write)?;
        fs::rename(&temporary, path).map_err(|error| {
            let _ = fs::remove_file(&temporary);
            cannot_write(error)
        })
    }

    pub fn page_links(&self, project_dir: &Path) -> Vec<PageLink> {
        self.page_links_with(project_dir, |p| p.exists())
    }

    pub fn page_links_with(
        &self,
        project_dir: &Path,
        exists: impl Fn(&Path) -> bool,
    ) -> Vec<PageLink> {
        let locations: Vec<PathBuf> = self
            .files
            .iter()
            .map(|f| f.location_with(project_dir, &exists))
            .collect();
        self.pages
            .iter()
            .map(|entry| match *entry {
                ProjectPage::Page { file, page } => match locations.get(file) {
                    Some(path) => PageLink::Page {
                        path: path.clone(),
                        page,
                    },
                    None => PageLink::Blank,
                },
                ProjectPage::Blank => PageLink::Blank,
            })
            .collect()
    }

    pub fn job(&self, project_path: &Path) -> Result<ProjectJob, SettingsError> {
        let project_path = absolute_path(project_path);
        let directory = project_path.parent().unwrap_or(Path::new("/"));
        let links = self.page_links(directory);
        let mut config = self.settings.to_config(links.len())?;
        config.document_name = Some(project_name(&project_path));
        Ok(ProjectJob { links, config })
    }
}

fn disk_source(source: &ProjectSource) -> disk::DiskSource {
    let mut formats: Vec<disk::DiskFormat> = Vec::new();
    for page in &source.pages {
        match formats.last_mut() {
            Some(last)
                if last.width == page.trim_width_pt
                    && last.height == page.trim_height_pt
                    && last.bleed == page.bleed_pt
                    && last.min_bleed == page.min_bleed_pt =>
            {
                last.count += 1;
            }
            _ => formats.push(disk::DiskFormat {
                count: 1,
                width: page.trim_width_pt,
                height: page.trim_height_pt,
                bleed: page.bleed_pt,
                min_bleed: page.min_bleed_pt,
            }),
        }
    }
    disk::DiskSource {
        path: source.relative_path.clone(),
        absolute_path: source.absolute_path.clone(),
        modified: source
            .stamp
            .and_then(|s| s.modified)
            .and_then(disk::date_text),
        size: source.stamp.and_then(|s| s.size),
        sha256: source.digest.clone(),
        pages: formats,
        output_intent: source.output_intent.clone(),
    }
}

fn runs(pages: &[ProjectPage]) -> Vec<disk::DiskRun> {
    let mut runs: Vec<disk::DiskRun> = Vec::new();
    for entry in pages {
        match *entry {
            ProjectPage::Blank => match runs.last_mut() {
                Some(disk::DiskRun {
                    blank: Some(count), ..
                }) => *count += 1,
                _ => runs.push(disk::DiskRun {
                    blank: Some(1),
                    ..Default::default()
                }),
            },
            ProjectPage::Page { file, page } => {
                let (file, page) = (file as i64, page as i64);
                match runs.last_mut() {
                    Some(run) if run.file == Some(file) && run.last == Some(page - 1) => {
                        run.last = Some(page);
                    }
                    _ => runs.push(disk::DiskRun {
                        file: Some(file),
                        first: Some(page),
                        last: Some(page),
                        blank: None,
                    }),
                }
            }
        }
    }
    runs
}

#[cfg(test)]
mod tests;
