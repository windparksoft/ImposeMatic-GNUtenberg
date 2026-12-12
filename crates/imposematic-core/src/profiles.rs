// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::cmp::Ordering;
use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::i18n::texts;
use crate::pdf::{IccProfile, OutputIntentInfo};

pub const PROFILE_DIRS_VAR: &str = "IMPOSEMATIC_PROFILE_DIRS";

const HEADER_LEN: usize = 128;

const MAX_PROFILE_LEN: u64 = 64 * 1024 * 1024;

const MAX_DEPTH: usize = 16;

pub fn device_class(data: &[u8]) -> Option<[u8; 4]> {
    data.get(12..16)?.try_into().ok()
}

pub fn is_cmyk_output(data: &[u8]) -> bool {
    let Some(header) = data.get(..HEADER_LEN) else {
        return false;
    };
    IccProfile::from_bytes(header.to_vec(), "").is_some_and(|p| p.components == 4)
        && device_class(header) == Some(*b"prtr")
}

fn u32_at(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_be_bytes(bytes.try_into().ok()?))
}

fn tag<'a>(data: &'a [u8], signature: &[u8; 4]) -> Option<&'a [u8]> {
    let count = u32_at(data, HEADER_LEN)? as usize;
    let count = count.min(data.len().saturating_sub(HEADER_LEN + 4) / 12);
    (0..count).find_map(|i| {
        let entry = HEADER_LEN + 4 + 12 * i;
        if data.get(entry..entry + 4)? != signature {
            return None;
        }
        let offset = u32_at(data, entry + 4)? as usize;
        let size = u32_at(data, entry + 8)? as usize;
        data.get(offset..offset.checked_add(size)?)
    })
}

fn clean(text: String) -> Option<String> {
    let text = text.split('\0').next().unwrap_or("").trim();
    (!text.is_empty()).then(|| text.to_string())
}

fn utf16_be(bytes: &[u8]) -> String {
    let units = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&pair| u16::from_be_bytes(pair));
    char::decode_utf16(units)
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

fn text_description(tag: &[u8]) -> Option<String> {
    let ascii_len = u32_at(tag, 8)? as usize;
    let ascii_end = 12usize.checked_add(ascii_len)?;
    let ascii = tag.get(12..ascii_end)?;
    let ascii = match std::str::from_utf8(ascii) {
        Ok(text) => text.to_string(),
        Err(_) => ascii.iter().map(|&b| char::from(b)).collect(),
    };
    if let Some(text) = clean(ascii) {
        return Some(text);
    }
    let units = u32_at(tag, ascii_end + 4)? as usize;
    let start = ascii_end + 8;
    let end = start.checked_add(units.checked_mul(2)?)?.min(tag.len());
    clean(utf16_be(tag.get(start..end)?))
}

fn multi_localized(tag: &[u8]) -> Option<String> {
    let count = u32_at(tag, 8)? as usize;
    let record_size = (u32_at(tag, 12)? as usize).max(12);
    let count = count.min(tag.len().saturating_sub(16) / record_size);
    let records: Vec<(&[u8], &[u8], String)> = (0..count)
        .filter_map(|i| {
            let record = 16 + i * record_size;
            let language = tag.get(record..record + 2)?;
            let country = tag.get(record + 2..record + 4)?;
            let length = u32_at(tag, record + 4)? as usize;
            let offset = u32_at(tag, record + 8)? as usize;
            let end = offset.checked_add(length)?.min(tag.len());
            let text = clean(utf16_be(tag.get(offset..end)?))?;
            Some((language, country, text))
        })
        .collect();
    let pick = records
        .iter()
        .find(|(l, c, _)| *l == b"en" && *c == b"US")
        .or_else(|| records.iter().find(|(l, _, _)| *l == b"en"))
        .or_else(|| records.first());
    pick.map(|(_, _, text)| text.clone())
}

pub fn profile_description(data: &[u8]) -> Option<String> {
    let tag = tag(data, b"desc")?;
    match tag.get(..4)? {
        b"desc" => text_description(tag),
        b"mluc" => multi_localized(tag),
        _ => None,
    }
}

