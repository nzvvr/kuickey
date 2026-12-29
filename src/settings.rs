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

/// Only an unfinished first run has a step. Older profiles are already set up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SetupStep {
    Welcome,
    Agents,
    Provider,
    Shortcuts,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Settings {
    pub display_name: String,
    pub agents_enabled: bool,
    pub setup_step: Option<SetupStep>,
    pub hotkey: String,
    pub agents_hotkey: String,
    pub quick_select: bool,
    pub theme: Theme,
    pub language: Language,
    pub start_at_login: bool,
    pub folders: Vec<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            display_name: String::new(),
            agents_enabled: true,
            setup_step: None,
            hotkey: "Alt+Space".into(),
            agents_hotkey: String::new(),
            quick_select: false,
            theme: Theme::System,
            language: Language::System,
            start_at_login: false,
            folders: vec![],
        }
    }
}

impl Settings {
    pub fn active_agents_hotkey(&self) -> &str {
        if self.agents_enabled {
            &self.agents_hotkey
        } else {
            ""
        }
    }

    pub fn set_display_name(&mut self, text: &str) -> bool {
        let name = text.trim();
        if name.chars().count() > 48 || name.contains(char::is_control) {
            return false;
        }
        self.display_name = name.into();
        true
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

/// Import the previous launcher's profile once, without modifying the originals.
pub fn data_dir(local_app_data: &Path) -> io::Result<PathBuf> {
    let dir = local_app_data.join("Shortcnt");
    fs::create_dir_all(&dir)?;
    if !dir.join("config.toml").try_exists()? {
        let legacy = local_app_data.join("Kuickey");
        // Copy config last so an interrupted import can be retried.
        for name in ["preferences.toml", "config.toml"] {
            let source = legacy.join(name);
            let dest = dir.join(name);
            if source.try_exists()? && !dest.try_exists()? {
                let tmp = dest.with_extension("tmp");
                fs::copy(source, &tmp)?;
                fs::rename(tmp, dest)?;
            }
        }
    }
    Ok(dir)
}

pub fn load<T: DeserializeOwned + Default>(path: &Path) -> io::Result<T> {
    match fs::read_to_string(path) {
        Ok(data) => {
            toml::from_str(&data).map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e),
    }
}

/// Load both files before launching the UI. I/O failures must not turn an existing
/// profile into a fresh one or let the next save overwrite unreadable settings.
pub struct Profile {
    pub dir: PathBuf,
    pub config: Settings,
    pub prefs: Preferences,
    pub first_run: bool,
    pub recovered: bool,
}

impl Profile {
    pub fn open(local_app_data: &Path) -> io::Result<Self> {
        Self::open_with_language(local_app_data, || None)
    }

    pub fn open_with_language(
        local_app_data: &Path,
        initial_language: impl FnOnce() -> Option<Language>,
    ) -> io::Result<Self> {
        let dir = data_dir(local_app_data)?;
        let file = dir.join("config.toml");
        let preferences = dir.join("preferences.toml");
        let first_run = !file.try_exists()?;
        let (mut config, broken_config) = read_profile_file::<Settings>(&file)?;
        let (prefs, broken_prefs) = read_profile_file::<Preferences>(&preferences)?;
        // Read both files before making any repairs. Keep the originals at
        // their paths until save replaces them, even on a failed write.
        if broken_config {
            backup_invalid(&file)?;
        }
        if broken_prefs {
            backup_invalid(&preferences)?;
        }
        if first_run {
            // Existing profiles keep their launcher shortcut, including the legacy default.
            config.hotkey.clear();
            config.agents_enabled = false;
            config.setup_step = Some(SetupStep::Welcome);
            if let Some(language) = initial_language() {
                config.language = language;
            }
        }
        if first_run || broken_config {
            save(&file, &config)?;
        }
        if broken_prefs {
            save(&preferences, &prefs)?;
        }
        Ok(Self {
            dir,
            config,
            prefs,
            first_run,
            recovered: broken_config || broken_prefs,
        })
    }
}

fn read_profile_file<T: DeserializeOwned + Default>(path: &Path) -> io::Result<(T, bool)> {
    match load(path) {
        Ok(data) => Ok((data, false)),
        Err(err) if err.kind() == io::ErrorKind::InvalidData => Ok((T::default(), true)),
        Err(err) => Err(err),
    }
}

fn backup_invalid(path: &Path) -> io::Result<()> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    fs::copy(path, path.with_extension(format!("invalid-{stamp}.toml")))?;
    Ok(())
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
    fn setup_resumes_and_does_not_run_after_completion() {
        let base = std::env::temp_dir().join(format!("shortcnt-setup-{}", std::process::id()));
        let mut profile = Profile::open(&base).unwrap();
        let config = &mut profile.config;
        assert_eq!(config.setup_step, Some(SetupStep::Welcome));
        assert!(!config.agents_enabled);
        assert!(config.set_display_name(""));
        assert!(config.set_display_name("  José  "));
        assert!(!config.set_display_name("Long\nName"));
        assert!(!config.set_display_name(&"x".repeat(49)));
        assert_eq!(config.display_name, "José");
        config.agents_hotkey = "Ctrl+Space".into();
        assert_eq!(config.active_agents_hotkey(), "");
        config.agents_enabled = true;
        let file = profile.dir.join("config.toml");
        for step in [
            Some(SetupStep::Agents),
            Some(SetupStep::Provider),
            Some(SetupStep::Shortcuts),
            None,
        ] {
            config.setup_step = step;
            save(&file, config).unwrap();
            let reopened = Profile::open(&base).unwrap();
            assert!(!reopened.first_run);
            assert_eq!(reopened.config, *config);
            assert_eq!(reopened.config.active_agents_hotkey(), "Ctrl+Space");
        }
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn upgrades_keep_agent_access_without_replaying_setup() {
        let config: Settings = toml::from_str("agents_hotkey = 'Alt+G'").unwrap();
        assert_eq!(config.setup_step, None);
        assert_eq!(config.active_agents_hotkey(), "Alt+G");
    }

    #[test]
    fn installer_language_only_applies_to_a_new_profile() {
        let base = std::env::temp_dir().join(format!("shortcnt-language-{}", std::process::id()));
        let profile = Profile::open_with_language(&base, || Some(Language::Es)).unwrap();
        assert_eq!(profile.config.language, Language::Es);
        assert!(profile.config.hotkey.is_empty() && profile.config.agents_hotkey.is_empty());
        let reopened = Profile::open_with_language(&base, || Some(Language::En)).unwrap();
        assert_eq!(reopened.config.language, Language::Es);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn malformed_profile_is_backed_up_and_recovers_once() {
        let base = std::env::temp_dir().join(format!("shortcnt-recovery-{}", std::process::id()));
        let profile = Profile::open(&base).unwrap();
        assert!(profile.first_run && !profile.recovered);
        assert_eq!(profile.config.language, Language::System);
        let config = profile.dir.join("config.toml");
        fs::write(&config, "hotkey = [").unwrap();
        fs::write(profile.dir.join("preferences.toml"), "favorites = ['app']").unwrap();
        let restored = Profile::open(&base).unwrap();
        assert!(restored.recovered && !restored.first_run);
        assert!(restored.prefs.favorites.contains("app"));
        let backup = fs::read_dir(&profile.dir)
            .unwrap()
            .flatten()
            .find(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("config.invalid-")
            })
            .unwrap();
        assert_eq!(fs::read_to_string(backup.path()).unwrap(), "hotkey = [");
        assert_eq!(load::<Settings>(&config).unwrap(), Settings::default());
        assert!(!Profile::open(&base).unwrap().recovered);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn read_errors_leave_the_profile_untouched() {
        let base = std::env::temp_dir().join(format!("shortcnt-io-{}", std::process::id()));
        let dir = data_dir(&base).unwrap();
        let config = dir.join("config.toml");
        // A directory causes a read failure even if the test runs as an administrator.
        fs::create_dir(&config).unwrap();
        assert!(Profile::open(&base).is_err());
        assert!(config.is_dir());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn recovery_keeps_config_in_place_if_preferences_cannot_be_read() {
        let base = std::env::temp_dir().join(format!("shortcnt-partial-{}", std::process::id()));
        let dir = data_dir(&base).unwrap();
        let config = dir.join("config.toml");
        fs::write(&config, "hotkey = [").unwrap();
        fs::create_dir(dir.join("preferences.toml")).unwrap();
        assert!(Profile::open(&base).is_err());
        let original = fs::read_to_string(config);
        fs::remove_dir_all(base).unwrap();
        assert_eq!(original.unwrap(), "hotkey = [");
    }

    #[test]
    fn failed_repair_does_not_trigger_legacy_reimport() {
        let base = std::env::temp_dir().join(format!("shortcnt-repair-{}", std::process::id()));
        let dir = data_dir(&base).unwrap();
        fs::create_dir(base.join("Kuickey")).unwrap();
        fs::write(base.join("Kuickey/config.toml"), "start_at_login = true").unwrap();
        fs::write(dir.join("config.toml"), "hotkey = [").unwrap();
        fs::create_dir(dir.join("config.tmp")).unwrap();
        assert!(Profile::open(&base).is_err());
        fs::remove_dir(dir.join("config.tmp")).unwrap();
        let repaired = Profile::open(&base).unwrap();
        fs::remove_dir_all(base).unwrap();
        assert!(repaired.recovered);
        assert!(!repaired.config.start_at_login);
    }

    #[test]
    fn imports_only_profile_files_and_preserves_changes() {
        let base = std::env::temp_dir().join(format!("shortcnt-profile-{}", std::process::id()));
        let old = base.join("Kuickey");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("config.toml"), "start_at_login = true").unwrap();
        fs::write(old.join("preferences.toml"), "favorites = ['app']").unwrap();
        fs::write(old.join("timings.csv"), "old measurements").unwrap();

        let profile = Profile::open_with_language(&base, || Some(Language::En)).unwrap();
        assert_eq!(profile.config.language, Language::System);
        let dir = profile.dir;
        assert_eq!(dir, base.join("Shortcnt"));
        assert!(
            load::<Settings>(&dir.join("config.toml"))
                .unwrap()
                .start_at_login
        );
        let prefs = dir.join("preferences.toml");
        assert!(
            load::<Preferences>(&prefs)
                .unwrap()
                .favorites
                .contains("app")
        );
        assert!(!dir.join("timings.csv").exists());

        save(&dir.join("config.toml"), &Settings::default()).unwrap();
        fs::remove_file(&prefs).unwrap();
        data_dir(&base).unwrap();
        assert!(
            !load::<Settings>(&dir.join("config.toml"))
                .unwrap()
                .start_at_login
        );
        assert!(!prefs.exists());
        assert!(old.join("preferences.toml").exists());
        fs::remove_dir_all(base).unwrap();
    }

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
        let file = std::env::temp_dir().join(format!("shortcnt-{}.toml", std::process::id()));
        let mut settings = Settings::default();
        assert_eq!(load::<Settings>(&file).unwrap(), settings);
        fs::write(&file, "hotkey = 'Ctrl+Space'").unwrap();
        let previous = load::<Settings>(&file).unwrap();
        assert_eq!(previous.hotkey, "Ctrl+Space");
        assert!(previous.agents_hotkey.is_empty());
        settings.agents_hotkey = "Ctrl+Shift+A".into();
        assert!(!previous.quick_select);
        settings.quick_select = true;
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
