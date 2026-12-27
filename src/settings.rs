use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    System,
    En,
    Es,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Settings {
    pub hotkey: String,
    pub theme: Theme,
    pub language: Language,
    pub start_at_login: bool,
    pub folders: Vec<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey: "Alt+Space".into(),
            theme: Theme::System,
            language: Language::System,
            start_at_login: false,
            folders: vec![],
        }
    }
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Hotkey {
    pub alt: bool,
    pub ctrl: bool,
    pub shift: bool,
    pub key: u8,
}
impl Hotkey {
    pub fn parse(s: &str) -> Option<Self> {
        let mut hotkey = Self::default();
        let normalized = s.to_ascii_uppercase();
        let mut parts = normalized.split('+').map(str::trim);
        hotkey.key = match parts.next_back()? {
            "SPACE" => b' ',
            k if k.len() == 1 && k.as_bytes()[0].is_ascii_alphanumeric() => k.as_bytes()[0],
            _ => return None,
        };
        for part in parts {
            match part {
                "CTRL" if !hotkey.ctrl => hotkey.ctrl = true,
                "ALT" if !hotkey.alt => hotkey.alt = true,
                "SHIFT" if !hotkey.shift => hotkey.shift = true,
                _ => return None,
            }
        }
        (hotkey.ctrl || hotkey.alt).then_some(hotkey)
    }
}

pub fn load<T: DeserializeOwned + Default>(path: &Path) -> io::Result<T> {
    match fs::read_to_string(path) {
        Ok(data) => toml::from_str(&data).map_err(io::Error::other),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e),
    }
}

pub fn save(path: &Path, value: &impl Serialize) -> io::Result<()> {
    let data = toml::to_string_pretty(value).map_err(io::Error::other)?;
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, data)?;
    fs::rename(tmp, path)
}

/// Only completed actions are recorded. Queries and result paths never appear
/// verbatim in this file. Favorites and pins survive clearing learned scores.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub favorites: BTreeSet<String>,
    pub pins: BTreeMap<String, String>,
    usage: BTreeMap<String, u32>,
    choices: BTreeMap<String, BTreeMap<String, u32>>,
}

pub fn fingerprint(text: &str) -> String {
    fingerprint_hash(text).to_hex()[..32].to_owned()
}

pub(crate) fn fingerprint_hash(text: &str) -> blake3::Hash {
    blake3::hash(text.to_lowercase().trim().as_bytes())
}

impl Preferences {
    pub(crate) fn has_file_scores(&self, query_id: &str) -> bool {
        !self.usage.is_empty()
            || self.pins.contains_key(query_id)
            || self.choices.contains_key(query_id)
    }

    pub fn opened(&mut self, id: &str, query: &str) {
        let count = self.usage.entry(id.to_owned()).or_default();
        *count = count.saturating_add(1);
        if !query.trim().is_empty() {
            let count = self
                .choices
                .entry(fingerprint(query))
                .or_default()
                .entry(id.to_owned())
                .or_default();
            *count = count.saturating_add(1);
        }
    }
    pub fn clear_learning(&mut self) {
        self.choices.clear();
        self.usage.clear();
    }
    pub fn frequency(&self, id: &str) -> u32 {
        self.usage.get(id).copied().unwrap_or_default()
    }
    pub fn affinity(&self, id: &str, query_id: &str) -> u32 {
        self.choices
            .get(query_id)
            .and_then(|m| m.get(id))
            .copied()
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hotkey_validation() {
        assert_eq!(Hotkey::parse("Alt+Space").unwrap().key, 32);
        assert!(Hotkey::parse("Ctrl + Shift + k").unwrap().shift);
        for bad in ["a", "Shift+k", "Win+a", "Alt+Alt+f", "Ctrl+", "Ctrl+Esc"] {
            assert!(Hotkey::parse(bad).is_none());
        }
    }
    #[test]
    fn settings_and_recovery() {
        let file = std::env::temp_dir().join(format!("kuickey-{}.toml", std::process::id()));
        let mut settings = Settings::default();
        assert_eq!(load::<Settings>(&file).unwrap(), settings);
        settings.folders.push(PathBuf::from(r"C:\Mis fotos"));
        save(&file, &settings).unwrap();
        assert_eq!(load::<Settings>(&file).unwrap(), settings);
        fs::write(&file, "bad===").unwrap();
        assert!(load::<Settings>(&file).is_err());
        fs::remove_file(file).unwrap();
    }
    #[test]
    fn preference_privacy() {
        let mut prefs = Preferences::default();
        let id = fingerprint("private document.doc");
        prefs.opened(&id, "private");
        prefs.favorites.insert(id.clone());
        let data = toml::to_string(&prefs).unwrap();
        assert!(!data.contains("private"));
        let mut restored: Preferences = toml::from_str(&data).unwrap();
        assert_eq!(restored.affinity(&id, &fingerprint("PRIVATE")), 1);
        restored.clear_learning();
        assert_eq!(restored.frequency(&id), 0);
        assert!(restored.favorites.contains(&id));
    }
}
