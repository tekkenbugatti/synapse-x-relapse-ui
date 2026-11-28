//! Discover scripts in the user's primary scripts folder.
//!
//! Default is `~/relapse-scripts-tmpdir`. Override with `RELAPSE_SCRIPTS_DIR`
//! (or `RELAPSE_WORKSPACE`) or `scripts_dir` in the UI config file.
//! Only `.lua` / `.luau` files are listed; nothing is executed here.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct ScriptFile {
    pub path: PathBuf,
    pub name: String,
    pub display: String,
}

/// The primary folder for the user's scripts.
pub fn scripts_dir() -> PathBuf {
    for key in ["RELAPSE_SCRIPTS_DIR", "RELAPSE_WORKSPACE"] {
        if let Ok(path) = std::env::var(key) {
            if !path.trim().is_empty() {
                return PathBuf::from(path);
            }
        }
    }

    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    let config_home = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(&home).join(".config"));
    let config_path = config_home.join("relapse-ui-synapse-style/config.json");
    if let Ok(text) = std::fs::read_to_string(&config_path) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(dir) = value
                .get("scripts_dir")
                .or_else(|| value.get("scripts_folder"))
                .and_then(|value| value.as_str())
            {
                if !dir.trim().is_empty() {
                    return PathBuf::from(dir);
                }
            }
        }
    }

    PathBuf::from(home).join("relapse-scripts-tmpdir")
}

/// Recursively list script files, relative paths first, capped for safety.
pub fn list_scripts() -> Vec<ScriptFile> {
    let root = scripts_dir();
    let mut scripts = Vec::new();
    collect(&root, &root, &mut scripts, 0);
    scripts.sort_by(|left, right| left.display.cmp(&right.display));
    scripts
}

fn collect(dir: &Path, root: &Path, scripts: &mut Vec<ScriptFile>, depth: usize) {
    if depth > 4 || scripts.len() >= 200 {
        return;
    }

    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, root, scripts, depth + 1);
        } else if is_script(&path) {
            let display = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| display.clone());
            scripts.push(ScriptFile {
                path,
                name,
                display,
            });
        }
    }
}

fn is_script(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("lua") | Some("luau")
    )
}

pub fn read_script(path: &Path) -> std::io::Result<String> {
    let bytes = std::fs::read(path)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_script_extensions() {
        assert!(is_script(Path::new("a.lua")));
        assert!(is_script(Path::new("b.LUAU")));
        assert!(!is_script(Path::new("notes.txt")));
        assert!(!is_script(Path::new("no_extension")));
    }
}
