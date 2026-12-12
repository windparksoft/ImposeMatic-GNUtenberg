// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::time::Duration;

use imposematic_core::i18n;
use imposematic_core::links::{
    FORMAT_TOLERANCE_MM, PageDeviation, PageInfo, ReferenceGeometry, deviations, moving_elements,
    reference_geometry,
};
use imposematic_core::pdf::{SourceInfo, inspect_source};
use imposematic_core::profiles::{
    compare_names, differing_print_conditions, print_condition_notice,
};
use imposematic_core::project::{
    FileStamp, Project, ProjectOutputIntent, ProjectPage, ProjectSettings, ProjectSource,
    STAMP_TOLERANCE, file_digest, file_is_unchanged, normalize_path, portable_path, relative_path,
};
use imposematic_core::{BleedMode, DocumentInfo, MM_TO_PT, PageLink};

use crate::texts as t;

const UNDO_LIMIT: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RowId(u64);

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: RowId,
    pub link: PageLink,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SourceState {
    Current,
    Changed,
    Missing,
    Unreadable(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub info: SourceInfo,
    pub stamp: Option<FileStamp>,
    pub state: SourceState,
    pub digest: Option<String>,
    pub restored: bool,
    pub token: u64,
}

impl Source {
    fn read(path: &Path) -> Result<Source, String> {
        let stamp = FileStamp::current(path);
        let info = inspect_source(path).map_err(|e| e.to_string())?;
        Ok(Source {
            info,
            stamp,
            state: SourceState::Current,
            digest: None,
            restored: false,
            token: 0,
        })
    }

    fn tolerance(&self) -> Duration {
        if self.restored {
            STAMP_TOLERANCE
        } else {
            Duration::ZERO
        }
    }

    fn is_readable(&self) -> bool {
        matches!(self.state, SourceState::Current | SourceState::Changed)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkSnapshot {
    links: Vec<PageLink>,
    tokens: Vec<(PathBuf, u64)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    None,
    Hint,
    Warning,
    Error,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Status {
    pub items: Vec<(Severity, String)>,
}

impl Status {
    pub fn severity(&self) -> Severity {
        self.items
            .iter()
            .map(|(s, _)| *s)
            .max()
            .unwrap_or(Severity::None)
    }

    pub fn tooltip(&self) -> String {
        self.items
            .iter()
            .map(|(_, text)| text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn add(&mut self, severity: Severity, text: String) {
        self.items.push((severity, text));
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageCountChange {
    pub path: PathBuf,
    pub before: usize,
    pub after: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelinkError {
    PageCount {
        old: PathBuf,
        new: PathBuf,
        before: usize,
        after: usize,
    },
    Unreadable(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Relinked {
    Moved { siblings: Vec<PathBuf> },
    SameFile,
}

#[derive(Debug, Clone, Default)]
pub struct RefreshPlan {
    pub only: Option<PathBuf>,
    updates: Vec<(PathBuf, Source)>,
    pub shrunk: Vec<PageCountChange>,
    pub grown: Vec<PageCountChange>,
    pub missing: Vec<PathBuf>,
    pub changes: Vec<(PathBuf, Vec<String>)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
    pub warning: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPagesOffer {
    pub path: PathBuf,
    pub pages: Vec<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Load,
    Add,
    InsertBlank,
    Remove,
    Duplicate,
    Move,
    Relink,
    Clear,
    InsertNewPages,
}

impl Action {
    pub fn title(self) -> String {
        match self {
            Action::Load => t::undo_load(),
            Action::Add => t::undo_add(),
            Action::InsertBlank => t::undo_insert_blank(),
            Action::Remove => t::undo_remove(),
            Action::Duplicate => t::undo_duplicate(),
            Action::Move => t::undo_move(),
            Action::Relink => t::undo_relink(),
            Action::Clear => t::undo_clear(),
            Action::InsertNewPages => t::undo_insert_new_pages(),
        }
    }
}

#[derive(Debug, Clone)]
struct Step {
    rows: Vec<Row>,
    selection: BTreeSet<RowId>,
    action: Action,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClickModifiers {
    pub toggle: bool,
    pub range: bool,
}

#[derive(Debug, Default)]
pub struct LinkStore {
    rows: Vec<Row>,
    sources: HashMap<PathBuf, Source>,
    selection: BTreeSet<RowId>,
    anchor: Option<RowId>,
    reference: Option<ReferenceGeometry>,
    notice: Option<Notice>,
    new_pages: HashMap<PathBuf, RangeInclusive<usize>>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    next_id: u64,
    next_token: u64,
    revision: u64,
    content_revision: u64,
}

impl LinkStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn page_links(&self) -> Vec<PageLink> {
        self.rows.iter().map(|r| r.link.clone()).collect()
    }

    pub fn source(&self, path: &Path) -> Option<&Source> {
        self.sources.get(path)
    }

    pub fn row(&self, id: RowId) -> Option<&Row> {
        self.rows.iter().find(|r| r.id == id)
    }

    pub fn selection(&self) -> &BTreeSet<RowId> {
        &self.selection
    }

    pub fn reference(&self) -> Option<&ReferenceGeometry> {
        self.reference.as_ref()
    }

    pub fn notice(&self) -> Option<&Notice> {
        self.notice.as_ref()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn content_revision(&self) -> u64 {
        self.content_revision
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    #[cfg(test)]
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo_action(&self) -> Option<Action> {
        self.undo.last().map(|s| s.action)
    }

    #[cfg(test)]
    pub fn redo_action(&self) -> Option<Action> {
        self.redo.last().map(|s| s.action)
    }

    pub fn linked_files(&self) -> Vec<PathBuf> {
        imposematic_core::links::linked_files(&self.page_links())
    }

    pub fn primary_file(&self) -> Option<&Path> {
        self.rows.iter().find_map(|r| r.link.path())
    }

    pub fn title(&self) -> Option<String> {
        let files = self.linked_files();
        let Some(first) = files.first() else {
            return (!self.rows.is_empty()).then(t::only_blank_pages);
        };
        let name = file_name(first);
        Some(if files.len() == 1 {
            name
        } else {
            t::file_and_more(&name, files.len() - 1)
        })
    }

    pub fn is_plain(&self) -> bool {
        let Some(path) = self.primary_file() else {
            return self.rows.is_empty();
        };
        let Some(count) = self.sources.get(path).map(|s| s.info.page_count()) else {
            return false;
        };
        self.page_links() == PageLink::all_pages(path, count)
    }

    pub fn page_info(&self, link: &PageLink) -> Option<PageInfo> {
        let PageLink::Page { path, page } = link else {
            return None;
        };
        let info = &self.sources.get(path)?.info;
        info.pages.get(page.checked_sub(1)?).copied()
    }

    pub fn document_info(&self) -> Option<DocumentInfo> {
        let reference = self.reference?;
        Some(DocumentInfo {
            page_count: self.rows.len(),
            detected_bleed_mm: reference.auto_bleed_mm(),
            trim_size_mm: reference.trim_size_mm(),
        })
    }

    pub fn status(&self, row: &Row, mode: BleedMode) -> Status {
        let mut status = Status::default();
        let PageLink::Page { path, page } = &row.link else {
            return status;
        };
        let Some(source) = self.sources.get(path) else {
            return status;
        };
        match &source.state {
            SourceState::Missing => {
                status.add(
                    Severity::Error,
                    t::file_not_found(&path.display().to_string()),
                );
                return status;
            }
            SourceState::Unreadable(reason) => {
                status.add(Severity::Error, reason.clone());
                return status;
            }
            SourceState::Changed => status.add(Severity::Warning, t::file_changed()),
            SourceState::Current => {}
        }
        let Some(info) = self.page_info(&row.link) else {
            status.add(
                Severity::Error,
                t::page_gone(*page, source.info.page_count()),
            );
            return status;
        };
        let Some(reference) = &self.reference else {
            return status;
        };
        for deviation in deviations(&info, reference, mode) {
            match deviation {
                PageDeviation::Format { scale } => {
                    let (w, h) = reference.trim_size_mm();
                    status.add(
                        Severity::Warning,
                        t::page_size_differs(
                            &mm_text(info.width_mm()),
                            &mm_text(info.height_mm()),
                            &mm_text(w),
                            &mm_text(h),
                            &percent_text(scale),
                        ),
                    );
                }
                PageDeviation::BleedMissing { have_mm, need_mm } => status.add(
                    Severity::Hint,
                    t::bleed_differs(&mm_text(have_mm), &mm_text(need_mm)),
                ),
            }
        }
        status
    }

    fn files_where(&self, matches: impl Fn(&SourceState) -> bool) -> Vec<PathBuf> {
        self.linked_files()
            .into_iter()
            .filter(|p| self.sources.get(p).is_some_and(|s| matches(&s.state)))
            .collect()
    }

    pub fn missing_files(&self) -> Vec<PathBuf> {
        self.files_where(|s| *s == SourceState::Missing)
    }

    pub fn changed_files(&self) -> Vec<PathBuf> {
        self.files_where(|s| *s == SourceState::Changed)
    }

    pub fn unreadable_files(&self) -> Vec<PathBuf> {
        self.files_where(|s| matches!(s, SourceState::Unreadable(_)))
    }

    pub fn missing_page_count(&self) -> usize {
        self.rows
            .iter()
            .filter(|row| {
                row.link
                    .path()
                    .and_then(|p| self.sources.get(p))
                    .is_some_and(Source::is_readable)
                    && self.page_info(&row.link).is_none()
            })
            .count()
    }

    pub fn blocking_summary(&self) -> Option<String> {
        let names = |paths: Vec<PathBuf>| paths.iter().map(|p| file_name(p)).collect::<Vec<_>>();
        let mut parts = Vec::new();
        let missing = self.missing_files();
        if !missing.is_empty() {
            parts.push(t::not_found(&names(missing)));
        }
        let unreadable = self.unreadable_files();
        if !unreadable.is_empty() {
            parts.push(t::not_readable(&names(unreadable)));
        }
        let pages = self.missing_page_count();
        if pages > 0 {
            parts.push(t::rows_without_page(pages));
        }
        (!parts.is_empty()).then(|| parts.join(" · "))
    }

    pub fn profile_notice(&self) -> Option<String> {
        let files = self.linked_files();
        let groups = differing_print_conditions(files.iter().map(|path| {
            let intent = self
                .sources
                .get(path)
                .and_then(|s| s.info.output_intent.clone());
            (path, intent)
        }))?;
        Some(print_condition_notice(&groups))
    }

    pub fn new_page_offers(&self) -> Vec<NewPagesOffer> {
        if self.new_pages.is_empty() {
            return Vec::new();
        }
        self.linked_files()
            .into_iter()
            .filter_map(|path| {
                let range = self.new_pages.get(&path)?;
                let count = self.sources.get(&path)?.info.page_count();
                let linked: BTreeSet<usize> = self
                    .rows
                    .iter()
                    .filter(|r| r.link.path() == Some(path.as_path()))
                    .filter_map(|r| r.link.source_page())
                    .collect();
                let pages: Vec<usize> = range
                    .clone()
                    .filter(|p| *p <= count && !linked.contains(p))
                    .collect();
                (!pages.is_empty()).then_some(NewPagesOffer { path, pages })
            })
            .collect()
    }

    pub fn display(&self, row: &Row, mode: BleedMode) -> RowDisplay {
        let status = self.status(row, mode);
        let dash = || "–".to_string();
        let PageLink::Page { path, page } = &row.link else {
            let (width, height) = self
                .reference
                .as_ref()
                .map(|r| r.trim_size_mm())
                .map_or_else(|| (dash(), dash()), |(w, h)| (mm_text(w), mm_text(h)));
            return RowDisplay {
                file: t::blank_page(),
                width,
                height,
                blank: true,
                ..RowDisplay::default()
            };
        };
        let info = self.page_info(&row.link);
        let state = self.sources.get(path).map(|s| &s.state);
        let size_differs = match (&info, &self.reference) {
            (Some(info), Some(reference)) => deviations(info, reference, mode)
                .iter()
                .any(|d| matches!(d, PageDeviation::Format { .. })),
            _ => false,
        };
        RowDisplay {
            file: file_name(path),
            page: page.to_string(),
            width: info.map_or_else(dash, |i| mm_text(i.width_mm())),
            height: info.map_or_else(dash, |i| mm_text(i.height_mm())),
            bleed: info.map_or_else(dash, |i| {
                let text = bleed_text(&i);
                text.strip_suffix(" mm").map_or(text.clone(), str::to_owned)
            }),
            severity: status.severity(),
            tooltip: status.tooltip(),
            broken: matches!(
                state,
                Some(SourceState::Missing | SourceState::Unreadable(_))
            ) || info.is_none(),
            blank: false,
            size_differs,
        }
    }

    fn new_id(&mut self) -> RowId {
        self.next_id += 1;
        RowId(self.next_id)
    }

    fn make_row(&mut self, link: PageLink) -> Row {
        Row {
            id: self.new_id(),
            link,
        }
    }

    fn set_rows(&mut self, rows: Vec<Row>, action: Action) -> bool {
        if rows == self.rows {
            return false;
        }
        let old = std::mem::replace(&mut self.rows, rows);
        self.undo.push(Step {
            rows: old,
            selection: self.selection.clone(),
            action,
        });
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.changed_rows();
        true
    }

    fn changed_rows(&mut self) {
        let ids: BTreeSet<RowId> = self.rows.iter().map(|r| r.id).collect();
        self.selection.retain(|id| ids.contains(id));
        if self.anchor.is_some_and(|a| !ids.contains(&a)) {
            self.anchor = None;
        }
        self.notice = None;
        self.rebuild();
    }

    fn rebuild(&mut self) {
        let pages: Vec<PageInfo> = self
            .rows
            .iter()
            .filter_map(|r| self.page_info(&r.link))
            .collect();
        self.reference = reference_geometry(&pages);
        self.revision += 1;
    }

    pub fn undo(&mut self) -> bool {
        let Some(step) = self.undo.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.rows, step.rows);
        self.redo.push(Step {
            rows: current,
            selection: std::mem::replace(&mut self.selection, step.selection),
            action: step.action,
        });
        self.changed_rows();
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(step) = self.redo.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.rows, step.rows);
        self.undo.push(Step {
            rows: current,
            selection: std::mem::replace(&mut self.selection, step.selection),
            action: step.action,
        });
        self.changed_rows();
        true
    }

    fn current_source(&self, path: &Path) -> Result<(Source, bool), String> {
        let stamp = FileStamp::current(path);
        if let Some(known) = self.sources.get(path)
            && known.state == SourceState::Current
            && stamp.is_some()
            && known.stamp == stamp
        {
            return Ok((known.clone(), false));
        }
        Source::read(path).map(|s| (s, true))
    }

    fn new_token(&mut self) -> u64 {
        self.next_token += 1;
        self.next_token
    }

    fn remember(&mut self, path: &Path, mut source: Source) {
        source.token = self.new_token();
        self.sources.insert(path.to_path_buf(), source);
        self.content_revision += 1;
    }

    fn rows_for(&mut self, paths: &[PathBuf]) -> (Vec<Row>, Vec<String>) {
        let mut rows = Vec::new();
        let mut errors = Vec::new();
        for path in paths.iter().map(|p| standardized(p)) {
            match self.current_source(&path) {
                Ok((source, fresh)) => {
                    let count = source.info.page_count();
                    if fresh {
                        self.remember(&path, source);
                    }
                    for link in PageLink::all_pages(&path, count) {
                        let row = self.make_row(link);
                        rows.push(row);
                    }
                }
                Err(message) => errors.push(message),
            }
        }
        (rows, errors)
    }

    pub fn replace_all(&mut self, paths: &[PathBuf]) -> Vec<String> {
        let (rows, errors) = self.rows_for(paths);
        if rows.is_empty() && !errors.is_empty() {
            return errors;
        }
        self.new_pages.clear();
        self.set_rows(rows, Action::Load);
        self.selection.clear();
        self.anchor = None;
        errors
    }

    pub fn insert_files(&mut self, paths: &[PathBuf], index: Option<usize>) -> Vec<String> {
        let at = index.unwrap_or_else(|| self.insertion_index());
        let (new, errors) = self.rows_for(paths);
        if new.is_empty() {
            return errors;
        }
        let selection: BTreeSet<RowId> = new.iter().map(|r| r.id).collect();
        let mut rows = self.rows.clone();
        let at = at.min(rows.len());
        rows.splice(at..at, new);
        self.set_rows(rows, Action::Add);
        self.selection = selection;
        errors
    }

    pub fn insertion_index(&self) -> usize {
        self.rows
            .iter()
            .rposition(|r| self.selection.contains(&r.id))
            .map_or(self.rows.len(), |i| i + 1)
    }

    pub fn insert_blank(&mut self) {
        let at = self.insertion_index();
        let row = self.make_row(PageLink::Blank);
        let id = row.id;
        let mut rows = self.rows.clone();
        rows.insert(at, row);
        self.set_rows(rows, Action::InsertBlank);
        self.select_only(id);
    }

    pub fn remove(&mut self, ids: &BTreeSet<RowId>) {
        if ids.is_empty() {
            return;
        }
        let rows = self
            .rows
            .iter()
            .filter(|r| !ids.contains(&r.id))
            .cloned()
            .collect();
        self.set_rows(rows, Action::Remove);
    }

    pub fn remove_selection(&mut self) {
        let ids = self.selection.clone();
        self.remove(&ids);
    }

    pub fn duplicate(&mut self, ids: &BTreeSet<RowId>) {
        let Some(last) = self.rows.iter().rposition(|r| ids.contains(&r.id)) else {
            return;
        };
        let links: Vec<PageLink> = self
            .rows
            .iter()
            .filter(|r| ids.contains(&r.id))
            .map(|r| r.link.clone())
            .collect();
        let copies: Vec<Row> = links.into_iter().map(|l| self.make_row(l)).collect();
        let selection = copies.iter().map(|r| r.id).collect();
        let mut rows = self.rows.clone();
        rows.splice(last + 1..last + 1, copies);
        self.set_rows(rows, Action::Duplicate);
        self.selection = selection;
    }

    pub fn duplicate_selection(&mut self) {
        let ids = self.selection.clone();
        self.duplicate(&ids);
    }

    pub fn move_rows(&mut self, ids: &BTreeSet<RowId>, destination: usize) {
        let indices: Vec<usize> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| ids.contains(&r.id))
            .map(|(i, _)| i)
            .collect();
        if indices.is_empty() {
            return;
        }
        let rows = moving_elements(&self.rows, &indices, destination);
        self.set_rows(rows, Action::Move);
        self.selection = ids.clone();
    }

    pub fn clear(&mut self) {
        self.new_pages.clear();
        self.set_rows(Vec::new(), Action::Clear);
    }

    pub fn relink(&mut self, old: &Path, new: &Path) -> Result<Relinked, RelinkError> {
        let target = standardized(new);
        if is_same_file(old, &target) {
            return Ok(Relinked::SameFile);
        }
        let (source, fresh) = self
            .current_source(&target)
            .map_err(RelinkError::Unreadable)?;
        if let Some(before) = self.sources.get(old).map(|s| s.info.page_count())
            && source.info.page_count() != before
        {
            return Err(RelinkError::PageCount {
                old: old.to_path_buf(),
                new: target,
                before,
                after: source.info.page_count(),
            });
        }
        if fresh {
            self.remember(&target, source);
        }
        let mut moved: HashMap<PathBuf, PathBuf> = HashMap::new();
        moved.insert(old.to_path_buf(), target.clone());
        let mut siblings = Vec::new();
        self.check_links();
        if self
            .sources
            .get(old)
            .is_some_and(|s| s.state == SourceState::Missing)
            && let Some(folder) = target.parent()
        {
            for missing in self.missing_files() {
                if missing == old {
                    continue;
                }
                let Some(name) = missing.file_name() else {
                    continue;
                };
                let candidate = standardized(&folder.join(name));
                let expected = self.sources.get(&missing).map(|s| s.info.page_count());
                let Ok((found, fresh)) = self.current_source(&candidate) else {
                    continue;
                };
                if Some(found.info.page_count()) != expected {
                    continue;
                }
                if fresh {
                    self.remember(&candidate, found);
                }
                moved.insert(missing, candidate.clone());
                siblings.push(candidate);
            }
        }
        let rows = self
            .rows
            .iter()
            .map(|row| match &row.link {
                PageLink::Page { path, page } if moved.contains_key(path) => Row {
                    id: row.id,
                    link: PageLink::Page {
                        path: moved[path].clone(),
                        page: *page,
                    },
                },
                _ => row.clone(),
            })
            .collect();
        self.set_rows(rows, Action::Relink);
        if !siblings.is_empty() {
            let names: Vec<String> = siblings.iter().map(|p| file_name(p)).collect();
            self.notice = Some(Notice {
                text: t::siblings_linked(&names),
                warning: false,
            });
        }
        Ok(Relinked::Moved { siblings })
    }

    pub fn insert_new_pages(&mut self, path: &Path) {
        let Some(offer) = self.new_page_offers().into_iter().find(|o| o.path == path) else {
            return;
        };
        let at = self
            .rows
            .iter()
            .rposition(|r| r.link.path() == Some(path))
            .map_or(self.rows.len(), |i| i + 1);
        let new: Vec<Row> = offer
            .pages
            .iter()
            .map(|&page| {
                self.make_row(PageLink::Page {
                    path: path.to_path_buf(),
                    page,
                })
            })
            .collect();
        let selection = new.iter().map(|r| r.id).collect();
        let mut rows = self.rows.clone();
        rows.splice(at..at, new);
        self.new_pages.remove(path);
        self.set_rows(rows, Action::InsertNewPages);
        self.selection = selection;
    }

    pub fn dismiss_new_pages(&mut self, path: &Path) {
        if self.new_pages.remove(path).is_some() {
            self.revision += 1;
        }
    }

    pub fn select_only(&mut self, id: RowId) {
        self.selection = BTreeSet::from([id]);
        self.anchor = Some(id);
    }

    pub fn select_all(&mut self) {
        self.selection = self.rows.iter().map(|r| r.id).collect();
    }

    pub fn clear_selection(&mut self) {
        self.selection.clear();
        self.anchor = None;
    }

    pub fn click(&mut self, id: RowId, modifiers: ClickModifiers) {
        let index = |id: RowId| self.rows.iter().position(|r| r.id == id);
        if modifiers.range
            && let Some(anchor) = self.anchor.and_then(index)
            && let Some(target) = index(id)
        {
            let (from, to) = (anchor.min(target), anchor.max(target));
            let span = self.rows[from..=to].iter().map(|r| r.id);
            if modifiers.toggle {
                self.selection.extend(span);
            } else {
                self.selection = span.collect();
            }
        } else if modifiers.toggle {
            if !self.selection.remove(&id) {
                self.selection.insert(id);
            }
            self.anchor = Some(id);
        } else {
            self.select_only(id);
        }
    }

    pub fn step_selection(&mut self, delta: isize, extend: bool) {
        if self.rows.is_empty() {
            return;
        }
        let positions: Vec<usize> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| self.selection.contains(&r.id))
            .map(|(i, _)| i)
            .collect();
        let target = match (positions.first(), positions.last()) {
            (Some(&first), Some(&last)) => {
                if delta < 0 {
                    first.saturating_sub(delta.unsigned_abs())
                } else {
                    (last + delta as usize).min(self.rows.len() - 1)
                }
            }
            _ if delta < 0 => self.rows.len() - 1,
            _ => 0,
        };
        let id = self.rows[target].id;
        if extend {
            self.selection.insert(id);
        } else {
            self.select_only(id);
        }
    }

    pub fn drag_ids(&self, id: RowId) -> BTreeSet<RowId> {
        if self.selection.contains(&id) {
            self.selection.clone()
        } else {
            BTreeSet::from([id])
        }
    }

    pub fn snapshot(&self) -> LinkSnapshot {
        let tokens = self
            .linked_files()
            .into_iter()
            .map(|path| {
                let token = self.sources.get(&path).map_or(0, |s| s.token);
                (path, token)
            })
            .collect();
        LinkSnapshot {
            links: self.page_links(),
            tokens,
        }
    }

    fn digest_for(&mut self, path: &Path) -> Option<String> {
        let source = self.sources.get(path)?;
        if let Some(digest) = &source.digest {
            return Some(digest.clone());
        }
        let stamp = source.stamp?;
        if FileStamp::current(path) != Some(stamp) {
            return None;
        }
        let digest = file_digest(path)?;
        if let Some(source) = self.sources.get_mut(path) {
            source.digest = Some(digest.clone());
        }
        Some(digest)
    }

    pub fn project_for(&mut self, settings: ProjectSettings, project_path: &Path) -> Project {
        let directory = standardized(project_path)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let files = self.linked_files();
        let index: HashMap<&Path, usize> = files
            .iter()
            .enumerate()
            .map(|(i, p)| (p.as_path(), i))
            .collect();
        let pages = self
            .rows
            .iter()
            .map(|row| match &row.link {
                PageLink::Page { path, page } => match index.get(path.as_path()) {
                    Some(&file) => ProjectPage::Page { file, page: *page },
                    None => ProjectPage::Blank,
                },
                PageLink::Blank => ProjectPage::Blank,
            })
            .collect();
        let mut sources = Vec::with_capacity(files.len());
        for path in &files {
            let known = self.sources.get(path);
            let stamp = known
                .filter(|s| !matches!(s.state, SourceState::Unreadable(_)))
                .and_then(|s| s.stamp);
            let (pages, output_intent) = known.map_or((Vec::new(), None), |s| {
                (
                    s.info.pages.clone(),
                    s.info
                        .output_intent
                        .as_ref()
                        .map(ProjectOutputIntent::from_info),
                )
            });
            let digest = stamp.and_then(|_| self.digest_for(path));
            sources.push(ProjectSource {
                relative_path: relative_path(path, &directory),
                absolute_path: portable_path(path),
                stamp,
                digest,
                pages,
                output_intent,
            });
        }
        Project {
            files: sources,
            pages,
            settings,
        }
    }

    pub fn restore(&mut self, project: &Project, project_dir: &Path) {
        let locations: Vec<PathBuf> = project
            .files
            .iter()
            .map(|f| f.location(project_dir))
            .collect();
        let mut sources = HashMap::new();
        for (saved, location) in project.files.iter().zip(&locations) {
            let token = self.new_token();
            sources.insert(
                location.clone(),
                Source {
                    info: SourceInfo {
                        pages: saved.pages.clone(),
                        output_intent: saved.output_intent.as_ref().map(|i| i.to_info()),
                        pdfx: None,
                    },
                    stamp: saved.stamp,
                    state: SourceState::Current,
                    digest: saved.digest.clone(),
                    restored: true,
                    token,
                },
            );
        }
        let rows = project
            .pages
            .iter()
            .map(|page| match *page {
                ProjectPage::Page { file, page } => PageLink::Page {
                    path: locations[file].clone(),
                    page,
                },
                ProjectPage::Blank => PageLink::Blank,
            })
            .map(|link| self.make_row(link))
            .collect();
        self.rows = rows;
        self.sources = sources;
        self.selection.clear();
        self.anchor = None;
        self.new_pages.clear();
        self.undo.clear();
        self.redo.clear();
        self.content_revision += 1;
        self.changed_rows();
        self.check_links();
    }

    pub fn check_links(&mut self) {
        let mut changed = false;
        for path in self.linked_files() {
            let Some(source) = self.sources.get(&path) else {
                continue;
            };
            let stamp = FileStamp::current(&path);
            let mut accept_stamp = None;
            let state = match stamp {
                None => SourceState::Missing,
                Some(stamp) if Some(stamp) != source.stamp => {
                    if source.state != SourceState::Changed
                        && file_is_unchanged(
                            &path,
                            &stamp,
                            source.stamp.as_ref(),
                            source.digest.as_deref(),
                            source.tolerance(),
                        )
                    {
                        accept_stamp = Some(stamp);
                        SourceState::Current
                    } else {
                        SourceState::Changed
                    }
                }
                Some(_) => match &source.state {
                    SourceState::Unreadable(_) => source.state.clone(),
                    _ => SourceState::Current,
                },
            };
            if state != source.state || accept_stamp.is_some() {
                let source = self.sources.get_mut(&path).expect("Quelle");
                if let Some(stamp) = accept_stamp {
                    source.stamp = Some(stamp);
                    source.restored = false;
                }
                if source.state != state {
                    source.state = state;
                    changed = true;
                }
            }
        }
        if changed {
            self.revision += 1;
        }
    }

    pub fn plan_refresh(&self, only: Option<&Path>) -> RefreshPlan {
        let mut plan = RefreshPlan {
            only: only.map(Path::to_path_buf),
            ..RefreshPlan::default()
        };
        for path in self.linked_files() {
            if only.is_some_and(|o| o != path) {
                continue;
            }
            let Some(known) = self.sources.get(&path) else {
                continue;
            };
            let Some(stamp) = FileStamp::current(&path) else {
                plan.missing.push(path);
                continue;
            };
            match inspect_source(&path) {
                Ok(info) => {
                    let same_content = Some(stamp) == known.stamp
                        || file_is_unchanged(
                            &path,
                            &stamp,
                            known.stamp.as_ref(),
                            known.digest.as_deref(),
                            known.tolerance(),
                        );
                    let (before, after) = (known.info.page_count(), info.page_count());
                    let change = PageCountChange {
                        path: path.clone(),
                        before,
                        after,
                    };
                    match after.cmp(&before) {
                        Ordering::Less => plan.shrunk.push(change),
                        Ordering::Greater => plan.grown.push(change),
                        Ordering::Equal => {}
                    }
                    let what = differences(&known.info, &info);
                    if !what.is_empty() {
                        plan.changes.push((path.clone(), what));
                    } else if !same_content {
                        plan.changes
                            .push((path.clone(), vec![t::content_changed()]));
                    }
                    plan.updates.push((
                        path,
                        Source {
                            info,
                            stamp: Some(stamp),
                            state: SourceState::Current,
                            digest: if same_content {
                                known.digest.clone()
                            } else {
                                None
                            },
                            restored: false,
                            token: if same_content { known.token } else { 0 },
                        },
                    ));
                }
                Err(error) => plan.updates.push((
                    path,
                    Source {
                        info: known.info.clone(),
                        stamp: Some(stamp),
                        state: SourceState::Unreadable(error.to_string()),
                        digest: None,
                        restored: false,
                        token: 0,
                    },
                )),
            }
        }
        plan
    }

    pub fn commit(&mut self, plan: RefreshPlan) {
        let notice = notice_for(&plan);
        for (path, mut source) in plan.updates {
            if source.token == 0 {
                source.token = self.new_token();
            }
            self.sources.insert(path, source);
        }
        for path in &plan.missing {
            if let Some(source) = self.sources.get_mut(path) {
                source.state = SourceState::Missing;
            }
        }
        for change in &plan.grown {
            let first = self
                .new_pages
                .get(&change.path)
                .map_or(change.before + 1, |r| *r.start());
            self.new_pages
                .insert(change.path.clone(), first..=change.after);
        }
        for change in &plan.shrunk {
            if let Some(range) = self.new_pages.get(&change.path).cloned() {
                if *range.start() <= change.after {
                    self.new_pages.insert(
                        change.path.clone(),
                        *range.start()..=(*range.end()).min(change.after),
                    );
                } else {
                    self.new_pages.remove(&change.path);
                }
            }
        }
        self.notice = notice;
        self.content_revision += 1;
        self.rebuild();
    }
}

fn differences(old: &SourceInfo, new: &SourceInfo) -> Vec<String> {
    let mut what = Vec::new();
    if new.page_count() != old.page_count() {
        what.push(t::page_count_now(new.page_count(), old.page_count()));
    }
    let format_tolerance = FORMAT_TOLERANCE_MM * MM_TO_PT;
    let bleed_tolerance = 0.05 * MM_TO_PT;
    let mut pairs = old.pages.iter().zip(&new.pages);
    if pairs.clone().any(|(a, b)| {
        (a.trim_width_pt - b.trim_width_pt).abs() > format_tolerance
            || (a.trim_height_pt - b.trim_height_pt).abs() > format_tolerance
    }) {
        what.push(t::page_size_changed());
    }
    if pairs.any(|(a, b)| (a.bleed_pt - b.bleed_pt).abs() > bleed_tolerance) {
        what.push(t::bleed_changed());
    }
    if new.output_intent != old.output_intent {
        what.push(t::profile_changed());
    }
    what
}

fn notice_for(plan: &RefreshPlan) -> Option<Notice> {
    if plan.changes.is_empty() {
        if let Some(only) = &plan.only {
            let current = plan
                .updates
                .iter()
                .any(|(p, s)| p == only && s.state == SourceState::Current);
            return current.then(|| Notice {
                text: t::updated_file_unchanged(&file_name(only)),
                warning: false,
            });
        }
        return Some(Notice {
            text: if plan.missing.is_empty() {
                t::updated_nothing_changed()
            } else {
                t::updated_where_reachable()
            },
            warning: false,
        });
    }
    let changes: Vec<(String, Vec<String>)> = plan
        .changes
        .iter()
        .map(|(path, what)| (file_name(path), what.clone()))
        .collect();
    Some(Notice {
        text: t::updated(&changes),
        warning: !plan.shrunk.is_empty(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowDisplay {
    pub file: String,
    pub page: String,
    pub width: String,
    pub height: String,
    pub bleed: String,
    pub severity: Severity,
    pub tooltip: String,
    pub broken: bool,
    pub blank: bool,
    pub size_differs: bool,
}

impl Default for RowDisplay {
    fn default() -> Self {
        let dash = "–".to_string();
        RowDisplay {
            file: String::new(),
            page: dash.clone(),
            width: dash.clone(),
            height: dash.clone(),
            bleed: dash,
            severity: Severity::None,
            tooltip: String::new(),
            broken: false,
            blank: false,
            size_differs: false,
        }
    }
}

pub fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

pub fn standardized(path: &Path) -> PathBuf {
    normalize_path(&std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()))
}

fn is_same_file(a: &Path, b: &Path) -> bool {
    a == b
        || match (a.canonicalize(), b.canonicalize()) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        }
}

pub fn sorted_by_name(mut paths: Vec<PathBuf>) -> Vec<PathBuf> {
    paths.sort_by(|a, b| compare_names(&file_name(a), &file_name(b)));
    paths
}

pub fn is_pdf(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

pub fn mm_text(value: f64) -> String {
    i18n::short_decimal((value * 10.0).round() / 10.0)
}

pub fn bleed_text(info: &PageInfo) -> String {
    let max = info.bleed_mm();
    let min = info.min_bleed_pt / MM_TO_PT;
    if max - min > 0.1 {
        format!("{}–{} mm", mm_text(min), mm_text(max))
    } else {
        format!("{} mm", mm_text(max))
    }
}

pub fn percent_text(factor: f64) -> String {
    t::percent_text(&i18n::decimal(factor * 100.0, 1))
}

pub fn page_list_text(pages: &[usize]) -> String {
    let mut sorted = pages.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut parts: Vec<String> = Vec::new();
    let mut run: Option<(usize, usize)> = None;
    let close = |run: Option<(usize, usize)>, parts: &mut Vec<String>| {
        if let Some((start, end)) = run {
            parts.push(if start == end {
                start.to_string()
            } else {
                format!("{start}–{end}")
            });
        }
    };
    for page in sorted {
        run = match run {
            Some((start, end)) if page == end + 1 => Some((start, page)),
            other => {
                close(other, &mut parts);
                Some((page, page))
            }
        };
    }
    close(run, &mut parts);
    parts.join(", ")
}

pub fn drop_index(pointer_y: f32, top: f32, row_height: f32, count: usize) -> usize {
    if row_height <= 0.0 {
        return count;
    }
    let slot = ((pointer_y - top) / row_height).round();
    if slot.is_nan() || slot <= 0.0 {
        0
    } else {
        (slot as usize).min(count)
    }
}

pub fn move_changes_order(store: &LinkStore, ids: &BTreeSet<RowId>, destination: usize) -> bool {
    let indices: Vec<usize> = store
        .rows
        .iter()
        .enumerate()
        .filter(|(_, r)| ids.contains(&r.id))
        .map(|(i, _)| i)
        .collect();
    moving_elements(&store.rows, &indices, destination) != store.rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use imposematic_core::i18n::{Language, with_language_override};
    use imposematic_core::sample::{self, SampleSpec};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> TempDir {
            let dir = std::env::temp_dir()
                .join(format!("imposematic-links-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }

        fn pdf(&self, name: &str, spec: SampleSpec) -> PathBuf {
            let path = self.0.join(name);
            sample::write(&spec, &path).unwrap();
            path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn pages(count: usize) -> SampleSpec {
        SampleSpec {
            pages: count,
            ..SampleSpec::default()
        }
    }

    fn de<T>(body: impl FnOnce() -> T) -> T {
        with_language_override(Language::De, body)
    }

    fn order(store: &LinkStore) -> String {
        store
            .rows()
            .iter()
            .map(|r| match &r.link {
                PageLink::Page { path, page } => {
                    format!("{}{page}", file_name(path).trim_end_matches(".pdf"))
                }
                PageLink::Blank => "leer".to_string(),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn ids(store: &LinkStore, positions: &[usize]) -> BTreeSet<RowId> {
        positions.iter().map(|&i| store.rows()[i].id).collect()
    }

    fn selected(store: &LinkStore) -> Vec<usize> {
        store
            .rows()
            .iter()
            .enumerate()
            .filter(|(_, r)| store.selection().contains(&r.id))
            .map(|(i, _)| i)
            .collect()
    }

    #[test]
    fn edit_and_undo() {
        de(|| {
            let dir = TempDir::new("edit");
            let a = dir.pdf("a.pdf", pages(4));
            let b = dir.pdf("b.pdf", pages(2));
            let mut store = LinkStore::new();
            assert!(store.is_plain());
            assert_eq!(store.title(), None);
            assert!(store.replace_all(std::slice::from_ref(&a)).is_empty());
            assert_eq!(order(&store), "a1 a2 a3 a4");
            assert!(store.is_plain());
            assert_eq!(store.title().as_deref(), Some("a.pdf"));
            assert_eq!(store.undo_action(), Some(Action::Load));

            store.select_only(store.rows()[1].id);
            assert!(
                store
                    .insert_files(std::slice::from_ref(&b), None)
                    .is_empty()
            );
            assert_eq!(order(&store), "a1 a2 b1 b2 a3 a4");
            assert_eq!(selected(&store), [2, 3]);
            assert!(!store.is_plain());
            assert_eq!(store.title().as_deref(), Some("a.pdf + 1 weitere"));
            assert_eq!(store.linked_files(), [a.clone(), b.clone()]);

            store.insert_blank();
            assert_eq!(order(&store), "a1 a2 b1 b2 leer a3 a4");
            assert_eq!(selected(&store), [4]);

            let moving = ids(&store, &[0, 4]);
            assert!(move_changes_order(&store, &moving, 7));
            store.move_rows(&moving, 7);
            assert_eq!(order(&store), "a2 b1 b2 a3 a4 a1 leer");
            assert_eq!(selected(&store), [5, 6]);
            assert_eq!(store.undo_action(), Some(Action::Move));
            let single = ids(&store, &[2]);
            assert!(!move_changes_order(&store, &single, 3));

            store.duplicate_selection();
            assert_eq!(order(&store), "a2 b1 b2 a3 a4 a1 leer a1 leer");
            assert_eq!(selected(&store), [7, 8]);

            store.remove(&ids(&store, &[0, 1]));
            assert_eq!(order(&store), "b2 a3 a4 a1 leer a1 leer");
            assert_eq!(selected(&store), [5, 6]);

            assert!(store.undo());
            assert_eq!(order(&store), "a2 b1 b2 a3 a4 a1 leer a1 leer");
            assert_eq!(store.redo_action(), Some(Action::Remove));
            assert!(store.undo());
            assert_eq!(order(&store), "a2 b1 b2 a3 a4 a1 leer");
            assert_eq!(selected(&store), [5, 6]);
            assert!(store.undo());
            assert_eq!(order(&store), "a1 a2 b1 b2 leer a3 a4");
            assert!(store.redo());
            assert_eq!(order(&store), "a2 b1 b2 a3 a4 a1 leer");
            assert_eq!(store.undo_action(), Some(Action::Move));
            assert_eq!(store.redo_action(), Some(Action::Duplicate));
            store.insert_blank();
            assert!(!store.can_redo());

            store.clear();
            assert!(store.is_empty());
            assert_eq!(store.undo_action(), Some(Action::Clear));
            assert!(store.undo());
            assert_eq!(store.len(), 8);
            while store.undo() {}
            assert!(store.is_empty());
            assert!(store.redo());
            assert_eq!(order(&store), "a1 a2 a3 a4");

            let mut blanks = LinkStore::new();
            blanks.insert_blank();
            assert_eq!(blanks.title().as_deref(), Some("Nur Leerseiten"));
            assert_eq!(blanks.document_info(), None);
            assert!(!blanks.is_plain());
            assert_eq!(Action::Move.title(), "Verschieben");
        });
    }

    #[test]
    fn errors_when_adding() {
        de(|| {
            let dir = TempDir::new("errors");
            let a = dir.pdf("a.pdf", pages(2));
            let broken = dir.0.join("kaputt.pdf");
            std::fs::write(&broken, b"kein PDF").unwrap();
            let mut store = LinkStore::new();
            let errors = store.replace_all(&[broken.clone(), a.clone()]);
            assert_eq!(errors.len(), 1);
            assert_eq!(order(&store), "a1 a2");
            let errors = store.replace_all(std::slice::from_ref(&broken));
            assert_eq!(errors.len(), 1);
            assert_eq!(order(&store), "a1 a2");
            assert_eq!(store.undo_action(), Some(Action::Load));
            let detour = dir.0.join(".").join("a.pdf");
            store.insert_files(&[detour], Some(0));
            assert_eq!(store.linked_files().len(), 1);
        });
    }

    #[test]
    fn selection() {
        let mut store = LinkStore::new();
        for _ in 0..6 {
            store.insert_blank();
        }
        store.clear_selection();
        let all: Vec<RowId> = store.rows().iter().map(|r| r.id).collect();
        let id = |i: usize| all[i];
        store.click(id(1), ClickModifiers::default());
        store.click(
            id(4),
            ClickModifiers {
                range: true,
                ..Default::default()
            },
        );
        assert_eq!(selected(&store), [1, 2, 3, 4]);
        store.click(
            id(2),
            ClickModifiers {
                toggle: true,
                ..Default::default()
            },
        );
        assert_eq!(selected(&store), [1, 3, 4]);
        assert_eq!(store.drag_ids(id(3)).len(), 3);
        assert_eq!(store.drag_ids(id(0)), BTreeSet::from([id(0)]));
        store.step_selection(1, false);
        assert_eq!(selected(&store), [5]);
        store.step_selection(1, false);
        assert_eq!(selected(&store), [5]);
        store.step_selection(-2, true);
        assert_eq!(selected(&store), [3, 5]);
        store.select_all();
        assert_eq!(store.selection().len(), 6);
        assert_eq!(store.insertion_index(), 6);
        store.clear_selection();
        store.step_selection(-1, false);
        assert_eq!(selected(&store), [5]);
        store.select_only(id(1));
        assert_eq!(store.insertion_index(), 2);
    }

    #[test]
    fn drop_positions() {
        assert_eq!(drop_index(90.0, 100.0, 24.0, 5), 0);
        assert_eq!(drop_index(111.0, 100.0, 24.0, 5), 0);
        assert_eq!(drop_index(113.0, 100.0, 24.0, 5), 1);
        assert_eq!(drop_index(150.0, 100.0, 24.0, 5), 2);
        assert_eq!(drop_index(1000.0, 100.0, 24.0, 5), 5);
        assert_eq!(drop_index(f32::NAN, 100.0, 24.0, 5), 0);
        assert_eq!(drop_index(150.0, 100.0, 0.0, 5), 5);
    }

    #[test]
    fn texts_for_numbers() {
        de(|| {
            assert_eq!(mm_text(148.0), "148");
            assert_eq!(mm_text(148.04), "148");
            assert_eq!(mm_text(148.46), "148,5");
            assert_eq!(page_list_text(&[7, 3, 8, 9, 17, 18]), "3, 7–9, 17–18");
            assert_eq!(page_list_text(&[5]), "5");
            assert_eq!(percent_text(0.987), "98,7 %");
            let info = PageInfo {
                trim_width_pt: 0.0,
                trim_height_pt: 0.0,
                bleed_pt: 3.0 * MM_TO_PT,
                min_bleed_pt: 0.0,
            };
            assert_eq!(bleed_text(&info), "0–3 mm");
        });
        with_language_override(Language::En, || {
            assert_eq!(mm_text(148.46), "148.5");
            assert_eq!(percent_text(0.987), "98.7%");
        });
        let names = sorted_by_name(vec![
            PathBuf::from("/x/Kapitel 10.pdf"),
            PathBuf::from("/y/kapitel 2.pdf"),
            PathBuf::from("/x/Anhang.pdf"),
        ]);
        assert_eq!(
            names.iter().map(|p| file_name(p)).collect::<Vec<_>>(),
            ["Anhang.pdf", "kapitel 2.pdf", "Kapitel 10.pdf"]
        );
        assert!(is_pdf(Path::new("a.PDF")));
        assert!(!is_pdf(Path::new("a.impo")));
    }

    #[test]
    fn deviations_and_display() {
        de(|| {
            let dir = TempDir::new("deviations");
            let a5 = dir.pdf(
                "a5.pdf",
                SampleSpec {
                    pages: 3,
                    bleed_mm: 3.0,
                    ..SampleSpec::default()
                },
            );
            let plain = dir.pdf("ohne.pdf", pages(1));
            let a4 = dir.pdf(
                "a4.pdf",
                SampleSpec {
                    pages: 1,
                    width_mm: 210.0,
                    height_mm: 297.0,
                    bleed_mm: 3.0,
                    ..SampleSpec::default()
                },
            );
            let mut store = LinkStore::new();
            store.replace_all(&[a5, plain, a4]);
            store.insert_blank();
            let reference = store.reference().unwrap();
            assert!((reference.trim_size_mm().0 - 148.0).abs() < 0.01);
            assert!((reference.auto_bleed_mm() - 3.0).abs() < 0.01);
            let info = store.document_info().unwrap();
            assert_eq!(info.page_count, 6);

            let rows = store.rows().to_vec();
            let first = store.display(&rows[0], BleedMode::Auto);
            assert_eq!(first.file, "a5.pdf");
            assert_eq!(first.page, "1");
            assert_eq!(first.width, "148");
            assert_eq!(first.height, "210");
            assert_eq!(first.bleed, "3");
            assert!(!first.size_differs);
            assert_eq!(first.severity, Severity::None);
            assert!(!first.broken);

            let no_bleed = store.status(&rows[3], BleedMode::Auto);
            assert_eq!(no_bleed.severity(), Severity::Hint);
            assert_eq!(no_bleed.tooltip(), "Anschnitt 0 mm statt 3 mm.");
            assert_eq!(
                store.status(&rows[3], BleedMode::Off).severity(),
                Severity::None
            );

            assert!(store.display(&rows[4], BleedMode::Auto).size_differs);
            let bigger = store.status(&rows[4], BleedMode::Auto);
            assert_eq!(bigger.severity(), Severity::Warning);
            assert_eq!(
                bigger.items[0].1,
                "Seitenformat 210 × 297 mm statt 148 × 210 mm, wird auf 70,5 % eingepasst."
            );
            assert_eq!(bigger.items[1].1, "Anschnitt 2,1 mm statt 3 mm.");

            let blank = store.display(&rows[5], BleedMode::Auto);
            assert!(blank.blank);
            assert_eq!(blank.file, "Leerseite");
            assert_eq!(blank.page, "–");
            assert_eq!(
                (blank.width.as_str(), blank.height.as_str()),
                ("148", "210")
            );
            assert_eq!(store.blocking_summary(), None);
        });
    }

    #[test]
    fn file_state_and_refresh() {
        de(|| {
            let dir = TempDir::new("refresh");
            let a = dir.pdf("a.pdf", pages(4));
            let b = dir.pdf("b.pdf", pages(2));
            let mut store = LinkStore::new();
            store.replace_all(&[a.clone(), b.clone()]);
            store.check_links();
            assert!(store.changed_files().is_empty());

            dir.pdf("a.pdf", pages(6));
            store.check_links();
            assert_eq!(store.changed_files(), std::slice::from_ref(&a));
            assert_eq!(
                store
                    .status(&store.rows()[0].clone(), BleedMode::Auto)
                    .items[0],
                (
                    Severity::Warning,
                    "Die Datei wurde geändert. „Aktualisieren“ liest die Datei neu ein."
                        .to_string()
                )
            );
            let plan = store.plan_refresh(None);
            assert!(plan.shrunk.is_empty());
            assert_eq!(plan.grown.len(), 1);
            let before = store.content_revision();
            store.commit(plan);
            assert!(store.content_revision() > before);
            assert!(store.changed_files().is_empty());
            assert_eq!(order(&store), "a1 a2 a3 a4 b1 b2");
            assert_eq!(
                store.notice().unwrap().text,
                "Aktualisiert. „a.pdf“: jetzt 6 statt 4 Seiten."
            );
            assert!(!store.notice().unwrap().warning);
            let offers = store.new_page_offers();
            assert_eq!(
                offers,
                [NewPagesOffer {
                    path: a.clone(),
                    pages: vec![5, 6]
                }]
            );
            assert_eq!(
                t::new_pages("a.pdf", 2, &page_list_text(&offers[0].pages)),
                "„a.pdf“ hat 2 neue Seiten (5–6), die noch nicht in der Liste stehen."
            );
            store.insert_new_pages(&a);
            assert_eq!(order(&store), "a1 a2 a3 a4 a5 a6 b1 b2");
            assert_eq!(selected(&store), [4, 5]);
            assert_eq!(store.undo_action(), Some(Action::InsertNewPages));
            assert!(store.new_page_offers().is_empty());

            store.commit(store.plan_refresh(None));
            assert_eq!(
                store.notice().unwrap().text,
                "Aktualisiert, keine Datei hat sich geändert."
            );
            store.commit(store.plan_refresh(Some(&b)));
            assert_eq!(
                store.notice().unwrap().text,
                "Aktualisiert, „b.pdf“ hat sich nicht geändert."
            );

            dir.pdf("a.pdf", pages(3));
            let plan = store.plan_refresh(None);
            assert_eq!(
                plan.shrunk,
                [PageCountChange {
                    path: a.clone(),
                    before: 6,
                    after: 3
                }]
            );
            store.commit(plan);
            assert!(store.notice().unwrap().warning);
            assert_eq!(order(&store), "a1 a2 a3 a4 a5 a6 b1 b2");
            assert_eq!(store.missing_page_count(), 3);
            assert_eq!(
                store
                    .status(&store.rows()[3].clone(), BleedMode::Auto)
                    .tooltip(),
                "Seite 4 gibt es in dieser Datei nicht mehr, die Datei hat 3 Seiten."
            );
            assert!(
                store
                    .display(&store.rows()[3].clone(), BleedMode::Auto)
                    .broken
            );
            assert_eq!(
                store.blocking_summary().unwrap(),
                "3 Zeilen zeigen auf nicht mehr vorhandene Seiten"
            );
            store.remove(&ids(&store, &[3, 4, 5]));
            assert_eq!(store.blocking_summary(), None);

            std::fs::remove_file(&b).unwrap();
            store.check_links();
            assert_eq!(store.missing_files(), std::slice::from_ref(&b));
            assert_eq!(store.blocking_summary().unwrap(), "„b.pdf“ nicht gefunden");
            let row = store.rows()[3].clone();
            assert_eq!(
                store.status(&row, BleedMode::Auto).tooltip(),
                format!("Datei nicht gefunden: {}", b.display())
            );
            assert!(store.display(&row, BleedMode::Auto).broken);
            assert_eq!(store.display(&row, BleedMode::Auto).width, "148");
            assert_eq!(store.document_info().unwrap().page_count, 5);
            store.commit(store.plan_refresh(None));
            assert_eq!(
                store.notice().unwrap().text,
                "Aktualisiert, soweit die Dateien erreichbar sind."
            );

            std::fs::write(&a, b"kaputt").unwrap();
            store.commit(store.plan_refresh(Some(&a)));
            assert_eq!(store.unreadable_files(), std::slice::from_ref(&a));
            assert_eq!(store.notice(), None);
            assert_eq!(
                store.blocking_summary().unwrap(),
                "„b.pdf“ nicht gefunden · „a.pdf“ nicht lesbar"
            );
            store.check_links();
            assert_eq!(store.unreadable_files(), std::slice::from_ref(&a));
        });
    }

    #[test]
    fn same_content_and_differences() {
        de(|| {
            let dir = TempDir::new("digest");
            let a = dir.pdf("a.pdf", pages(2));
            let mut store = LinkStore::new();
            store.replace_all(std::slice::from_ref(&a));
            {
                let source = store.sources.get_mut(&a).unwrap();
                let mut stamp = source.stamp.unwrap();
                stamp.modified = stamp.modified.map(|m| m - Duration::from_secs(3600));
                source.stamp = Some(stamp);
                source.digest = imposematic_core::project::file_digest(&a);
                source.restored = true;
            }
            store.check_links();
            assert!(store.changed_files().is_empty());
            assert!(!store.source(&a).unwrap().restored);
            assert_eq!(store.source(&a).unwrap().stamp, FileStamp::current(&a));

            store.sources.get_mut(&a).unwrap().stamp = None;
            store.check_links();
            assert_eq!(store.changed_files(), std::slice::from_ref(&a));
            dir.pdf(
                "a.pdf",
                SampleSpec {
                    pages: 2,
                    width_mm: 150.0,
                    bleed_mm: 2.0,
                    output_condition: Some("FOGRA39".to_string()),
                    ..SampleSpec::default()
                },
            );
            store.commit(store.plan_refresh(None));
            assert_eq!(
                store.notice().unwrap().text,
                "Aktualisiert. „a.pdf“: Seitenformat geändert, Anschnitt geändert, Ausgabeprofil geändert."
            );
        });
    }

    #[test]
    fn relink() {
        de(|| {
            let dir = TempDir::new("relink");
            let old = TempDir::new("relink-alt");
            let a = old.pdf("a.pdf", pages(4));
            let b = old.pdf("b.pdf", pages(2));
            let c = old.pdf("c.pdf", pages(3));
            let mut store = LinkStore::new();
            store.replace_all(&[a.clone(), b.clone(), c.clone()]);
            store.move_rows(&ids(&store, &[4]), 0);
            assert_eq!(order(&store), "b1 a1 a2 a3 a4 b2 c1 c2 c3");

            let five = dir.pdf("fuenf.pdf", pages(5));
            assert_eq!(
                store.relink(&a, &five),
                Err(RelinkError::PageCount {
                    old: a.clone(),
                    new: five.clone(),
                    before: 4,
                    after: 5
                })
            );
            assert_eq!(
                t::cannot_relink_text("fuenf.pdf", 5, "a.pdf", 4),
                "„fuenf.pdf“ hat 5 Seiten, „a.pdf“ hat 4 Seiten. Neu verknüpfen lässt sich nur ein PDF mit gleicher Anzahl der Seiten.\n\nÜber „+ PDF“ lässt es sich als neues PDF hinzufügen."
            );
            assert_eq!(store.undo_action(), Some(Action::Move));
            assert_eq!(store.relink(&a, &a), Ok(Relinked::SameFile));

            let moved_a = dir.pdf("a.pdf", pages(4));
            let moved_b = dir.pdf("b.pdf", pages(2));
            dir.pdf("c.pdf", pages(1));
            std::fs::remove_dir_all(&old.0).unwrap();
            store.check_links();
            assert_eq!(store.missing_files().len(), 3);
            assert_eq!(
                store.relink(&a, &moved_a),
                Ok(Relinked::Moved {
                    siblings: vec![moved_b.clone()]
                })
            );
            assert_eq!(order(&store), "b1 a1 a2 a3 a4 b2 c1 c2 c3");
            assert_eq!(store.rows()[0].link.path(), Some(moved_b.as_path()));
            assert_eq!(store.rows()[1].link.path(), Some(moved_a.as_path()));
            assert_eq!(store.missing_files(), std::slice::from_ref(&c));
            assert_eq!(
                store.notice().unwrap().text,
                "Im selben Ordner gefunden und gleich mit verknüpft: b.pdf."
            );
            assert_eq!(store.undo_action(), Some(Action::Relink));
            assert!(store.undo());
            assert_eq!(store.rows()[1].link.path(), Some(a.as_path()));

            let broken = dir.0.join("kaputt.pdf");
            std::fs::write(&broken, b"x").unwrap();
            assert!(matches!(
                store.relink(&c, &broken),
                Err(RelinkError::Unreadable(_))
            ));
        });
    }

    #[test]
    fn profiles() {
        de(|| {
            let dir = TempDir::new("profiles");
            let a = dir.pdf(
                "a.pdf",
                SampleSpec {
                    pages: 1,
                    output_condition: Some("FOGRA39".to_string()),
                    ..SampleSpec::default()
                },
            );
            let b = dir.pdf("b.pdf", pages(1));
            let mut store = LinkStore::new();
            store.replace_all(std::slice::from_ref(&a));
            assert_eq!(store.profile_notice(), None);
            store.insert_files(std::slice::from_ref(&b), None);
            let notice = store.profile_notice().unwrap();
            assert!(
                notice.starts_with("Unterschiedliche Ausgabeprofile: "),
                "{notice}"
            );
            assert!(notice.contains("kein Profil (b.pdf)"), "{notice}");
        });
    }

    #[test]
    fn project_round_trip() {
        de(|| {
            let dir = TempDir::new("projekt");
            let a = dir.pdf("a.pdf", pages(3));
            let b = dir.pdf("b.pdf", pages(2));
            let mut store = LinkStore::new();
            assert!(store.replace_all(&[a.clone(), b.clone()]).is_empty());
            store.select_only(store.rows()[0].id);
            store.insert_blank();
            assert_eq!(order(&store), "a1 leer a2 a3 b1 b2");
            let saved = store.snapshot();

            let project_path = dir.0.join("Heft.impo");
            let project = store.project_for(ProjectSettings::default(), &project_path);
            assert_eq!(project.files.len(), 2);
            assert_eq!(project.files[0].relative_path.as_deref(), Some("a.pdf"));
            assert!(project.files[0].digest.is_some());
            assert_eq!(project.files[1].pages.len(), 2);
            project.write(&project_path).unwrap();

            let read = Project::read(&project_path).unwrap();
            let mut opened = LinkStore::new();
            opened.restore(&read, &dir.0);
            assert_eq!(order(&opened), "a1 leer a2 a3 b1 b2");
            assert_eq!(opened.document_info(), store.document_info());
            assert!(opened.changed_files().is_empty());
            assert!(!opened.can_undo());
            assert_eq!(opened.page_links(), store.page_links());
            let reopened = opened.snapshot();
            assert_eq!(reopened.links, saved.links);

            let later = std::time::SystemTime::now() + Duration::from_secs(60);
            std::fs::File::options()
                .write(true)
                .open(&b)
                .unwrap()
                .set_modified(later)
                .unwrap();
            opened.check_links();
            assert!(opened.changed_files().is_empty());
            assert_eq!(opened.snapshot(), reopened);

            sample::write(&pages(4), &a).unwrap();
            opened.check_links();
            assert_eq!(opened.changed_files(), std::slice::from_ref(&a));
            assert_eq!(opened.snapshot(), reopened);
            opened.commit(opened.plan_refresh(None));
            assert!(opened.changed_files().is_empty());
            assert_ne!(opened.snapshot(), reopened);
            assert_eq!(opened.snapshot().links, reopened.links);

            std::fs::remove_file(&b).unwrap();
            let mut missing = LinkStore::new();
            missing.restore(&read, &dir.0);
            assert_eq!(missing.missing_files(), std::slice::from_ref(&b));
            assert_eq!(missing.document_info(), store.document_info());
            let again = missing.project_for(ProjectSettings::default(), &project_path);
            assert_eq!(again.files[1].stamp, read.files[1].stamp);
            assert_eq!(again.files[1].digest, read.files[1].digest);
        });
    }
}
