use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

use crate::preset;
use crate::profiles::Entry;

pub const MAX_PACK_BYTES: u64 = 8 * 1024 * 1024;
pub const SUMS_FILE: &str = "SHA256SUMS";
pub const THEME_FILE: &str = "theme.toml";

#[derive(Clone, Debug)]
pub struct PackFile {
    pub path: String,
    pub content: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct Pack {
    pub files: Vec<PackFile>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackError {
    NotFound,
    Unreadable(String),
    Invalid,
}

pub fn build(entry: &Entry, theme_dir: Option<&Path>) -> Result<Pack, PackError> {
    let doc = entry.doc.as_ref().ok_or(PackError::Invalid)?;
    let text = match entry.source {
        crate::profiles::Source::Builtin => crate::profiles::builtin_text(&entry.name)
            .ok_or(PackError::NotFound)?
            .as_bytes()
            .to_vec(),
        crate::profiles::Source::User => {
            let path = theme_dir.ok_or(PackError::NotFound)?.join(THEME_FILE);
            fs::read(&path).map_err(|_| PackError::Unreadable(path.display().to_string()))?
        }
    };
    let mut files = vec![PackFile {
        path: THEME_FILE.to_string(),
        content: text,
    }];
    if let Some(wallpaper) = &doc.wallpaper {
        let root = theme_dir.ok_or(PackError::NotFound)?;
        let mut relative = wallpaper.path.clone();
        collect_asset(root, &mut relative, &mut files)?;
    }
    files.sort_by(|one, two| one.path.cmp(&two.path));
    let mut sums = String::new();
    for file in &files {
        sums.push_str(&format!("{}  {}\n", checksum(&file.content), file.path));
    }
    files.push(PackFile {
        path: SUMS_FILE.to_string(),
        content: sums.into_bytes(),
    });
    let total: u64 = files.iter().map(|file| file.content.len() as u64).sum();
    if total > MAX_PACK_BYTES {
        return Err(PackError::Invalid);
    }
    Ok(Pack { files })
}

fn collect_asset(
    root: &Path,
    relative: &mut String,
    files: &mut Vec<PackFile>,
) -> Result<(), PackError> {
    let path = root.join(relative.as_str());
    let metadata = fs::symlink_metadata(&path)
        .map_err(|_| PackError::Unreadable(path.display().to_string()))?;
    if metadata.is_symlink() {
        return Err(PackError::Unreadable(path.display().to_string()));
    }
    if metadata.is_dir() {
        let mut entries: Vec<PathBuf> = fs::read_dir(&path)
            .map_err(|_| PackError::Unreadable(path.display().to_string()))?
            .flatten()
            .map(|found| found.path())
            .collect();
        entries.sort();
        for entry in entries {
            let name = entry
                .file_name()
                .and_then(|found| found.to_str())
                .ok_or(PackError::Unreadable(path.display().to_string()))?
                .to_string();
            let mut nested = format!("{}/{}", relative, name);
            collect_asset(root, &mut nested, files)?;
        }
        return Ok(());
    }
    let content = fs::read(&path).map_err(|_| PackError::Unreadable(path.display().to_string()))?;
    files.push(PackFile {
        path: relative.clone(),
        content,
    });
    Ok(())
}

pub fn checksum(content: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(content);
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn checksum_is_hex(text: &str) -> bool {
    text.len() == 64 && text.chars().all(|found| found.is_ascii_hexdigit())
}

pub fn write_tar(pack: &Pack, out: &Path) -> Result<(), PackError> {
    let staging = staging_dir()?;
    let result = stage_and_tar(pack, out, &staging);
    let _ = fs::remove_dir_all(&staging);
    result
}

fn staging_dir() -> Result<PathBuf, PackError> {
    let unique = format!(
        "satuk-themes-pack-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|found| found.as_nanos())
            .unwrap_or_default()
    );
    let base = std::env::temp_dir();
    let staging = base.join(unique);
    fs::create_dir_all(&staging).map_err(|_| PackError::Invalid)?;
    Ok(staging)
}

fn stage_and_tar(pack: &Pack, out: &Path, staging: &Path) -> Result<(), PackError> {
    let mut arguments: Vec<String> = vec![
        "-c".to_string(),
        "-f".to_string(),
        out.display().to_string(),
        "-C".to_string(),
        staging.display().to_string(),
    ];
    for file in &pack.files {
        let target = staging.join(&file.path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|_| PackError::Invalid)?;
        }
        fs::write(&target, &file.content).map_err(|_| PackError::Invalid)?;
        arguments.push(file.path.clone());
    }
    let status = Command::new("tar")
        .args(&arguments)
        .output()
        .map_err(|_| PackError::Invalid)?;
    if !status.status.success() {
        return Err(PackError::Invalid);
    }
    Ok(())
}

pub fn entry_doc(entry: &Entry) -> Result<&preset::PresetDoc, PackError> {
    entry.doc.as_ref().ok_or(PackError::Invalid)
}
