use satuk::diagnostic::Diagnostics;

use crate::preset::{self, PresetDoc};
use crate::store;

pub const MINIMAL: &str = include_str!("../presets/minimal.toml");
pub const BALANCED: &str = include_str!("../presets/balanced.toml");
pub const EXPRESSIVE: &str = include_str!("../presets/expressive.toml");

pub const NAMES: [&str; 3] = ["minimal", "balanced", "expressive"];
pub const DEFAULT: &str = "balanced";
pub const RESERVED: [&str; 3] = ["active", "snapshots", "resolved"];

pub fn builtin_text(name: &str) -> Option<&'static str> {
    match name {
        "minimal" => Some(MINIMAL),
        "balanced" => Some(BALANCED),
        "expressive" => Some(EXPRESSIVE),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Builtin,
    User,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Builtin => "builtin",
            Source::User => "user",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub source: Source,
    pub doc: Option<PresetDoc>,
    pub problems: Diagnostics,
}

impl Entry {
    pub fn is_valid(&self) -> bool {
        self.doc.is_some()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Library {
    entries: Vec<Entry>,
}

impl Library {
    pub fn builtin() -> Library {
        let mut library = Library::default();
        for name in NAMES {
            let text = builtin_text(name).unwrap_or_default();
            library.push(name.to_string(), Source::Builtin, text);
        }
        library
    }

    pub fn load(get: impl Fn(&str) -> Option<String>) -> Library {
        let mut library = Library::builtin();
        let Some(root) = store::root(&get) else {
            return library;
        };
        let Ok(entries) = std::fs::read_dir(&root) else {
            return library;
        };
        let mut directories: Vec<std::path::PathBuf> = entries
            .flatten()
            .map(|found| found.path())
            .filter(|path| {
                let Some(stem) = path.file_name().and_then(|found| found.to_str()) else {
                    return false;
                };
                path.is_dir() && Library::visible(stem)
            })
            .collect();
        directories.sort();
        for directory in directories {
            let path = directory.join(crate::export::THEME_FILE);
            let Some(stem) = directory.file_name().and_then(|found| found.to_str()) else {
                continue;
            };
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            library.push(stem.to_string(), Source::User, &text);
        }
        library
    }

    fn visible(stem: &str) -> bool {
        !NAMES.contains(&stem) && !RESERVED.contains(&stem)
    }

    fn push(&mut self, name: String, source: Source, text: &str) {
        match preset::parse(text) {
            Ok(doc) => self.entries.push(Entry {
                name,
                source,
                doc: Some(doc),
                problems: Vec::new(),
            }),
            Err(problems) => self.entries.push(Entry {
                name,
                source,
                doc: None,
                problems,
            }),
        }
    }

    pub fn valid_user_name(name: &str) -> bool {
        preset::valid_name(name) && !NAMES.contains(&name) && !RESERVED.contains(&name)
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn get(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.name == name)
    }

    pub fn lookup(&self, name: &str) -> Option<PresetDoc> {
        self.get(name).and_then(|entry| entry.doc.clone())
    }

    pub fn flatten(&self, name: &str) -> Result<PresetDoc, Diagnostics> {
        let doc = self
            .get(name)
            .and_then(|entry| entry.doc.clone())
            .ok_or(Vec::new())?;
        preset::flatten(&doc, |base| self.lookup(base))
    }
}
