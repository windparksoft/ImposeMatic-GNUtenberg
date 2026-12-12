// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::path::{Path, PathBuf};

use eframe::egui::{self, Ui};
use imposematic_core::IccProfile;
use imposematic_core::profiles::{InstalledProfile, installed_cmyk_profiles, load_profile_file};

use crate::preferences::{Preferences, ProfileSetting, Values};
use crate::texts as t;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    First,
    None,
    Profile(String),
    Choose,
}

impl Entry {
    pub fn of(values: &Values) -> Entry {
        match values.output_profile {
            ProfileSetting::First => Entry::First,
            ProfileSetting::None => Entry::None,
            ProfileSetting::Custom => Entry::Profile(values.output_profile_name.clone()),
        }
    }

    pub fn title(&self) -> String {
        match self {
            Entry::First => t::same_as_first_pdf(),
            Entry::None => t::no_profile(),
            Entry::Profile(name) => name.clone(),
            Entry::Choose => t::choose_profile(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ProfileMenu {
    installed: Vec<InstalledProfile>,
    chosen: Option<IccProfile>,
}

impl ProfileMenu {
    pub fn load() -> Self {
        Self::with(installed_cmyk_profiles())
    }

    pub fn with(installed: Vec<InstalledProfile>) -> Self {
        ProfileMenu {
            installed,
            chosen: None,
        }
    }

    pub fn profiles(&self, values: &Values) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        if let Some(chosen) = &self.chosen {
            names.push(chosen.name.clone());
        }
        let name = &values.output_profile_name;
        if values.output_profile == ProfileSetting::Custom
            && !name.is_empty()
            && !self.installed.iter().any(|p| p.name == *name)
        {
            names.push(values.output_profile_name.clone());
        }
        names.extend(self.installed.iter().map(|p| p.name.clone()));
        let mut seen = std::collections::HashSet::new();
        names.retain(|name| seen.insert(name.clone()));
        names
    }

    pub fn choose_file(&mut self, path: &Path) -> Option<Entry> {
        let profile = load_profile_file(path)?;
        let entry = Entry::Profile(profile.name.clone());
        self.chosen = Some(profile);
        Some(entry)
    }

    pub fn apply(&self, entry: &Entry, preferences: &mut Preferences) -> bool {
        if *entry == Entry::of(preferences.values()) {
            return true;
        }
        match entry {
            Entry::First => preferences.select(ProfileSetting::First),
            Entry::None => preferences.select(ProfileSetting::None),
            Entry::Profile(name) => {
                let profile = match &self.chosen {
                    Some(chosen) if chosen.name == *name => Some(chosen.clone()),
                    _ => self
                        .installed
                        .iter()
                        .find(|p| p.name == *name)
                        .and_then(InstalledProfile::load),
                };
                return profile.is_some_and(|p| preferences.use_profile(&p));
            }
            Entry::Choose => return false,
        }
        true
    }
}

pub fn choose_profile_file() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("ICC", &["icc", "icm", "ICC", "ICM"])
        .set_title(t::output_profile())
        .pick_file()
}

pub fn items(ui: &mut Ui, menu: &ProfileMenu, values: &Values, selected: &Entry) -> Option<Entry> {
    let mut clicked = None;
    let mut item = |ui: &mut Ui, entry: Entry| {
        let on = *selected == entry;
        if ui
            .add(egui::Button::selectable(on, entry.title()))
            .clicked()
        {
            clicked = Some(entry);
        }
    };
    item(ui, Entry::First);
    item(ui, Entry::None);
    let profiles = menu.profiles(values);
    if !profiles.is_empty() {
        ui.separator();
        for name in profiles {
            item(ui, Entry::Profile(name));
        }
    }
    ui.separator();
    item(ui, Entry::Choose);
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::tests::{TempDir, cmyk};
    use imposematic_core::OutputProfile;
    use imposematic_core::profiles::cmyk_profiles_in;
    use imposematic_core::sample::{IccDescription, icc_profile};

    fn installed(dir: &TempDir) -> Vec<InstalledProfile> {
        let profiles = dir.0.join("profile");
        std::fs::create_dir_all(&profiles).unwrap();
        for (file, name) in [("b.icc", "Profil 10"), ("a.icc", "Profil 9")] {
            let data = icc_profile(b"CMYK", b"prtr", IccDescription::V2(name));
            std::fs::write(profiles.join(file), data).unwrap();
        }
        let rgb = icc_profile(b"RGB ", b"mntr", IccDescription::V2("Bildschirm"));
        std::fs::write(profiles.join("rgb.icc"), rgb).unwrap();
        cmyk_profiles_in(&[profiles])
    }

    #[test]
    fn order_and_selection() {
        let dir = TempDir::new("auswahl");
        let mut preferences = Preferences::in_dir(Some(dir.0.join("config")));
        let mut menu = ProfileMenu::with(installed(&dir));
        assert_eq!(
            menu.profiles(preferences.values()),
            ["Profil 9", "Profil 10"]
        );
        assert_eq!(Entry::of(preferences.values()), Entry::First);

        let entry = Entry::Profile("Profil 10".to_string());
        assert!(menu.apply(&entry, &mut preferences));
        assert_eq!(Entry::of(preferences.values()), entry);
        let OutputProfile::Profile(profile) = preferences.export_options().output_profile else {
            panic!("eigenes Profil erwartet");
        };
        assert_eq!(profile.name, "Profil 10");
        assert_eq!(
            menu.profiles(preferences.values()),
            ["Profil 9", "Profil 10"]
        );

        let file = dir.0.join("eigen.icm");
        std::fs::write(&file, cmyk("Hausprofil").data).unwrap();
        let chosen = menu.choose_file(&file).unwrap();
        assert_eq!(chosen, Entry::Profile("Hausprofil".to_string()));
        assert_eq!(
            menu.profiles(preferences.values()),
            ["Hausprofil", "Profil 9", "Profil 10"]
        );
        assert_eq!(preferences.values().output_profile_name, "Profil 10");
        assert!(menu.apply(&chosen, &mut preferences));
        assert_eq!(preferences.values().output_profile_name, "Hausprofil");

        std::fs::remove_file(&file).unwrap();
        let preferences = Preferences::in_dir(Some(dir.0.join("config")));
        let menu = ProfileMenu::with(installed(&dir));
        assert_eq!(
            menu.profiles(preferences.values()),
            ["Hausprofil", "Profil 9", "Profil 10"]
        );
        assert!(matches!(
            preferences.export_options().output_profile,
            OutputProfile::Profile(p) if p.name == "Hausprofil"
        ));
    }

    #[test]
    fn first_none_and_failures() {
        let dir = TempDir::new("fehler");
        let mut preferences = Preferences::in_dir(Some(dir.0.join("config")));
        let mut menu = ProfileMenu::with(installed(&dir));
        assert!(menu.apply(&Entry::None, &mut preferences));
        assert_eq!(
            preferences.export_options().output_profile,
            OutputProfile::None
        );
        let text = dir.0.join("kein.icc");
        std::fs::write(&text, "kein Profil").unwrap();
        assert_eq!(menu.choose_file(&text), None);
        assert!(!menu.apply(&Entry::Profile("Fehlt".to_string()), &mut preferences));
        assert!(!menu.apply(&Entry::Choose, &mut preferences));
        assert_eq!(Entry::of(preferences.values()), Entry::None);
        assert!(menu.apply(&Entry::First, &mut preferences));
        assert_eq!(
            preferences.export_options().output_profile,
            OutputProfile::FromFirstPdf
        );
    }
}
