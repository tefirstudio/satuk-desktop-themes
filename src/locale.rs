use std::collections::BTreeMap;

use toml_edit::DocumentMut;

pub const SOURCES: &[(&str, &str)] = &[
    ("en", include_str!("../locales/en.toml")),
    ("tr", include_str!("../locales/tr.toml")),
];

pub const DEFAULT: &str = "en";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Catalog {
    language: String,
    entries: BTreeMap<String, String>,
    fallback: BTreeMap<String, String>,
}

impl Catalog {
    pub fn english() -> Catalog {
        Catalog::load(DEFAULT)
    }

    pub fn load(language: &str) -> Catalog {
        let language = primary_language(language).unwrap_or_else(|| DEFAULT.to_string());
        let pick = |code: &str| -> BTreeMap<String, String> {
            SOURCES
                .iter()
                .find(|(known, _)| *known == code)
                .map(|(_, text)| parse_catalog(text))
                .unwrap_or_default()
        };
        let fallback = pick(DEFAULT);
        let entries = pick(&language);
        Catalog {
            language,
            entries,
            fallback,
        }
    }

    pub fn from_env(get: impl Fn(&str) -> Option<String>) -> Catalog {
        let single = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|name| get(name).and_then(|value| primary_language(&value)));
        let list = get("LANGUAGE")
            .map(|value| {
                value
                    .split(':')
                    .filter_map(primary_language)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let mut candidates = single.into_iter().collect::<Vec<_>>();
        candidates.extend(list);
        for language in candidates {
            if SOURCES.iter().any(|(known, _)| *known == language) {
                return Catalog::load(&language);
            }
        }
        Catalog::english()
    }

    pub fn system() -> Catalog {
        Catalog::from_env(|name| std::env::var(name).ok())
    }

    pub fn language(&self) -> &str {
        &self.language
    }

    pub fn text(&self, key: &str) -> String {
        self.entries
            .get(key)
            .or_else(|| self.fallback.get(key))
            .cloned()
            .unwrap_or_else(|| key.to_string())
    }

    pub fn format(&self, key: &str, args: &[(&str, &str)]) -> String {
        let mut text = self.text(key);
        for (name, value) in args {
            let placeholder = format!("{{{name}}}");
            while text.contains(&placeholder) {
                text = text.replacen(&placeholder, value, 1);
            }
        }
        text
    }

    pub fn format_map(&self, key: &str, args: &BTreeMap<String, String>) -> String {
        let mut text = self.text(key);
        for (name, value) in args {
            let placeholder = format!("{{{name}}}");
            while text.contains(&placeholder) {
                text = text.replacen(&placeholder, value, 1);
            }
        }
        text
    }

    pub fn missing(&self) -> Vec<String> {
        self.fallback
            .keys()
            .filter(|key| !self.entries.contains_key(*key))
            .cloned()
            .collect()
    }
}

pub fn primary_language(tag: &str) -> Option<String> {
    let tag = tag.trim();
    if tag.is_empty() || tag.eq_ignore_ascii_case("c") || tag.eq_ignore_ascii_case("posix") {
        return None;
    }
    let base = tag.split(['-', '_']).next()?;
    if base.len() < 2 || !base.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    Some(base.to_ascii_lowercase())
}

fn parse_catalog(text: &str) -> BTreeMap<String, String> {
    let mut entries = BTreeMap::new();
    if let Ok(document) = text.parse::<DocumentMut>() {
        for (key, item) in document.iter() {
            let name: &str = key;
            if let Some(value) = item.as_value().and_then(|value| value.as_str()) {
                entries.insert(name.to_string(), value.to_string());
            }
        }
    }
    entries
}