pub fn load_profile_file(path: &Path) -> Option<IccProfile> {
    let data = read_limited(path)?;
    let name = profile_description(&data).unwrap_or_else(|| file_stem(path));
    IccProfile::from_bytes(data, &name)
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn read_limited(path: &Path) -> Option<Vec<u8>> {
    let file = std::fs::File::open(path).ok()?;
    let mut data = Vec::new();
    file.take(MAX_PROFILE_LEN + 1).read_to_end(&mut data).ok()?;
    (data.len() as u64 <= MAX_PROFILE_LEN).then_some(data)
}

fn read_header(path: &Path) -> Option<Vec<u8>> {
    let file = std::fs::File::open(path).ok()?;
    let mut head = Vec::with_capacity(HEADER_LEN);
    file.take(HEADER_LEN as u64).read_to_end(&mut head).ok()?;
    Some(head)
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InstalledProfile {
    pub name: String,
    pub path: PathBuf,
}

impl InstalledProfile {
    pub fn load(&self) -> Option<IccProfile> {
        IccProfile::from_bytes(read_limited(&self.path)?, &self.name)
    }
}

pub fn system_profile_dirs() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        let root = std::env::var_os("SystemRoot")
            .or_else(|| std::env::var_os("windir"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        vec![root.join(r"System32\spool\drivers\color")]
    }
    #[cfg(target_os = "macos")]
    {
        let mut dirs = Vec::new();
        if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
            dirs.push(PathBuf::from(home).join("Library/ColorSync/Profiles"));
        }
        dirs.extend(
            [
                "/Library/ColorSync/Profiles",
                "/Network/Library/ColorSync/Profiles",
                "/System/Library/ColorSync/Profiles",
            ]
            .map(PathBuf::from),
        );
        dirs
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let mut dirs = vec![
            PathBuf::from("/usr/share/color/icc"),
            PathBuf::from("/usr/local/share/color/icc"),
        ];
        if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
            let home = PathBuf::from(home);
            dirs.push(home.join(".local/share/icc"));
            dirs.push(home.join(".color/icc"));
        }
        dirs
    }
}

pub fn profile_dirs() -> Vec<PathBuf> {
    match std::env::var_os(PROFILE_DIRS_VAR) {
        Some(list) => std::env::split_paths(&list)
            .filter(|p| !p.as_os_str().is_empty())
            .collect(),
        None => system_profile_dirs(),
    }
}

pub fn installed_cmyk_profiles() -> Vec<InstalledProfile> {
    cmyk_profiles_in(&profile_dirs())
}

pub fn cmyk_profiles_in(dirs: &[PathBuf]) -> Vec<InstalledProfile> {
    let mut files = Vec::new();
    let mut visited = HashSet::new();
    for dir in dirs {
        collect_files(dir, 0, &mut visited, &mut files);
    }
    let mut seen = HashSet::new();
    let mut profiles: Vec<InstalledProfile> = files
        .into_iter()
        .filter(|path| read_header(path).is_some_and(|head| is_cmyk_output(&head)))
        .filter_map(|path| {
            let data = read_limited(&path)?;
            let name = profile_description(&data).unwrap_or_else(|| file_stem(&path));
            Some(InstalledProfile { name, path })
        })
        .filter(|profile| seen.insert(profile.name.clone()))
        .collect();
    profiles.sort_by(|a, b| compare_names(&a.name, &b.name));
    profiles
}

fn collect_files(
    dir: &Path,
    depth: usize,
    visited: &mut HashSet<PathBuf>,
    files: &mut Vec<PathBuf>,
) {
    if depth > MAX_DEPTH {
        return;
    }
    let Ok(real) = std::fs::canonicalize(dir) else {
        return;
    };
    if !visited.insert(real) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| Some(e.ok()?.path())).collect();
    paths.sort();
    for path in paths {
        match std::fs::metadata(&path) {
            Ok(meta) if meta.is_dir() => collect_files(&path, depth + 1, visited, files),
            Ok(meta) if meta.is_file() => files.push(path),
            _ => {}
        }
    }
}

pub fn find_profile<'a>(
    profiles: &'a [InstalledProfile],
    name: &str,
) -> Option<&'a InstalledProfile> {
    let name = name.trim();
    if let Some(profile) = profiles.iter().find(|p| p.name == name) {
        return Some(profile);
    }
    let lower = name.to_lowercase();
    let mut matches = profiles.iter().filter(|p| p.name.to_lowercase() == lower);
    match (matches.next(), matches.next()) {
        (Some(profile), None) => Some(profile),
        _ => None,
    }
}

