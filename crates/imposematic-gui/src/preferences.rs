// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use imposematic_core::i18n::Language;
use imposematic_core::paper::{self, CUSTOM_PREFIX, FACTORY_SELECTION, PaperFormat};
use imposematic_core::profiles::profile_description;
use imposematic_core::project::ProjectSettings;
use imposematic_core::{ExportOptions, IccProfile, OutputProfile};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const SETTINGS_FILE: &str = "settings.json";

pub const PROFILE_FILE: &str = "Ausgabeprofil.icc";

pub fn config_dir() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if let Some(dir) = var("IMPOSEMATIC_CONFIG_DIR") {
        return Some(dir);
    }
    if cfg!(windows) {
        return var("APPDATA").map(|d| d.join("ImposeMatic"));
    }
    if cfg!(target_os = "macos") {
        return var("HOME").map(|d| d.join("Library/Application Support/ImposeMatic"));
    }
    var("XDG_CONFIG_HOME")
        .filter(|d| d.is_absolute())
        .or_else(|| var("HOME").map(|d| d.join(".config")))
        .map(|d| d.join("imposematic"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProfileSetting {
    #[default]
    First,
    None,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LanguageChoice {
    #[default]
    System,
    De,
    En,
    Ja,
}

impl LanguageChoice {
    pub const ALL: [LanguageChoice; 4] = [
        LanguageChoice::System,
        LanguageChoice::De,
        LanguageChoice::En,
        LanguageChoice::Ja,
    ];

    pub fn language(self) -> Option<Language> {
        match self {
            LanguageChoice::System => None,
            LanguageChoice::De => Some(Language::De),
            LanguageChoice::En => Some(Language::En),
            LanguageChoice::Ja => Some(Language::Ja),
        }
    }
}

pub const PREFERRED_LANGUAGES: &str = "AppleLanguages";

pub fn system_language(env: impl Fn(&str) -> Option<String>) -> Language {
    let preferred =
        env(PREFERRED_LANGUAGES).and_then(|list| list.split(',').find_map(Language::from_code));
    preferred
        .or_else(|| {
            ["LC_ALL", "LC_MESSAGES", "LANG"]
                .iter()
                .filter_map(|key| env(key))
                .find_map(|value| Language::from_code(&value))
        })
        .unwrap_or(Language::De)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputPlace {
    #[default]
    Beside,
    Subfolder,
    Fixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OutputNaming {
    #[default]
    DateTimeFirst,
    DateFirst,
    DateTimeLast,
    Plain,
}

impl OutputNaming {
    pub const ALL: [OutputNaming; 4] = [
        OutputNaming::DateTimeFirst,
        OutputNaming::DateFirst,
        OutputNaming::DateTimeLast,
        OutputNaming::Plain,
    ];

    pub fn file_name(self, name: &str, at: &jiff::civil::DateTime) -> String {
        let date_time = at.strftime("%Y-%m-%d_%H-%M");
        match self {
            OutputNaming::DateTimeFirst => format!("{date_time}_{name}_imposed.pdf"),
            OutputNaming::DateFirst => format!("{}_{name}_imposed.pdf", at.strftime("%Y-%m-%d")),
            OutputNaming::DateTimeLast => format!("{name}_imposed_{date_time}.pdf"),
            OutputNaming::Plain => format!("{name}_imposed.pdf"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AfterExport {
    #[default]
    Nothing,
    Reveal,
    Open,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProjectPlace {
    #[default]
    Beside,
    Fixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pane {
    #[default]
    General,
    Formats,
    Export,
    Advanced,
    About,
}

impl Pane {
    pub const ALL: [Pane; 5] = [
        Pane::General,
        Pane::Formats,
        Pane::Export,
        Pane::Advanced,
        Pane::About,
    ];
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Values {
    pub appearance: Appearance,
    pub language: LanguageChoice,
    pub paper_formats: BTreeSet<String>,
    pub format_check: bool,
    pub custom_formats: Vec<String>,

    pub output_profile: ProfileSetting,
    pub output_profile_name: String,
    pub ask_before_export: bool,

    pub output_place: OutputPlace,
    pub output_subfolder: Option<String>,
    pub output_folder: Option<PathBuf>,
    pub output_naming: OutputNaming,
    pub after_export: AfterExport,

    pub project_place: ProjectPlace,
    pub project_folder: Option<PathBuf>,

    pub new_project_settings: Option<ProjectSettings>,

    pub settings_pane: Pane,
    pub links_preview: bool,
}

impl Default for Values {
    fn default() -> Self {
        Values {
            appearance: Appearance::System,
            language: LanguageChoice::System,
            paper_formats: FACTORY_SELECTION.iter().map(|id| id.to_string()).collect(),
            format_check: true,
            custom_formats: Vec::new(),
            output_profile: ProfileSetting::First,
            output_profile_name: String::new(),
            ask_before_export: false,
            output_place: OutputPlace::Beside,
            output_subfolder: None,
            output_folder: None,
            output_naming: OutputNaming::DateTimeFirst,
            after_export: AfterExport::Nothing,
            project_place: ProjectPlace::Beside,
            project_folder: None,
            new_project_settings: None,
            settings_pane: Pane::General,
            links_preview: true,
        }
    }
}

pub const CUSTOM_FORMAT_RANGE: std::ops::RangeInclusive<f64> = 10.0..=5000.0;

impl Values {
    fn from_map(stored: &Map<String, Value>) -> Values {
        let mut merged = to_map(&Values::default());
        for (key, value) in stored {
            if !merged.contains_key(key) {
                continue;
            }
            let mut trial = merged.clone();
            trial.insert(key.clone(), value.clone());
            if from_map::<Values>(&trial).is_some() {
                merged = trial;
            }
        }
        from_map(&merged).unwrap_or_default()
    }

    pub fn shows_print_condition_notice(&self) -> bool {
        self.output_profile != ProfileSetting::None
    }

    pub fn language(&self, env: impl Fn(&str) -> Option<String>) -> Language {
        self.language
            .language()
            .unwrap_or_else(|| system_language(env))
    }

    pub fn custom_formats(&self) -> Vec<PaperFormat> {
        self.custom_formats
            .iter()
            .filter_map(|id| PaperFormat::sized_from_id(id))
            .collect()
    }

    pub fn known_formats(&self) -> Vec<PaperFormat> {
        let mut formats = paper::all();
        formats.extend(self.custom_formats());
        formats
    }

    pub fn selected_formats(&self) -> Vec<PaperFormat> {
        self.known_formats()
            .into_iter()
            .filter(|f| self.paper_formats.contains(&f.id))
            .collect()
    }

    pub fn add_custom_format(&mut self, width_mm: f64, height_mm: f64) -> bool {
        if !CUSTOM_FORMAT_RANGE.contains(&width_mm) || !CUSTOM_FORMAT_RANGE.contains(&height_mm) {
            return false;
        }
        let format = PaperFormat::sized(CUSTOM_PREFIX, width_mm, height_mm);
        let known = self.known_formats().iter().any(|f| {
            (f.short_mm - format.short_mm).abs() < 0.05 && (f.long_mm - format.long_mm).abs() < 0.05
        });
        if known {
            return false;
        }
        self.paper_formats.insert(format.id.clone());
        self.custom_formats.push(format.id);
        true
    }

    pub fn remove_custom_format(&mut self, id: &str) {
        self.custom_formats.retain(|f| f != id);
        self.paper_formats.remove(id);
    }

    pub fn subfolder_text(&self) -> String {
        self.output_subfolder
            .clone()
            .unwrap_or_else(crate::texts::default_subfolder)
    }

    pub fn subfolder_name(&self) -> String {
        let name: String = self
            .subfolder_text()
            .trim()
            .chars()
            .map(|c| match c {
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
                c if c.is_control() => '-',
                c => c,
            })
            .collect();
        if name.starts_with('.') {
            String::new()
        } else {
            name
        }
    }

    pub fn output_directory(&self, anchor: &Path) -> PathBuf {
        let beside = anchor.parent().unwrap_or(Path::new("")).to_path_buf();
        match self.output_place {
            OutputPlace::Beside => beside,
            OutputPlace::Subfolder => match self.subfolder_name() {
                name if name.is_empty() => beside,
                name => beside.join(name),
            },
            OutputPlace::Fixed => existing(self.output_folder.as_deref()).unwrap_or(beside),
        }
    }

    pub fn project_directory(&self, first_pdf: Option<&Path>) -> Option<PathBuf> {
        let beside = first_pdf.and_then(Path::parent).map(Path::to_path_buf);
        match self.project_place {
            ProjectPlace::Beside => beside,
            ProjectPlace::Fixed => existing(self.project_folder.as_deref()).or(beside),
        }
    }

    pub fn new_project_defaults(&self) -> ProjectSettings {
        self.new_project_settings.clone().unwrap_or_default()
    }

    pub fn defaults_from(settings: &ProjectSettings) -> ProjectSettings {
        let mut defaults = settings.clone();
        defaults.signatures.clear();
        defaults.signatures_touched = false;
        defaults.split_penultimate = false;
        defaults
    }

    pub fn set_new_project_defaults(&mut self, settings: Option<&ProjectSettings>) {
        let defaults = settings.map(Self::defaults_from);
        self.new_project_settings = defaults.filter(|d| *d != ProjectSettings::default());
    }
}

pub fn existing(folder: Option<&Path>) -> Option<PathBuf> {
    folder.filter(|f| f.is_dir()).map(Path::to_path_buf)
}

fn to_map<T: Serialize>(value: &T) -> Map<String, Value> {
    match serde_json::to_value(value) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

fn from_map<T: DeserializeOwned>(map: &Map<String, Value>) -> Option<T> {
    serde_json::from_value(Value::Object(map.clone())).ok()
}

#[derive(Debug, Default)]
pub struct Preferences {
    values: Values,
    stored: Map<String, Value>,
    dir: Option<PathBuf>,
}

impl Preferences {
    pub fn load() -> Self {
        Self::in_dir(config_dir())
    }

    pub fn in_dir(dir: Option<PathBuf>) -> Self {
        let stored = dir
            .as_deref()
            .and_then(|d| std::fs::read(d.join(SETTINGS_FILE)).ok())
            .and_then(|data| serde_json::from_slice::<Value>(&data).ok())
            .and_then(|value| match value {
                Value::Object(map) => Some(map),
                _ => None,
            })
            .unwrap_or_default();
        Preferences {
            values: Values::from_map(&stored),
            stored,
            dir,
        }
    }

    pub fn values(&self) -> &Values {
        &self.values
    }

    pub fn update(&mut self, change: impl FnOnce(&mut Values)) {
        let before = self.values.clone();
        change(&mut self.values);
        if self.values != before
            && let Err(error) = self.save()
        {
            eprintln!("{SETTINGS_FILE}: {error}");
        }
    }

    fn save(&mut self) -> std::io::Result<()> {
        let mut map = self.stored.clone();
        map.extend(to_map(&self.values));
        self.stored = map;
        let Some(dir) = &self.dir else {
            return Ok(());
        };
        let json = serde_json::to_vec_pretty(&self.stored).map_err(std::io::Error::other)?;
        write_atomically(&dir.join(SETTINGS_FILE), &json)
    }

    fn profile_path(&self) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join(PROFILE_FILE))
    }

    pub fn stored_profile(&self) -> Option<IccProfile> {
        let data = std::fs::read(self.profile_path()?).ok()?;
        let name = match self.values.output_profile_name.trim() {
            "" => profile_description(&data).unwrap_or_default(),
            name => name.to_string(),
        };
        IccProfile::from_bytes(data, &name)
    }

    pub fn select(&mut self, setting: ProfileSetting) {
        self.update(|v| v.output_profile = setting);
    }

    pub fn use_profile(&mut self, profile: &IccProfile) -> bool {
        if IccProfile::from_bytes(profile.data.clone(), &profile.name).is_none() {
            return false;
        }
        let Some(path) = self.profile_path() else {
            return false;
        };
        if let Err(error) = write_atomically(&path, &profile.data) {
            eprintln!("{PROFILE_FILE}: {error}");
            return false;
        }
        self.update(|v| {
            v.output_profile = ProfileSetting::Custom;
            v.output_profile_name = profile.name.clone();
        });
        true
    }

    pub fn export_options(&self) -> ExportOptions {
        let output_profile = match self.values.output_profile {
            ProfileSetting::First => OutputProfile::FromFirstPdf,
            ProfileSetting::None => OutputProfile::None,
            ProfileSetting::Custom => self
                .stored_profile()
                .map_or(OutputProfile::FromFirstPdf, OutputProfile::Profile),
        };
        ExportOptions {
            output_profile,
            ..ExportOptions::default()
        }
    }
}

pub fn write_atomically(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    let temporary = path.with_file_name(name);
    std::fs::write(&temporary, data)?;
    std::fs::rename(&temporary, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&temporary);
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use imposematic_core::sample::{IccDescription, icc_profile};

    pub(crate) struct TempDir(pub PathBuf);

    impl TempDir {
        pub(crate) fn new(name: &str) -> TempDir {
            let dir = std::env::temp_dir()
                .join(format!("imposematic-prefs-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    pub(crate) fn cmyk(name: &str) -> IccProfile {
        let data = icc_profile(b"CMYK", b"prtr", IccDescription::V2(name));
        IccProfile::from_bytes(data, name).unwrap()
    }

    #[test]
    fn tests_have_no_config_dir() {
        assert_eq!(config_dir(), None);
        let mut preferences = Preferences::load();
        preferences.update(|v| v.ask_before_export = true);
        assert!(preferences.values().ask_before_export);
    }

    #[test]
    fn defaults_without_file() {
        let dir = TempDir::new("leer");
        let preferences = Preferences::in_dir(Some(dir.0.clone()));
        assert_eq!(*preferences.values(), Values::default());
        assert_eq!(preferences.values().output_profile, ProfileSetting::First);
        assert!(!preferences.values().ask_before_export);
        assert_eq!(preferences.export_options(), ExportOptions::default());
        assert!(!dir.0.join(SETTINGS_FILE).exists());
    }

    #[test]
    fn writes_and_reads() {
        let dir = TempDir::new("schreiben");
        let mut preferences = Preferences::in_dir(Some(dir.0.clone()));
        preferences.update(|v| v.ask_before_export = true);
        preferences.select(ProfileSetting::None);
        let json: Value =
            serde_json::from_slice(&std::fs::read(dir.0.join(SETTINGS_FILE)).unwrap()).unwrap();
        assert_eq!(json["outputProfile"], "none");
        assert_eq!(json["outputProfileName"], "");
        assert_eq!(json["askBeforeExport"], true);
        assert!(!dir.0.join("settings.json.tmp").exists());

        let again = Preferences::in_dir(Some(dir.0.clone()));
        assert_eq!(again.values().output_profile, ProfileSetting::None);
        assert!(again.values().ask_before_export);
        assert_eq!(again.export_options().output_profile, OutputProfile::None);
    }

    #[test]
    fn tolerates_unknown_missing_and_broken_keys() {
        let dir = TempDir::new("fremd");
        let file = dir.0.join(SETTINGS_FILE);
        std::fs::write(
            &file,
            r#"{ "outputProfile": "irgendwas", "askBeforeExport": true,
                 "outputProfileName": 7, "theme": "dark", "formats": [1, 2] }"#,
        )
        .unwrap();
        let mut preferences = Preferences::in_dir(Some(dir.0.clone()));
        assert_eq!(preferences.values().output_profile, ProfileSetting::First);
        assert_eq!(preferences.values().output_profile_name, "");
        assert!(preferences.values().ask_before_export);

        preferences.select(ProfileSetting::None);
        let json: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(json["theme"], "dark");
        assert_eq!(json["formats"], serde_json::json!([1, 2]));
        assert_eq!(json["outputProfile"], "none");
        assert_eq!(json["outputProfileName"], "");

        std::fs::write(&file, "[1, 2, 3]").unwrap();
        assert_eq!(
            *Preferences::in_dir(Some(dir.0.clone())).values(),
            Values::default()
        );
        std::fs::write(&file, "kaputt").unwrap();
        assert_eq!(
            *Preferences::in_dir(Some(dir.0.clone())).values(),
            Values::default()
        );
    }

    #[test]
    fn profile_copy() {
        let dir = TempDir::new("profil");
        let mut preferences = Preferences::in_dir(Some(dir.0.clone()));
        let profile = cmyk("ISO Coated v2");
        assert!(preferences.use_profile(&profile));
        assert_eq!(preferences.values().output_profile, ProfileSetting::Custom);
        assert_eq!(preferences.values().output_profile_name, "ISO Coated v2");
        assert_eq!(
            std::fs::read(dir.0.join(PROFILE_FILE)).unwrap(),
            profile.data
        );
        assert_eq!(
            preferences.export_options().output_profile,
            OutputProfile::Profile(profile.clone())
        );

        let again = Preferences::in_dir(Some(dir.0.clone()));
        assert_eq!(
            again.export_options().output_profile,
            OutputProfile::Profile(profile.clone())
        );

        let mut broken = profile.clone();
        broken.data = b"kein Profil".to_vec();
        broken.name = "Kaputt".to_string();
        assert!(!preferences.use_profile(&broken));
        assert_eq!(preferences.values().output_profile_name, "ISO Coated v2");
        assert_eq!(
            std::fs::read(dir.0.join(PROFILE_FILE)).unwrap(),
            profile.data
        );
    }

    #[test]
    fn unreadable_copy_falls_back_to_first_pdf() {
        let dir = TempDir::new("rueckfall");
        let mut preferences = Preferences::in_dir(Some(dir.0.clone()));
        assert!(preferences.use_profile(&cmyk("Eigenes")));
        std::fs::write(dir.0.join(PROFILE_FILE), b"x").unwrap();
        assert_eq!(
            preferences.export_options().output_profile,
            OutputProfile::FromFirstPdf
        );
        std::fs::remove_file(dir.0.join(PROFILE_FILE)).unwrap();
        let again = Preferences::in_dir(Some(dir.0.clone()));
        assert_eq!(again.values().output_profile, ProfileSetting::Custom);
        assert_eq!(
            again.export_options().output_profile,
            OutputProfile::FromFirstPdf
        );
        let mut memory = Preferences::in_dir(None);
        assert!(!memory.use_profile(&cmyk("Eigenes")));
        assert_eq!(memory.values().output_profile, ProfileSetting::First);
    }

    #[test]
    fn m7_values_round_trip() {
        let dir = TempDir::new("m7");
        let mut preferences = Preferences::in_dir(Some(dir.0.clone()));
        let settings = ProjectSettings {
            signatures: vec![16, 8],
            signatures_touched: true,
            thickness_text: "0,1".to_string(),
            ..ProjectSettings::default()
        };
        preferences.update(|v| {
            v.appearance = Appearance::Dark;
            v.language = LanguageChoice::Ja;
            v.format_check = false;
            assert!(v.add_custom_format(280.0, 210.0));
            v.output_place = OutputPlace::Subfolder;
            v.output_subfolder = Some("Ausgabe".to_string());
            v.output_folder = Some(PathBuf::from("/nirgends"));
            v.output_naming = OutputNaming::DateTimeLast;
            v.after_export = AfterExport::Reveal;
            v.project_place = ProjectPlace::Fixed;
            v.set_new_project_defaults(Some(&settings));
            v.settings_pane = Pane::Formats;
            v.links_preview = false;
        });
        let json: Value =
            serde_json::from_slice(&std::fs::read(dir.0.join(SETTINGS_FILE)).unwrap()).unwrap();
        assert_eq!(json["appearance"], "dark");
        assert_eq!(json["language"], "ja");
        assert_eq!(json["outputPlace"], "subfolder");
        assert_eq!(json["outputNaming"], "dateTimeLast");
        assert_eq!(json["afterExport"], "reveal");
        assert_eq!(json["settingsPane"], "formats");
        assert_eq!(json["customFormats"], serde_json::json!(["custom.210x280"]));
        assert_eq!(json["newProjectSettings"]["thickness"], "0,1");
        let again = Preferences::in_dir(Some(dir.0.clone()));
        assert_eq!(again.values(), preferences.values());
        let defaults = again.values().new_project_defaults();
        assert!(defaults.signatures.is_empty() && !defaults.signatures_touched);
        assert_eq!(defaults.thickness_text, "0,1");

        std::fs::write(
            dir.0.join(SETTINGS_FILE),
            r#"{ "appearance": "lila", "language": "en", "paperFormats": "A4",
                 "newProjectSettings": { "mode": "heft" }, "linksPreview": false }"#,
        )
        .unwrap();
        let broken = Preferences::in_dir(Some(dir.0.clone()));
        assert_eq!(broken.values().appearance, Appearance::System);
        assert_eq!(broken.values().language, LanguageChoice::En);
        assert_eq!(
            broken.values().paper_formats,
            Values::default().paper_formats
        );
        assert_eq!(broken.values().new_project_settings, None);
        assert!(!broken.values().links_preview);
    }

    #[test]
    fn language_choice() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |key: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, v)| v.to_string())
            }
        };
        let mut values = Values::default();
        assert_eq!(
            values.language(env(&[("LANG", "en_US.UTF-8")])),
            Language::En
        );
        assert_eq!(
            values.language(env(&[("LC_ALL", "C"), ("LANG", "ja_JP.UTF-8")])),
            Language::Ja
        );
        assert_eq!(values.language(env(&[("LANG", "fr_FR")])), Language::De);
        assert_eq!(
            values.language(env(&[
                (PREFERRED_LANGUAGES, "fr-FR,ja-JP,de-DE"),
                ("LANG", "en_US.UTF-8")
            ])),
            Language::Ja
        );
        assert_eq!(
            values.language(env(&[(PREFERRED_LANGUAGES, "fr-FR"), ("LANG", "en_US")])),
            Language::En
        );
        values.language = LanguageChoice::En;
        assert_eq!(values.language(env(&[("LANG", "ja_JP")])), Language::En);
    }

    #[test]
    fn formats() {
        let mut values = Values::default();
        let names = |formats: Vec<PaperFormat>| -> Vec<String> {
            formats.into_iter().map(|f| f.name).collect()
        };
        assert_eq!(
            names(values.selected_formats()),
            ["A6", "A5", "A4", "A3", "SRA3"]
        );
        assert!(!values.add_custom_format(9.0, 200.0));
        assert!(!values.add_custom_format(200.0, 5001.0));
        assert!(!values.add_custom_format(297.0, 210.0));
        assert!(!values.add_custom_format(500.0, 350.0));
        assert!(values.add_custom_format(330.0, 480.0));
        assert!(!values.add_custom_format(480.0, 330.0));
        assert_eq!(values.custom_formats, ["custom.330x480"]);
        assert_eq!(
            names(values.selected_formats()).last().map(String::as_str),
            Some("330 × 480")
        );
        values.paper_formats.remove("din.a6");
        values.paper_formats.insert("us.letter".to_string());
        assert_eq!(
            names(values.selected_formats()),
            ["A5", "A4", "A3", "SRA3", "Letter", "330 × 480"]
        );
        values.remove_custom_format("custom.330x480");
        assert!(values.custom_formats.is_empty());
        assert!(!values.paper_formats.contains("custom.330x480"));
    }

    #[test]
    fn output_names_and_places() {
        let at = jiff::civil::date(2026, 10, 8).at(14, 32, 5, 0);
        let names: Vec<String> = OutputNaming::ALL
            .iter()
            .map(|n| n.file_name("Festschrift", &at))
            .collect();
        assert_eq!(
            names,
            [
                "2026-10-08_14-32_Festschrift_imposed.pdf",
                "2026-10-08_Festschrift_imposed.pdf",
                "Festschrift_imposed_2026-10-08_14-32.pdf",
                "Festschrift_imposed.pdf",
            ]
        );

        let dir = TempDir::new("orte");
        let project = dir.0.join("Heft.impo");
        let mut values = Values::default();
        assert_eq!(values.output_directory(&project), dir.0);
        values.output_place = OutputPlace::Subfolder;
        imposematic_core::i18n::with_language_override(Language::De, || {
            assert_eq!(values.output_directory(&project), dir.0.join("Druck"));
        });
        values.output_subfolder = Some(" a/b:c ".to_string());
        assert_eq!(values.subfolder_name(), "a-b-c");
        assert_eq!(values.output_directory(&project), dir.0.join("a-b-c"));
        for hidden in ["..", ".geheim", "  "] {
            values.output_subfolder = Some(hidden.to_string());
            assert_eq!(values.output_directory(&project), dir.0);
        }
        values.output_place = OutputPlace::Fixed;
        values.output_folder = Some(dir.0.join("fehlt"));
        assert_eq!(values.output_directory(&project), dir.0);
        let fixed = dir.0.join("Druckerei");
        std::fs::create_dir_all(&fixed).unwrap();
        values.output_folder = Some(fixed.clone());
        assert_eq!(values.output_directory(&project), fixed);

        let pdf = dir.0.join("pdf").join("a.pdf");
        assert_eq!(
            values.project_directory(Some(&pdf)),
            Some(dir.0.join("pdf"))
        );
        assert_eq!(values.project_directory(None), None);
        values.project_place = ProjectPlace::Fixed;
        assert_eq!(
            values.project_directory(Some(&pdf)),
            Some(dir.0.join("pdf"))
        );
        values.project_folder = Some(fixed.clone());
        assert_eq!(values.project_directory(None), Some(fixed));
    }

    #[test]
    fn new_project_defaults() {
        let mut values = Values::default();
        let mut settings = ProjectSettings {
            signatures: vec![8, 8],
            signatures_touched: true,
            split_penultimate: true,
            ..ProjectSettings::default()
        };
        values.set_new_project_defaults(Some(&settings));
        assert_eq!(values.new_project_settings, None);
        settings.crop_marks = !settings.crop_marks;
        values.set_new_project_defaults(Some(&settings));
        let defaults = values.new_project_defaults();
        assert_eq!(defaults.crop_marks, settings.crop_marks);
        assert!(defaults.signatures.is_empty());
        assert!(!defaults.split_penultimate);
        values.set_new_project_defaults(None);
        assert_eq!(values.new_project_defaults(), ProjectSettings::default());
    }

    #[test]
    fn print_condition_notice_unless_none() {
        let mut values = Values::default();
        assert!(values.shows_print_condition_notice());
        values.output_profile = ProfileSetting::None;
        assert!(!values.shows_print_condition_notice());
        values.output_profile = ProfileSetting::Custom;
        assert!(values.shows_print_condition_notice());
    }
}
