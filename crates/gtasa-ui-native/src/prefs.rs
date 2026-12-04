//! Lightweight persisted desktop editor preferences (recent files & theme).

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EditorPrefs {
    pub dark_mode: bool,
    pub recent_files: Vec<String>,
}

impl Default for EditorPrefs {
    fn default() -> Self {
        Self {
            dark_mode: true,
            recent_files: Vec::new(),
        }
    }
}

impl EditorPrefs {
    pub fn push_recent(&mut self, path: &Path) {
        let s = path.display().to_string();
        self.recent_files.retain(|p| p != &s);
        self.recent_files.insert(0, s);
        self.recent_files.truncate(8);
    }
}

fn prefs_path() -> PathBuf {
    gtasa_service::ai_config_path()
        .parent()
        .map(|p| p.join("editor_prefs.json"))
        .unwrap_or_else(|| PathBuf::from("editor_prefs.json"))
}

pub fn load_prefs() -> EditorPrefs {
    if let Ok(raw) = fs::read_to_string(prefs_path()) {
        if let Ok(p) = serde_json::from_str::<EditorPrefs>(&raw) {
            return p;
        }
    }
    EditorPrefs::default()
}

pub fn save_prefs(prefs: &EditorPrefs) {
    let path = prefs_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(data) = serde_json::to_vec_pretty(prefs) {
        let _ = fs::write(path, data);
    }
}
