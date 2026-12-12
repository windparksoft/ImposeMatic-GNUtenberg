// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::process::{Command, Stdio};
use std::sync::{Mutex, mpsc};

use eframe::egui;

pub const REPO: &str = "windparksoft/ImposeMatic-GNUtenberg";

const TIMEOUT_SECS: u32 = 15;

fn endpoint() -> String {
    std::env::var("IMPOSEMATIC_UPDATE_ENDPOINT")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| format!("https://api.github.com/repos/{REPO}/releases/latest"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Newer { version: String, page: String },
    Current,
    Unseen,
}

pub enum State {
    Asking,
    Answered(Answer),
}

struct Check {
    asking: Option<mpsc::Receiver<Answer>>,
    answer: Option<Answer>,
}

static CHECK: Mutex<Option<Check>> = Mutex::new(None);

pub fn start(ctx: &egui::Context) {
    let mut check = CHECK.lock().unwrap_or_else(|e| e.into_inner());
    if check.as_ref().is_some_and(|c| c.asking.is_some()) {
        return;
    }
    let (tell, asking) = mpsc::channel();
    let ctx = ctx.clone();
    let started = std::thread::Builder::new()
        .name("neue-version".to_string())
        .spawn(move || {
            let _ = tell.send(ask());
            ctx.request_repaint();
        });
    *check = Some(match started {
        Ok(_) => Check {
            asking: Some(asking),
            answer: None,
        },
        Err(_) => Check {
            asking: None,
            answer: Some(Answer::Unseen),
        },
    });
}

pub fn state() -> Option<State> {
    let mut guard = CHECK.lock().unwrap_or_else(|e| e.into_inner());
    let check = guard.as_mut()?;
    if let Some(asking) = &check.asking {
        match asking.try_recv() {
            Ok(answer) => {
                check.answer = Some(answer);
                check.asking = None;
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                check.answer = Some(Answer::Unseen);
                check.asking = None;
            }
            Err(mpsc::TryRecvError::Empty) => return Some(State::Asking),
        }
    }
    check.answer.clone().map(State::Answered)
}

fn ask() -> Answer {
    match fetch(&endpoint()) {
        Some(text) => read(&text, env!("CARGO_PKG_VERSION")),
        None => Answer::Unseen,
    }
}

fn fetch(url: &str) -> Option<String> {
    let mut command = Command::new("curl");
    command
        .args([
            "--silent",
            "--fail",
            "--location",
            "--max-time",
            &TIMEOUT_SECS.to_string(),
            "--user-agent",
            &format!("ImposeMatic-GNUtenberg/{}", env!("CARGO_PKG_VERSION")),
            "--header",
            "Accept: application/vnd.github+json",
            url,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command.output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn read(json: &str, built: &str) -> Answer {
    let Ok(doc) = serde_json::from_str::<serde_json::Value>(json) else {
        return Answer::Unseen;
    };
    let Some(tag) = doc.get("tag_name").and_then(|v| v.as_str()) else {
        return Answer::Unseen;
    };
    let version = tag.trim().trim_start_matches(['v', 'V']).to_string();
    let page = doc
        .get("html_url")
        .and_then(|v| v.as_str())
        .filter(|url| url.starts_with("https://"))
        .map_or_else(
            || format!("https://github.com/{REPO}/releases/latest"),
            str::to_string,
        );
    match (numbers(&version), numbers(built)) {
        (Some(out), Some(here)) if out > here => Answer::Newer { version, page },
        (Some(_), Some(_)) => Answer::Current,
        _ => Answer::Unseen,
    }
}

fn numbers(version: &str) -> Option<Vec<u64>> {
    let core = version.split(['-', '+']).next()?;
    core.split('.')
        .map(|part| part.trim().parse().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str) -> String {
        format!(r#"{{"tag_name":"{tag}","html_url":"https://github.com/x/y/releases/tag/{tag}"}}"#)
    }

    #[test]
    fn newer_by_numbers_not_letters() {
        assert_eq!(
            read(&release("v0.2.0"), "0.1.0"),
            Answer::Newer {
                version: "0.2.0".into(),
                page: "https://github.com/x/y/releases/tag/v0.2.0".into(),
            }
        );
        assert!(matches!(
            read(&release("v0.10.0"), "0.9.9"),
            Answer::Newer { .. }
        ));
        assert_eq!(read(&release("v0.1.0"), "0.1.0"), Answer::Current);
        assert_eq!(read(&release("0.0.9"), "0.1.0"), Answer::Current);
        assert_eq!(read(&release("v0.2.0-beta.1"), "0.2.0"), Answer::Current);
        assert!(matches!(
            read(&release("v0.3.0"), "0.2.0-beta.1"),
            Answer::Newer { .. }
        ));
        assert_eq!(read(&release("nightly"), "0.1.0"), Answer::Unseen);
        assert_eq!(read("Not Found", "0.1.0"), Answer::Unseen);
        assert_eq!(read(r#"{"message":"Not Found"}"#, "0.1.0"), Answer::Unseen);
    }

    #[test]
    fn page_falls_back_to_releases() {
        let Answer::Newer { page, .. } = read(r#"{"tag_name":"v9.0.0"}"#, "0.1.0") else {
            panic!("neuer erwartet");
        };
        assert_eq!(page, format!("https://github.com/{REPO}/releases/latest"));
    }
}
