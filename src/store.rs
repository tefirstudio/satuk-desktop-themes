use std::path::{Path, PathBuf};

use satuk::config::Config;
use satuk::schema;

use crate::locale::Catalog;
use crate::resolve::Resolved;

pub const SNAPSHOT_LIMIT: usize = 5;
pub const RESOLVED_FILE: &str = "resolved.toml";
pub const POINTER_FILE: &str = "active";
pub const SNAPSHOT_DIR: &str = "snapshots";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreError {
    Unavailable,
    Unreadable,
    Invalid,
    Missing,
}

impl StoreError {
    pub fn message(self, catalog: &Catalog, path: &Path) -> String {
        match self {
            StoreError::Unavailable | StoreError::Unreadable => catalog.format(
                "themes.cli.file-unreadable",
                &[("path", &path.display().to_string())],
            ),
            StoreError::Invalid => catalog.text("themes.cli.invalid"),
            StoreError::Missing => catalog.text("themes.cli.no-snapshot"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub file: String,
    pub theme: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    pub snapshot: String,
}

pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn open(get: impl Fn(&str) -> Option<String>) -> Option<Store> {
        Some(Store { root: root(&get)? })
    }

    pub fn open_at(root: PathBuf) -> Store {
        Store { root }
    }

    pub fn user_text(&self, name: &str) -> Result<String, StoreError> {
        let path = self.theme_dir(name).join(crate::export::THEME_FILE);
        std::fs::read_to_string(&path).map_err(|_| StoreError::Unreadable)
    }

    pub fn theme_dir(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    pub fn write_user(&self, name: &str, text: &str) -> Result<(), StoreError> {
        self.prepare()?;
        let target = self.theme_dir(name);
        std::fs::create_dir_all(&target).map_err(|_| StoreError::Unavailable)?;
        atomic_write(&target.join(crate::export::THEME_FILE), text)
    }

    pub fn pointer(&self) -> Option<String> {
        std::fs::read_to_string(self.root.join(POINTER_FILE))
            .ok()
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty())
    }

    pub fn resolved_text(&self) -> Option<String> {
        std::fs::read_to_string(self.root.join(RESOLVED_FILE)).ok()
    }

    pub fn snapshots(&self) -> Vec<Snapshot> {
        let mut found = Vec::new();
        let Ok(entries) = std::fs::read_dir(self.root.join(SNAPSHOT_DIR)) else {
            return found;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(file) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if let Some(snapshot) = snapshot_from_name(file) {
                found.push(snapshot);
            }
        }
        found.sort_by(|one, two| one.file.cmp(&two.file));
        found
    }

    pub fn snapshot_text(&self, snapshot: &Snapshot) -> Result<String, StoreError> {
        std::fs::read_to_string(self.root.join(SNAPSHOT_DIR).join(&snapshot.file))
            .map_err(|_| StoreError::Unreadable)
    }

    pub fn apply(
        &self,
        theme: &str,
        resolved: &Resolved,
        base: &Config,
    ) -> Result<Applied, StoreError> {
        if resolved.has_errors() {
            return Err(StoreError::Invalid);
        }
        self.prepare()?;
        let previous = self
            .resolved_text()
            .unwrap_or_else(|| schema::to_toml(base));
        let previous_theme = self.pointer().unwrap_or_else(|| {
            schema::parse(&previous)
                .map(|found| found.desktop.theme)
                .unwrap_or_else(|_| theme.to_string())
        });
        let snapshot = self.write_snapshot(&previous_theme, &previous)?;
        atomic_write(&self.root.join(RESOLVED_FILE), &resolved.config_text())?;
        atomic_write(&self.root.join(POINTER_FILE), &format!("{theme}\n"))?;
        self.prune();
        Ok(Applied { snapshot })
    }

    pub fn rollback(&self) -> Result<Snapshot, StoreError> {
        let mut snapshots = self.snapshots();
        let snapshot = snapshots.pop().ok_or(StoreError::Missing)?;
        let text = self.snapshot_text(&snapshot)?;
        if schema::parse(&text).is_err() {
            return Err(StoreError::Invalid);
        }
        self.prepare()?;
        atomic_write(&self.root.join(RESOLVED_FILE), &text)?;
        atomic_write(
            &self.root.join(POINTER_FILE),
            &format!("{}\n", snapshot.theme),
        )?;
        let _ = std::fs::remove_file(self.root.join(SNAPSHOT_DIR).join(&snapshot.file));
        Ok(snapshot)
    }

    fn prepare(&self) -> Result<(), StoreError> {
        std::fs::create_dir_all(self.root.join(SNAPSHOT_DIR)).map_err(|_| StoreError::Unavailable)
    }

    fn write_snapshot(&self, theme: &str, text: &str) -> Result<String, StoreError> {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|found| found.as_secs())
            .unwrap_or_default();
        let directory = self.root.join(SNAPSHOT_DIR);
        let prefix = format!("{stamp}-");
        let mut sequence = 0usize;
        if let Ok(entries) = std::fs::read_dir(&directory) {
            for entry in entries.flatten() {
                if entry
                    .file_name()
                    .to_str()
                    .is_some_and(|name| name.starts_with(&prefix))
                {
                    sequence += 1;
                }
            }
        }
        loop {
            let candidate = format!("{stamp}-{sequence:04}-{theme}.toml");
            if !directory.join(&candidate).exists() {
                atomic_write(&directory.join(&candidate), text)?;
                return Ok(candidate);
            }
            sequence += 1;
        }
    }

    fn prune(&self) {
        let snapshots = self.snapshots();
        if snapshots.len() <= SNAPSHOT_LIMIT {
            return;
        }
        let extra = snapshots.len() - SNAPSHOT_LIMIT;
        for snapshot in snapshots.iter().take(extra) {
            let _ = std::fs::remove_file(self.root.join(SNAPSHOT_DIR).join(&snapshot.file));
        }
    }
}

pub fn root(get: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let base = match get("XDG_CONFIG_HOME") {
        Some(found) if !found.is_empty() && Path::new(&found).is_absolute() => PathBuf::from(found),
        _ => {
            let home = get("HOME").filter(|found| !found.is_empty())?;
            PathBuf::from(home).join(".config")
        }
    };
    Some(base.join("satuk-desktop").join("themes"))
}

pub fn snapshot_from_name(file: &str) -> Option<Snapshot> {
    let stem = file.strip_suffix(".toml")?;
    let mut parts = stem.splitn(3, '-');
    let stamp = parts.next()?;
    if stamp.is_empty() || !stamp.chars().all(|found| found.is_ascii_digit()) {
        return None;
    }
    let sequence = parts.next()?;
    if sequence.is_empty() || !sequence.chars().all(|found| found.is_ascii_digit()) {
        return None;
    }
    let theme = parts.next()?;
    if !crate::preset::valid_name(theme) {
        return None;
    }
    Some(Snapshot {
        file: file.to_string(),
        theme: theme.to_string(),
    })
}

fn atomic_write(path: &Path, text: &str) -> Result<(), StoreError> {
    let directory = path.parent().ok_or(StoreError::Unavailable)?;
    let mut temp = directory.to_path_buf();
    let name = path
        .file_name()
        .and_then(|found| found.to_str())
        .ok_or(StoreError::Unavailable)?;
    temp.push(format!("{name}.tmp"));
    std::fs::write(&temp, text).map_err(|_| StoreError::Unavailable)?;
    std::fs::rename(&temp, path).map_err(|_| StoreError::Unavailable)
}
