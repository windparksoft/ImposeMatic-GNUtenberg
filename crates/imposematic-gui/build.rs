// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

const ICO: &str = "assets/icon/windows/imposematic-gnutenberg.ico";

fn main() {
    println!("cargo:rerun-if-changed={ICO}");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        windows_resource();
    }
}

#[cfg(windows)]
fn windows_resource() {
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon(ICO)
        .set("ProductName", "ImposeMatic GNUtenberg")
        .set("FileDescription", "ImposeMatic GNUtenberg")
        .set("CompanyName", "windpark soft")
        .set("LegalCopyright", "windpark soft · GPL-3.0-or-later")
        .set("OriginalFilename", "imposematic-gui.exe")
        .set("InternalName", "imposematic-gui");
    resource
        .compile()
        .expect("Windows-Ressource (Icon, Versionsangaben) übersetzen");
}

#[cfg(not(windows))]
fn windows_resource() {
    println!(
        "cargo:warning=Ohne Windows-Ressource gebaut: Icon und Versionsangaben fehlen in der .exe"
    );
}
