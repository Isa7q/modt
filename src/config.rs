//! Module and theme files: the user's `~/.config/modt` over the defaults built into the binary.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// (path under `.config/modt`, contents shipped with the binary).
pub const DEFAULTS: &[(&str, &str)] = &[
    (
        "config.d/00-logo.yml",
        include_str!("../.config/modt/config.d/00-logo.yml"),
    ),
    (
        "config.d/01-system.yml",
        include_str!("../.config/modt/config.d/01-system.yml"),
    ),
    (
        "config.d/01-temperature.yaml",
        include_str!("../.config/modt/config.d/01-temperature.yaml"),
    ),
    (
        "config.d/02-docker.yml",
        include_str!("../.config/modt/config.d/02-docker.yml"),
    ),
    (
        "config.d/03-disk.yml",
        include_str!("../.config/modt/config.d/03-disk.yml"),
    ),
    ("language.yml", include_str!("../.config/modt/language.yml")),
    ("theme.yml", include_str!("../.config/modt/theme.yml")),
];

pub fn config_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| Path::new(&home).join(".config/modt"))
}

pub fn default_of(name: &str) -> &'static str {
    DEFAULTS
        .iter()
        .find(|(n, _)| *n == name)
        .map_or("", |(_, content)| content)
}

/// The user's copy of `name`, or the built-in one.
pub fn read(name: &str) -> String {
    config_dir()
        .and_then(|dir| fs::read_to_string(dir.join(name)).ok())
        .unwrap_or_else(|| default_of(name).to_string())
}

/// Module files in name order: the user's `config.d` if it exists, else the built-in set.
pub fn modules() -> Vec<String> {
    let user = config_dir()
        .map(|d| d.join("config.d"))
        .and_then(|d| fs::read_dir(d).ok());
    match user {
        Some(entries) => {
            let mut files: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "yml" || x == "yaml"))
                .collect();
            files.sort();
            files
                .iter()
                .filter_map(|p| fs::read_to_string(p).ok())
                .collect()
        }
        None => DEFAULTS
            .iter()
            .filter(|(name, _)| name.starts_with("config.d/"))
            .map(|(_, content)| content.to_string())
            .collect(),
    }
}

/// Writes the missing default files. Existing files and links are never touched.
pub fn init(dir: &Path) -> std::io::Result<usize> {
    let mut created = 0;
    for (name, content) in DEFAULTS {
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                file.write_all(content.as_bytes())?;
                created += 1;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Ok(created)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("motd-init-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("theme.yml"), "mine").unwrap();

        assert_eq!(init(&dir).unwrap(), DEFAULTS.len() - 1);
        assert_eq!(init(&dir).unwrap(), 0);
        assert_eq!(fs::read_to_string(dir.join("theme.yml")).unwrap(), "mine");
        fs::remove_dir_all(&dir).unwrap();
    }
}
