// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::sync::{Arc, OnceLock};

use eframe::egui::IconData;

pub const APP_ID: &str = "de.windparksoft.ImposeMaticGNUtenberg";

#[cfg_attr(not(test), allow(dead_code))]
pub const ICON_NAME: &str = "imposematic-gnutenberg";

#[cfg(target_os = "windows")]
const PNG: &[u8] = include_bytes!("../assets/icon/windows/png/256.png");
#[cfg(target_os = "macos")]
const PNG: &[u8] = include_bytes!("../assets/icon/macos/png/256.png");
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const PNG: &[u8] =
    include_bytes!("../assets/icon/linux/hicolor/256x256/apps/imposematic-gnutenberg.png");

pub fn window_icon() -> Option<Arc<IconData>> {
    static ICON: OnceLock<Option<Arc<IconData>>> = OnceLock::new();
    ICON.get_or_init(|| eframe::icon_data::from_png_bytes(PNG).ok().map(Arc::new))
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eingebettetes_icon_ist_lesbar() {
        let icon = window_icon().expect("Icon dekodierbar");
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
    }

    #[test]
    fn linux_paket_passt_zum_programm() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packaging/linux");
        let read = |name: String| {
            std::fs::read_to_string(format!("{dir}/{name}"))
                .unwrap_or_else(|e| panic!("{name}: {e}"))
        };
        let desktop = read(format!("{APP_ID}.desktop"));
        let metainfo = read(format!("{APP_ID}.metainfo.xml"));
        let mime = read(format!("{APP_ID}.xml"));
        let mime_type = "application/x-imposematic-project";

        assert!(desktop.contains(&format!("\nIcon={ICON_NAME}\n")));
        assert!(desktop.contains(&format!("\nStartupWMClass={APP_ID}\n")));
        assert!(desktop.contains(&format!("\nMimeType={mime_type};application/pdf;\n")));
        assert!(desktop.contains("\nExec=imposematic-gui %F\n"));
        assert!(desktop.contains(&format!("\nName={}\n", crate::APP_NAME)));

        assert!(metainfo.contains(&format!("<id>{APP_ID}</id>")));
        assert!(metainfo.contains(&format!(
            "<launchable type=\"desktop-id\">{APP_ID}.desktop</launchable>"
        )));
        assert!(metainfo.contains(&format!("<mediatype>{mime_type}</mediatype>")));
        let release = metainfo
            .split("<release version=\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .expect("<release> in metainfo");
        assert_eq!(release, env!("CARGO_PKG_VERSION"));

        assert!(mime.contains(&format!("<mime-type type=\"{mime_type}\">")));
        assert!(mime.contains("<glob pattern=\"*.impo\"/>"));
        assert!(mime.contains(&format!("<icon name=\"{ICON_NAME}\"/>")));

        let icon = format!(
            "{}/assets/icon/linux/hicolor/scalable/apps/{ICON_NAME}.svg",
            env!("CARGO_MANIFEST_DIR")
        );
        assert!(std::path::Path::new(&icon).is_file(), "{icon}");
    }

    #[test]
    fn macos_paket_passt_zum_programm() {
        use imposematic_core::i18n::{Language, with_language_override};

        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packaging/macos");
        let read = |name: &str| {
            std::fs::read_to_string(format!("{dir}/{name}"))
                .unwrap_or_else(|e| panic!("{name}: {e}"))
        };
        let plist: String = read("Info.plist").lines().map(str::trim).collect();
        let entry = |key: &str, value: &str| format!("<key>{key}</key><string>{value}</string>");
        assert!(plist.contains(&entry("CFBundleIdentifier", APP_ID)));
        assert!(plist.contains(&entry("CFBundleName", crate::APP_NAME)));
        assert!(plist.contains(&entry("CFBundleExecutable", crate::APP_NAME)));
        assert!(plist.contains(&entry("CFBundleIconFile", ICON_NAME)));
        assert!(plist.contains(&entry("CFBundleShortVersionString", "@VERSION@")));
        assert!(plist.contains("<key>UTImportedTypeDeclarations</key>"));
        assert!(!plist.contains("<key>UTExportedTypeDeclarations</key>"));
        assert!(plist.contains("<string>de.windparksoft.imposematic.project</string>"));
        assert!(plist.contains("<string>impo</string>"));
        assert!(plist.contains("<string>application/x-imposematic-project</string>"));
        assert!(plist.contains("<string>com.adobe.pdf</string>"));

        let icns = format!(
            "{}/assets/icon/macos/{ICON_NAME}.icns",
            env!("CARGO_MANIFEST_DIR")
        );
        assert!(std::path::Path::new(&icns).is_file(), "{icns}");

        let german = with_language_override(Language::De, crate::texts::project_file_type);
        assert!(plist.contains(&entry("CFBundleTypeName", &german)));
        for (language, code) in [
            (Language::De, "de"),
            (Language::En, "en"),
            (Language::Ja, "ja"),
        ] {
            let strings = read(&format!("{code}.lproj/InfoPlist.strings"));
            let name = with_language_override(language, crate::texts::project_file_type);
            assert!(
                strings.contains(&format!("\"{german}\" = \"{name}\";")),
                "{code}.lproj: {name}"
            );
        }
    }
}