pub fn compare_names(a: &str, b: &str) -> Ordering {
    fn chunks(text: &str) -> Vec<(bool, String)> {
        let mut chunks: Vec<(bool, String)> = Vec::new();
        for c in text.chars() {
            let digit = c.is_ascii_digit();
            match chunks.last_mut() {
                Some((d, chunk)) if *d == digit => chunk.push(c),
                _ => chunks.push((digit, c.to_string())),
            }
        }
        chunks
    }
    let (left, right) = (chunks(a), chunks(b));
    for (l, r) in left.iter().zip(&right) {
        let order = match (l, r) {
            ((true, l), (true, r)) => {
                let (l, r) = (l.trim_start_matches('0'), r.trim_start_matches('0'));
                l.len().cmp(&r.len()).then_with(|| l.cmp(r))
            }
            ((_, l), (_, r)) => l.to_lowercase().cmp(&r.to_lowercase()),
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    left.len().cmp(&right.len()).then_with(|| a.cmp(b))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintConditionGroup {
    pub intent: Option<OutputIntentInfo>,
    pub files: Vec<PathBuf>,
}

impl PrintConditionGroup {
    pub fn display_name(&self) -> Option<String> {
        self.intent.as_ref().map(OutputIntentInfo::display_name)
    }
}

pub fn differing_print_conditions<P: AsRef<Path>>(
    sources: impl IntoIterator<Item = (P, Option<OutputIntentInfo>)>,
) -> Option<Vec<PrintConditionGroup>> {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut groups: Vec<PrintConditionGroup> = Vec::new();
    for (path, intent) in sources {
        let path = path.as_ref();
        if files.iter().any(|f| f == path) {
            continue;
        }
        files.push(path.to_path_buf());
        let key = intent.as_ref().map(OutputIntentInfo::condition_key);
        match groups
            .iter_mut()
            .find(|g| g.intent.as_ref().map(OutputIntentInfo::condition_key) == key)
        {
            Some(group) => group.files.push(path.to_path_buf()),
            None => groups.push(PrintConditionGroup {
                intent,
                files: vec![path.to_path_buf()],
            }),
        }
    }
    (groups.len() > 1).then_some(groups)
}

pub fn print_condition_notice(groups: &[PrintConditionGroup]) -> String {
    let groups: Vec<(Option<String>, Vec<String>)> = groups
        .iter()
        .map(|group| {
            let files = group
                .files
                .iter()
                .map(|path| {
                    path.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string())
                })
                .collect();
            (group.display_name(), files)
        })
        .collect();
    texts::different_profiles(&groups)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Language;
    use crate::i18n::test_support::with_language;
    use crate::pdf::SourceDocument;
    use crate::sample::{IccDescription, icc_profile};
    use lopdf::{Dictionary, Document, Object, Stream};

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "imposematic-profiles-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn with_desc_tag(tag: &[u8]) -> Vec<u8> {
        let mut data = icc_profile(b"CMYK", b"prtr", IccDescription::None);
        data.truncate(HEADER_LEN);
        data.extend_from_slice(&1u32.to_be_bytes());
        data.extend_from_slice(b"desc");
        data.extend_from_slice(&144u32.to_be_bytes());
        data.extend_from_slice(&(tag.len() as u32).to_be_bytes());
        data.extend_from_slice(tag);
        let len = data.len() as u32;
        data[..4].copy_from_slice(&len.to_be_bytes());
        data
    }

    fn utf16(text: &str) -> Vec<u8> {
        text.encode_utf16().flat_map(u16::to_be_bytes).collect()
    }

    #[test]
    fn header_check() {
        let cmyk = icc_profile(b"CMYK", b"prtr", IccDescription::None);
        assert!(is_cmyk_output(&cmyk));
        assert!(is_cmyk_output(&cmyk[..HEADER_LEN]));
        assert_eq!(device_class(&cmyk), Some(*b"prtr"));
        assert!(!is_cmyk_output(&icc_profile(
            b"RGB ",
            b"prtr",
            IccDescription::None
        )));
        assert!(!is_cmyk_output(&icc_profile(
            b"CMYK",
            b"mntr",
            IccDescription::None
        )));
        assert!(!is_cmyk_output(&icc_profile(
            b"CMYK",
            b"link",
            IccDescription::None
        )));
        assert!(!is_cmyk_output(&cmyk[..100]));
        let mut broken = cmyk.clone();
        broken[36..40].copy_from_slice(b"xxxx");
        assert!(!is_cmyk_output(&broken));
    }

    #[test]
    fn description_v2() {
        let data = icc_profile(
            b"CMYK",
            b"prtr",
            IccDescription::V2("Coated FOGRA39 (ISO 12647-2:2004)"),
        );
        assert_eq!(
            profile_description(&data).as_deref(),
            Some("Coated FOGRA39 (ISO 12647-2:2004)")
        );

        let mut tag = b"desc\0\0\0\0".to_vec();
        tag.extend_from_slice(&1u32.to_be_bytes());
        tag.push(0);
        tag.extend_from_slice(b"deDE");
        let name = utf16("Zeitungsdruck Ö\0");
        tag.extend_from_slice(&((name.len() / 2) as u32).to_be_bytes());
        tag.extend_from_slice(&name);
        tag.extend_from_slice(&[0; 3 + 67]);
        assert_eq!(
            profile_description(&with_desc_tag(&tag)).as_deref(),
            Some("Zeitungsdruck Ö")
        );

        let mut tag = b"desc\0\0\0\0".to_vec();
        let ascii = b" Gr\xfcn\0Rest";
        tag.extend_from_slice(&(ascii.len() as u32).to_be_bytes());
        tag.extend_from_slice(ascii);
        assert_eq!(
            profile_description(&with_desc_tag(&tag)).as_deref(),
            Some("Grün")
        );

        assert_eq!(
            profile_description(&icc_profile(b"CMYK", b"prtr", IccDescription::None)),
            None
        );
        assert_eq!(
            profile_description(&with_desc_tag(b"text\0\0\0\0abc")),
            None
        );
        let full = icc_profile(b"CMYK", b"prtr", IccDescription::V2("Abgeschnitten"));
        assert_eq!(profile_description(&full[..150]), None);
    }

    #[test]
    fn description_v4() {
        let data = icc_profile(
            b"CMYK",
            b"prtr",
            IccDescription::V4("PSO Uncoated ISO12647"),
        );
        assert_eq!(data[8], 4);
        assert_eq!(
            profile_description(&data).as_deref(),
            Some("PSO Uncoated ISO12647")
        );

        let mluc = |records: &[(&[u8; 4], &str)]| {
            let mut tag = b"mluc\0\0\0\0".to_vec();
            tag.extend_from_slice(&(records.len() as u32).to_be_bytes());
            tag.extend_from_slice(&12u32.to_be_bytes());
            let mut offset = 16 + 12 * records.len();
            let mut strings = Vec::new();
            for (code, text) in records {
                let text = utf16(text);
                tag.extend_from_slice(&code[..]);
                tag.extend_from_slice(&(text.len() as u32).to_be_bytes());
                tag.extend_from_slice(&(offset as u32).to_be_bytes());
                offset += text.len();
                strings.extend_from_slice(&text);
            }
            tag.extend_from_slice(&strings);
            with_desc_tag(&tag)
        };
        let data = mluc(&[
            (b"deDE", "Gestrichen"),
            (b"enUS", "Coated"),
            (b"enGB", "Coated GB"),
        ]);
        assert_eq!(profile_description(&data).as_deref(), Some("Coated"));
        let data = mluc(&[(b"deDE", "Gestrichen"), (b"enGB", "Coated GB")]);
        assert_eq!(profile_description(&data).as_deref(), Some("Coated GB"));
        let data = mluc(&[(b"jaJP", "コート紙"), (b"deDE", "Gestrichen")]);
        assert_eq!(profile_description(&data).as_deref(), Some("コート紙"));
        assert_eq!(profile_description(&mluc(&[])), None);
    }

    #[test]
    fn natural_order() {
        let mut names = vec![
            "profil 10",
            "Profil 9",
            "ISO Coated v2",
            "eci",
            "Profil 09a",
        ];
        names.sort_by(|a, b| compare_names(a, b));
        assert_eq!(
            names,
            [
                "eci",
                "ISO Coated v2",
                "Profil 9",
                "Profil 09a",
                "profil 10"
            ]
        );
    }

    #[test]
    fn finds_installed_profiles() {
        let root = temp_dir("dirs");
        let system = root.join("system");
        let user = root.join("user");
        let nested = system.join("Hersteller/Druckerei");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::create_dir_all(&user).unwrap();
        let write = |path: PathBuf, data: Vec<u8>| std::fs::write(path, data).unwrap();

        write(
            system.join("ISOcoated_v2_eci.icc"),
            icc_profile(b"CMYK", b"prtr", IccDescription::V2("ISO Coated v2 (ECI)")),
        );
        write(
            nested.join("PSOuncoated.icm"),
            icc_profile(
                b"CMYK",
                b"prtr",
                IccDescription::V4("PSO Uncoated ISO12647"),
            ),
        );
        write(
            nested.join("Hausprofil 10.ICC"),
            icc_profile(b"CMYK", b"prtr", IccDescription::None),
        );
        write(
            system.join("Hausprofil 9.icc"),
            icc_profile(b"CMYK", b"prtr", IccDescription::None),
        );
        write(
            system.join("sRGB.icc"),
            icc_profile(b"RGB ", b"mntr", IccDescription::V2("sRGB")),
        );
        write(
            system.join("monitor.icc"),
            icc_profile(b"CMYK", b"mntr", IccDescription::V2("Proof")),
        );
        write(system.join("readme.txt"), b"keine Farbe".to_vec());
        write(system.join("leer.icc"), Vec::new());
        let duplicate = user.join("kopie.icc");
        write(
            duplicate.clone(),
            icc_profile(b"CMYK", b"prtr", IccDescription::V2("ISO Coated v2 (ECI)")),
        );
        write(
            user.join("eigenes.icc"),
            icc_profile(b"CMYK", b"prtr", IccDescription::V4("eigenes Profil")),
        );
        #[cfg(unix)]
        std::os::unix::fs::symlink(&system, nested.join("zurück")).unwrap();

        let dirs = [system.clone(), root.join("fehlt"), user.clone()];
        let profiles = cmyk_profiles_in(&dirs);
        let names: Vec<&str> = profiles.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "eigenes Profil",
                "Hausprofil 9",
                "Hausprofil 10",
                "ISO Coated v2 (ECI)",
                "PSO Uncoated ISO12647",
            ]
        );
        let coated = find_profile(&profiles, "ISO Coated v2 (ECI)").unwrap();
        assert_eq!(coated.path, system.join("ISOcoated_v2_eci.icc"));
        assert_eq!(
            find_profile(&profiles, " pso uncoated iso12647 ")
                .unwrap()
                .path,
            nested.join("PSOuncoated.icm")
        );
        assert_eq!(find_profile(&profiles, "sRGB"), None);

        let profile = coated.load().unwrap();
        assert_eq!(profile.name, "ISO Coated v2 (ECI)");
        assert_eq!(profile.components, 4);
        assert_eq!(profile.data, std::fs::read(&coated.path).unwrap());

        assert_eq!(
            load_profile_file(&duplicate).unwrap().name,
            "ISO Coated v2 (ECI)"
        );
        assert_eq!(
            load_profile_file(&system.join("Hausprofil 9.icc"))
                .unwrap()
                .name,
            "Hausprofil 9"
        );
        assert_eq!(
            load_profile_file(&system.join("sRGB.icc"))
                .unwrap()
                .components,
            3
        );
        assert_eq!(load_profile_file(&system.join("readme.txt")), None);
        assert_eq!(load_profile_file(&root.join("fehlt.icc")), None);

        assert!(cmyk_profiles_in(&[]).is_empty());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn system_dirs() {
        let dirs = system_profile_dirs();
        #[cfg(windows)]
        assert!(dirs[0].ends_with(r"System32\spool\drivers\color"));
        #[cfg(target_os = "macos")]
        {
            assert_eq!(
                dirs.last().unwrap(),
                Path::new("/System/Library/ColorSync/Profiles")
            );
            if std::env::var_os("HOME").is_some_and(|h| !h.is_empty()) {
                assert!(dirs[0].ends_with("Library/ColorSync/Profiles"));
                assert_eq!(dirs.len(), 4);
            }
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            assert_eq!(dirs[0], Path::new("/usr/share/color/icc"));
            assert_eq!(dirs[1], Path::new("/usr/local/share/color/icc"));
            if std::env::var_os("HOME").is_some_and(|h| !h.is_empty()) {
                assert!(dirs[2].ends_with(".local/share/icc"));
                assert!(dirs[3].ends_with(".color/icc"));
            }
        }
    }

    fn intent(identifier: &str, digest: Option<&str>) -> Option<OutputIntentInfo> {
        Some(OutputIntentInfo {
            subtype: "GTS_PDFX".into(),
            identifier: Some(identifier.into()),
            condition: None,
            has_profile: digest.is_some(),
            profile_digest: digest.map(String::from),
        })
    }

    #[test]
    fn differing_conditions() {
        let fogra39 = intent("FOGRA39", Some("a-1"));
        assert_eq!(
            differing_print_conditions([("a.pdf", fogra39.clone())]),
            None
        );
        assert_eq!(
            differing_print_conditions([
                ("a.pdf", fogra39.clone()),
                ("b.pdf", fogra39.clone()),
                ("a.pdf", None),
            ]),
            None
        );
        assert_eq!(
            differing_print_conditions([("a.pdf", None), ("b.pdf", None)]),
            None
        );
        assert_eq!(differing_print_conditions(Vec::<(PathBuf, _)>::new()), None);

        let groups = differing_print_conditions([
            ("/x/coated.pdf", fogra39.clone()),
            ("/x/plain.pdf", None),
            ("/x/coated2.pdf", fogra39.clone()),
            ("/x/uncoated.pdf", intent("FOGRA47", None)),
        ])
        .unwrap();
        assert_eq!(groups.len(), 3);
        assert_eq!(groups[0].display_name().as_deref(), Some("FOGRA39"));
        assert_eq!(
            groups[0].files,
            [
                PathBuf::from("/x/coated.pdf"),
                PathBuf::from("/x/coated2.pdf")
            ]
        );
        assert_eq!(groups[1].intent, None);

        let _g = with_language(Language::De);
        assert_eq!(
            print_condition_notice(&groups),
            "Unterschiedliche Ausgabeprofile: FOGRA39 (coated.pdf, coated2.pdf) · \
             kein Profil (plain.pdf) · FOGRA47 (uncoated.pdf). Das Druck-PDF übernimmt \
             das Ausgabeprofil des ersten PDFs, ohne PDF/X-Kennzeichnung."
        );
        drop(_g);
        let _g = with_language(Language::En);
        assert!(print_condition_notice(&groups).starts_with(
            "Different output profiles: FOGRA39 (coated.pdf, coated2.pdf) · no profile"
        ));
        drop(_g);
        let _g = with_language(Language::Ja);
        assert!(
            print_condition_notice(&groups)
                .starts_with("出力プロファイルが異なります: FOGRA39（coated.pdf、coated2.pdf）")
        );
    }

    fn intent_document(identifier: &str, profile: &[u8]) -> SourceDocument {
        let mut doc = Document::with_version("1.6");
        let mut stream = Dictionary::new();
        stream.set("N", Object::Integer(4));
        let profile_id = doc.add_object(Stream::new(stream, profile.to_vec()));
        let mut intent = Dictionary::new();
        intent.set("Type", Object::Name(b"OutputIntent".to_vec()));
        intent.set("S", Object::Name(b"GTS_PDFX".to_vec()));
        intent.set(
            "OutputConditionIdentifier",
            Object::string_literal(identifier),
        );
        intent.set("DestOutputProfile", Object::Reference(profile_id));
        let mut catalog = Dictionary::new();
        catalog.set("Type", Object::Name(b"Catalog".to_vec()));
        catalog.set(
            "OutputIntents",
            Object::Array(vec![Object::Dictionary(intent)]),
        );
        let catalog_id = doc.add_object(catalog);
        doc.trailer.set("Root", Object::Reference(catalog_id));
        SourceDocument::from_document(Path::new("x.pdf"), doc).unwrap()
    }

    #[test]
    fn embedded_profile_counts() {
        let coated = icc_profile(b"CMYK", b"prtr", IccDescription::V2("Coated"));
        let uncoated = icc_profile(b"CMYK", b"prtr", IccDescription::V2("Uncoated"));
        let a = intent_document("Custom", &coated).output_intent();
        let b = intent_document("Custom", &coated).output_intent();
        let c = intent_document("Custom", &uncoated).output_intent();
        assert!(a.as_ref().unwrap().has_profile);
        assert!(a.as_ref().unwrap().profile_digest.is_some());
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert!(differing_print_conditions([("a.pdf", a.clone()), ("b.pdf", b)]).is_none());
        assert_eq!(
            differing_print_conditions([("a.pdf", a), ("c.pdf", c)])
                .unwrap()
                .len(),
            2
        );

        let a = intent_document("FOGRA39", &coated).output_intent();
        let b = intent_document("fogra39", &uncoated).output_intent();
        assert!(differing_print_conditions([("a.pdf", a.clone()), ("b.pdf", b)]).is_none());
        let c = intent_document("FOGRA51", &coated).output_intent();
        assert!(differing_print_conditions([("a.pdf", a), ("c.pdf", c)]).is_some());
    }
}
