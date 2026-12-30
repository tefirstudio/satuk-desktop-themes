use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::export::{SUMS_FILE, THEME_FILE, checksum};

pub use crate::export::MAX_PACK_BYTES;
use crate::preset;
use crate::profiles::Library;

pub const MAX_ENTRIES: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportError {
    NotFound,
    Unreadable(String),
    TooLarge(u64),
    TooMany(usize),
    UnsafePath(String),
    NotRegular(String),
    Checksum(String),
    MissingSums,
    MissingTheme,
    Invalid,
    Exists(String),
    Unavailable,
}

#[derive(Clone, Debug)]
pub struct Imported {
    pub name: String,
    pub path: PathBuf,
}

pub fn import(archive: &Path, dir: &Path) -> Result<Imported, ImportError> {
    let size = fs::metadata(archive)
        .map(|found| found.len())
        .map_err(|_| ImportError::Unreadable(archive.display().to_string()))?;
    if size > MAX_PACK_BYTES {
        return Err(ImportError::TooLarge(size));
    }
    let entries = listing(archive)?;
    if entries.len() > MAX_ENTRIES {
        return Err(ImportError::TooMany(entries.len()));
    }
    for entry in &entries {
        if !safe_entry(entry) {
            return Err(ImportError::UnsafePath(entry.clone()));
        }
    }
    let staging = staging_dir()?;
    let outcome = extract_and_check(archive, dir, &staging);
    let _ = fs::remove_dir_all(&staging);
    outcome
}

fn listing(archive: &Path) -> Result<Vec<String>, ImportError> {
    let output = Command::new("tar")
        .arg("-t")
        .arg("-f")
        .arg(archive)
        .output()
        .map_err(|_| ImportError::Unreadable(archive.display().to_string()))?;
    if !output.status.success() {
        return Err(ImportError::Unreadable(archive.display().to_string()));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(text
        .lines()
        .map(|line| line.strip_prefix("./").unwrap_or(line))
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect())
}

fn safe_entry(entry: &str) -> bool {
    if entry.starts_with('/') || entry.contains("//") || entry.contains('\\') {
        return false;
    }
    entry != "." && !entry.split('/').any(|part| part.is_empty() || part == "..")
}

fn staging_dir() -> Result<PathBuf, ImportError> {
    let unique = format!(
        "satuk-themes-import-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|found| found.as_nanos())
            .unwrap_or_default()
    );
    let staging = std::env::temp_dir().join(unique);
    fs::create_dir_all(&staging).map_err(|_| ImportError::Unavailable)?;
    Ok(staging)
}

fn extract_and_check(archive: &Path, dir: &Path, staging: &Path) -> Result<Imported, ImportError> {
    let status = Command::new("tar")
        .arg("-x")
        .arg("-f")
        .arg(archive)
        .arg("-C")
        .arg(staging)
        .output()
        .map_err(|_| ImportError::Unreadable(archive.display().to_string()))?;
    if !status.status.success() {
        return Err(ImportError::Unreadable(archive.display().to_string()));
    }
    let mut files: Vec<PathBuf> = Vec::new();
    walk(staging, staging, &mut files)?;
    if files.len() > MAX_ENTRIES {
        return Err(ImportError::TooMany(files.len()));
    }
    let total: u64 = files
        .iter()
        .filter_map(|path| fs::metadata(path).ok())
        .map(|found| found.len())
        .sum();
    if total > MAX_PACK_BYTES {
        return Err(ImportError::TooLarge(total));
    }
    let sums_path = staging.join(SUMS_FILE);
    let sums = fs::read_to_string(&sums_path).map_err(|_| ImportError::MissingSums)?;
    let mut expected: Vec<(String, String)> = Vec::new();
    for line in sums.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            continue;
        }
        let (hash, path) = line
            .split_once("  ")
            .ok_or_else(|| ImportError::Checksum(line.to_string()))?;
        expected.push((hash.trim().to_string(), path.trim().to_string()));
    }
    for (hash, path) in &expected {
        if !crate::export::checksum_is_hex(hash) {
            return Err(ImportError::Checksum(path.clone()));
        }
        let content =
            fs::read(staging.join(path)).map_err(|_| ImportError::Checksum(path.clone()))?;
        if &checksum(&content) != hash {
            return Err(ImportError::Checksum(path.clone()));
        }
    }
    for path in &files {
        let relative = path
            .strip_prefix(staging)
            .map(|found| found.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        if relative == SUMS_FILE || relative == THEME_FILE {
            continue;
        }
        let listed = expected.iter().any(|(_, found)| *found == relative);
        if !listed {
            return Err(ImportError::Checksum(relative));
        }
    }
    let theme_text =
        fs::read_to_string(staging.join(THEME_FILE)).map_err(|_| ImportError::MissingTheme)?;
    let doc = preset::parse(&theme_text).map_err(|_| ImportError::Invalid)?;
    let name = doc.name.ok_or(ImportError::Invalid)?;
    if !Library::valid_user_name(&name) {
        return Err(ImportError::Invalid);
    }
    let target = dir.join(&name);
    if target.exists() {
        return Err(ImportError::Exists(target.display().to_string()));
    }
    fs::create_dir_all(&target).map_err(|_| ImportError::Unavailable)?;
    for (_, path) in &expected {
        if path == SUMS_FILE {
            continue;
        }
        let from = staging.join(path);
        let to = target.join(path);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|_| ImportError::Unavailable)?;
        }
        fs::copy(&from, &to).map_err(|_| ImportError::Unavailable)?;
    }
    if !target.join(THEME_FILE).exists() {
        let _ = fs::remove_dir_all(&target);
        return Err(ImportError::MissingTheme);
    }
    Ok(Imported { name, path: target })
}

fn walk(root: &Path, current: &Path, files: &mut Vec<PathBuf>) -> Result<(), ImportError> {
    let entries = fs::read_dir(current).map_err(|_| ImportError::Unavailable)?;
    for entry in entries.flatten() {
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).map_err(|_| ImportError::Unavailable)?;
        let file_type = metadata.file_type();
        if file_type.is_symlink() || (!file_type.is_file() && !file_type.is_dir()) {
            let relative = path
                .strip_prefix(root)
                .map(|found| found.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            return Err(ImportError::NotRegular(relative));
        }
        if file_type.is_dir() {
            walk(root, &path, files)?;
        } else {
            files.push(path);
        }
    }
    Ok(())
}
