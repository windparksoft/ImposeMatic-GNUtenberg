// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::path::Path;
use std::process::Command;

pub fn show_in_folder(path: &Path) -> std::io::Result<()> {
    if !path.exists() {
        let folder = path.parent().unwrap_or(path);
        return open_folder(folder);
    }
    select_file(path)
}

pub fn open_file(path: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    let mut command = Command::new("explorer");
    #[cfg(target_os = "macos")]
    let mut command = Command::new("open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = Command::new("xdg-open");
    command.arg(path).spawn().map(|_| ())
}

pub fn open_url(url: &str) -> std::io::Result<()> {
    if !url.starts_with("https://") {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "nur https-Adressen",
        ));
    }
    #[cfg(windows)]
    let mut command = Command::new("explorer");
    #[cfg(target_os = "macos")]
    let mut command = Command::new("open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = Command::new("xdg-open");
    command
        .arg(url)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
}

#[cfg(windows)]
fn select_file(path: &Path) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    Command::new("explorer")
        .raw_arg(format!("/select,\"{}\"", path.display()))
        .spawn()
        .map(|_| ())
}

#[cfg(windows)]
fn open_folder(folder: &Path) -> std::io::Result<()> {
    Command::new("explorer").arg(folder).spawn().map(|_| ())
}

#[cfg(target_os = "macos")]
fn select_file(path: &Path) -> std::io::Result<()> {
    Command::new("open").arg("-R").arg(path).spawn().map(|_| ())
}

#[cfg(target_os = "macos")]
fn open_folder(folder: &Path) -> std::io::Result<()> {
    Command::new("open").arg(folder).spawn().map(|_| ())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn select_file(path: &Path) -> std::io::Result<()> {
    let shown = Command::new("dbus-send")
        .args([
            "--session",
            "--print-reply",
            "--dest=org.freedesktop.FileManager1",
            "--type=method_call",
            "/org/freedesktop/FileManager1",
            "org.freedesktop.FileManager1.ShowItems",
        ])
        .arg(format!("array:string:{}", file_url(path)))
        .arg("string:")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if shown {
        return Ok(());
    }
    open_folder(path.parent().unwrap_or(path))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn open_folder(folder: &Path) -> std::io::Result<()> {
    Command::new("xdg-open").arg(folder).spawn().map(|_| ())
}

#[cfg(any(test, all(unix, not(target_os = "macos"))))]
pub fn file_url(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let mut url = String::from("file://");
    if !text.starts_with('/') {
        url.push('/');
    }
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':' => {
                url.push(byte as char)
            }
            _ => url.push_str(&format!("%{byte:02X}")),
        }
    }
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        assert_eq!(
            file_url(Path::new("/home/a/Mein Buch/Bögen.pdf")),
            "file:///home/a/Mein%20Buch/B%C3%B6gen.pdf"
        );
        assert_eq!(
            file_url(Path::new(r"C:\Druck\a.pdf")),
            "file:///C:/Druck/a.pdf"
        );
    }
}
