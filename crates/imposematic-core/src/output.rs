// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

struct Drafts(Mutex<State>);

struct State {
    files: BTreeSet<PathBuf>,
    next: usize,
    closed: bool,
}

static DRAFTS: Drafts = Drafts::new();

pub fn discard_drafts() {
    DRAFTS.discard_all();
}

impl Drafts {
    const fn new() -> Drafts {
        Drafts(Mutex::new(State {
            files: BTreeSet::new(),
            next: 0,
            closed: false,
        }))
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn discard_all(&self) {
        let mut state = self.lock();
        state.closed = true;
        for file in std::mem::take(&mut state.files) {
            let _ = fs::remove_file(file);
        }
    }

    fn create_beside(&self, target: &Path) -> io::Result<(Draft<'_>, File)> {
        let mut state = self.lock();
        if state.closed {
            return Err(io::Error::other("das Programm endet"));
        }
        loop {
            let name = format!(".imposematic-{}-{}.tmp", std::process::id(), state.next);
            state.next += 1;
            let path = target.with_file_name(name);
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => {
                    state.files.insert(path.clone());
                    return Ok((Draft { path, drafts: self }, file));
                }
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
    }

    fn write_whole(
        &self,
        path: &Path,
        write: impl FnOnce(&mut dyn Write) -> io::Result<()>,
    ) -> io::Result<()> {
        let existing = fs::metadata(path).ok();
        if existing.as_ref().is_some_and(|m| !m.is_file()) {
            let mut out = BufWriter::new(File::create(path)?);
            write(&mut out)?;
            return out.flush();
        }
        if existing.is_some() {
            OpenOptions::new().write(true).open(path)?;
        }
        let target = if existing.is_some() && path.is_symlink() {
            fs::canonicalize(path)?
        } else {
            path.to_path_buf()
        };
        let (draft, file) = match self.create_beside(&target) {
            Ok(created) => created,
            Err(error) if existing.is_some() && error.kind() == ErrorKind::PermissionDenied => {
                let mut bytes = Vec::new();
                write(&mut bytes)?;
                return overwrite(&target, &bytes);
            }
            Err(error) => return Err(error),
        };
        let mut out = BufWriter::with_capacity(1 << 20, file);
        write(&mut out)?;
        let file = out.into_inner().map_err(io::IntoInnerError::into_error)?;
        sync(&file)?;
        drop(file);
        if let Some(existing) = &existing {
            let _ = fs::set_permissions(&draft.path, existing.permissions());
        }
        match draft.move_to(&target) {
            Err(error) if existing.is_some() && error.kind() == ErrorKind::PermissionDenied => {
                overwrite(&target, &fs::read(&draft.path)?)
            }
            result => result,
        }
    }
}

struct Draft<'a> {
    path: PathBuf,
    drafts: &'a Drafts,
}

impl Draft<'_> {
    fn move_to(&self, target: &Path) -> io::Result<()> {
        let mut state = self.drafts.lock();
        fs::rename(&self.path, target)?;
        state.files.remove(&self.path);
        Ok(())
    }
}

impl Drop for Draft<'_> {
    fn drop(&mut self) {
        if self.drafts.lock().files.remove(&self.path) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

pub(crate) fn write_whole(
    path: &Path,
    write: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> io::Result<()> {
    DRAFTS.write_whole(path, write)
}

fn overwrite(target: &Path, bytes: &[u8]) -> io::Result<()> {
    let before = fs::read(target).ok();
    let fill = |bytes: &[u8]| {
        let mut file = File::create(target)?;
        file.write_all(bytes)?;
        sync(&file)
    };
    fill(bytes).inspect_err(|_| {
        if let Some(before) = before {
            let _ = fill(&before);
        }
    })
}

fn sync(file: &File) -> io::Result<()> {
    const MACOS_NOT_SUPPORTED: i32 = 45;
    match file.sync_all() {
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::Unsupported | ErrorKind::InvalidInput
            ) || (cfg!(target_os = "macos")
                && error.raw_os_error() == Some(MACOS_NOT_SUPPORTED)) =>
        {
            Ok(())
        }
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let dir = std::env::temp_dir()
                .join(format!("imposematic-output-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Folder(dir)
        }

        fn names(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(&self.0)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn text(content: &'static str) -> impl FnOnce(&mut dyn Write) -> io::Result<()> {
        move |out| out.write_all(content.as_bytes())
    }

    fn full(out: &mut dyn Write) -> io::Result<()> {
        out.write_all(&vec![b'x'; 3 << 20])?;
        Err(ErrorKind::StorageFull.into())
    }

    #[test]
    fn whole_or_nothing() {
        let dir = Folder::new("ganz");
        let path = dir.0.join("druck.pdf");
        assert!(write_whole(&path, full).is_err());
        assert!(dir.names().is_empty());
        write_whole(&path, text("eins")).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "eins");
        assert!(write_whole(&path, full).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "eins");
        write_whole(&path, text("zwei")).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "zwei");
        assert_eq!(dir.names(), ["druck.pdf"]);
        assert!(write_whole(&dir.0.join("fehlt/druck.pdf"), text("x")).is_err());
        assert_eq!(dir.names(), ["druck.pdf"]);
    }

    #[test]
    fn protected_file_stays() {
        let dir = Folder::new("schutz");
        let path = dir.0.join("druck.pdf");
        fs::write(&path, "alt").unwrap();
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&path, permissions.clone()).unwrap();
        if OpenOptions::new().write(true).open(&path).is_err() {
            assert!(write_whole(&path, text("neu")).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), "alt");
            assert_eq!(dir.names(), ["druck.pdf"]);
        }
        #[cfg(windows)]
        {
            #[allow(clippy::permissions_set_readonly_false)]
            permissions.set_readonly(false);
            fs::set_permissions(&path, permissions).unwrap();
        }
    }

    #[test]
    fn overwriting_in_place() {
        let dir = Folder::new("inhalt");
        let path = dir.0.join("druck.pdf");
        fs::write(&path, "ein langer alter Inhalt").unwrap();
        overwrite(&path, b"neu").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "neu");
    }

    #[cfg(unix)]
    #[test]
    fn links_devices_and_permissions() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let dir = Folder::new("unix");
        let path = dir.0.join("druck.pdf");
        fs::write(&path, "alt").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        let link = dir.0.join("link.pdf");
        symlink("druck.pdf", &link).unwrap();
        write_whole(&link, text("neu")).unwrap();
        assert!(link.is_symlink());
        assert_eq!(fs::read_to_string(&path).unwrap(), "neu");
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o640);
        assert_eq!(dir.names(), ["druck.pdf", "link.pdf"]);
        let null = dir.0.join("null");
        symlink("/dev/null", &null).unwrap();
        write_whole(&null, text("weg")).unwrap();
        assert!(!fs::metadata("/dev/null").unwrap().is_file());
        assert_eq!(dir.names(), ["druck.pdf", "link.pdf", "null"]);
    }

    #[test]
    fn quitting_leaves_nothing_behind() {
        let dir = Folder::new("ende");
        let path = dir.0.join("druck.pdf");
        fs::write(&path, "alt").unwrap();
        let drafts = Drafts::new();
        let result = drafts.write_whole(&path, |out| {
            out.write_all(b"halb")?;
            assert_eq!(dir.names().len(), 2);
            drafts.discard_all();
            assert_eq!(dir.names(), ["druck.pdf"]);
            out.write_all(b"fertig")
        });
        assert!(result.is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "alt");
        assert!(drafts.write_whole(&path, text("neu")).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "alt");
        assert_eq!(dir.names(), ["druck.pdf"]);
    }
}
