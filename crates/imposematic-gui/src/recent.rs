// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::path::{Path, PathBuf};

use imposematic_core::project::{display_names, is_project_path};
use serde::{Deserialize, Serialize};

use crate::preferences::{config_dir, write_atomically};

pub const LIMIT: usize = 10;

const FILE_NAME: &str = "recent-projects.json";

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stored {
    #[serde(default)]
    recent_projects: Vec<PathBuf>,
}

#[derive(Debug, Default)]
pub struct RecentProjects {
    paths: Vec<PathBuf>,
    file: Option<PathBuf>,
}

impl RecentProjects {
    pub fn load() -> Self {
        Self::at(config_dir().map(|d| d.join(FILE_NAME)))
    }

    pub fn at(file: Option<PathBuf>) -> Self {
        let paths = file
            .as_deref()
            .and_then(|f| std::fs::read(f).ok())
            .and_then(|data| serde_json::from_slice::<Stored>(&data).ok())
            .map(|stored| stored.recent_projects)
            .unwrap_or_default();
        let mut recent = RecentProjects {
            paths: Vec::new(),
            file,
        };
        for path in paths.into_iter().filter(|p| is_project_path(p)) {
            if !recent.paths.contains(&path) && recent.paths.len() < LIMIT {
                recent.paths.push(path);
            }
        }
        recent
    }

    pub fn note(&mut self, path: &Path) {
        self.paths.retain(|p| p != path);
        self.paths.insert(0, path.to_path_buf());
        self.paths.truncate(LIMIT);
        self.save();
    }

    pub fn clear(&mut self) {
        self.paths.clear();
        self.save();
    }

    pub fn entries(&self) -> Vec<(PathBuf, String)> {
        let existing: Vec<PathBuf> = self.paths.iter().filter(|p| p.is_file()).cloned().collect();
        let names = display_names(&existing);
        existing
            .into_iter()
            .map(|path| {
                let name = names.get(&path).cloned().unwrap_or_default();
                (path, name)
            })
            .collect()
    }

    fn save(&self) {
        let Some(file) = &self.file else {
            return;
        };
        let stored = Stored {
            recent_projects: self.paths.clone(),
        };
        let Ok(json) = serde_json::to_vec_pretty(&stored) else {
            return;
        };
        let _ = write_atomically(file, &json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_recent_projects() {
        let dir = std::env::temp_dir().join(format!("imposematic-recent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("a")).unwrap();
        std::fs::create_dir_all(dir.join("b")).unwrap();
        let heft_a = dir.join("a/Heft.impo");
        let heft_b = dir.join("b/Heft.impo");
        let zine = dir.join("a/Zine.impo");
        for path in [&heft_a, &heft_b, &zine] {
            std::fs::write(path, "{}").unwrap();
        }
        let file = dir.join("config/recent-projects.json");

        let mut recent = RecentProjects::at(Some(file.clone()));
        assert!(recent.entries().is_empty());
        recent.note(&heft_a);
        recent.note(&zine);
        recent.note(&heft_b);
        recent.note(&zine);
        let names: Vec<String> = recent.entries().into_iter().map(|(_, n)| n).collect();
        assert_eq!(names, ["Zine", "Heft — b", "Heft — a"]);

        std::fs::remove_file(&heft_b).unwrap();
        let reloaded = RecentProjects::at(Some(file.clone()));
        let paths: Vec<PathBuf> = reloaded.entries().into_iter().map(|(p, _)| p).collect();
        assert_eq!(paths, [zine.clone(), heft_a.clone()]);

        let mut many = RecentProjects::at(None);
        for i in 0..LIMIT + 3 {
            many.note(&dir.join(format!("{i}.impo")));
        }
        assert_eq!(many.paths.len(), LIMIT);
        assert_eq!(many.paths[0], dir.join(format!("{}.impo", LIMIT + 2)));

        let mut cleared = RecentProjects::at(Some(file.clone()));
        cleared.clear();
        assert!(RecentProjects::at(Some(file)).entries().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
