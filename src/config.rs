use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// User configuration, stored as TOML at `~/.config/typeoxide/config.toml`.
/// Every field is optional in the file; missing ones take the defaults below.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Play sounds at all.
    pub enabled: bool,
    /// Active soundpack: "default" for the built-in sound, the folder/zip name of
    /// a pack in one of the soundpack folders, or an absolute path to a pack.
    pub soundpack: String,
    /// Volume in percent, 0..=100.
    pub volume: u8,
    /// Maximum length of a single key sound in milliseconds. 0 = play the full sample.
    pub max_duration_ms: u32,
    /// Play the key-up sound if the soundpack defines one.
    pub keyup_sounds: bool,
    /// For keys the pack has no release sound for, use the built-in one.
    pub fill_release_sounds: bool,
    /// Start automatically at login (XDG autostart entry).
    pub autostart: bool,
    /// Go quiet while any application is recording from a microphone.
    pub mute_on_mic: bool,
    /// The mute shortcut is active.
    pub mute_hotkey: bool,
    /// The mute shortcut, e.g. "Ctrl+Alt+M" (see `shortcut.rs`).
    pub mute_shortcut: String,
    /// Settings window theme.
    pub theme: Theme,
    /// Extra folders to search for soundpacks, in addition to the standard ones.
    pub soundpack_dirs: Vec<PathBuf>,
    /// Display names chosen with "Rename", by soundpack id.
    pub pack_names: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            soundpack: crate::soundpack::BUILTIN_ID.to_string(),
            volume: 50,
            max_duration_ms: 0,
            keyup_sounds: true,
            fill_release_sounds: true,
            autostart: true,
            mute_on_mic: true,
            mute_hotkey: true,
            mute_shortcut: crate::shortcut::DEFAULT.to_string(),
            theme: Theme::System,
            soundpack_dirs: Vec::new(),
            pack_names: BTreeMap::new(),
        }
    }
}

const HEADER: &str = "\
# TypeOxide configuration. See CONFIG.md for every option.
# After editing by hand, choose \"Reload config\" from the tray menu.
";

impl Config {
    pub fn load_from(path: &Path) -> Result<Self> {
        if !path.exists() {
            let cfg = Self::default();
            cfg.save_to(path)?;
            return Ok(cfg);
        }
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("reading {}", path.display()))?;
        Self::parse(&text).with_context(|| format!("parsing {}", path.display()))
    }

    /// Read the config if it exists, without creating anything.
    pub fn read_or_default(path: &Path) -> Result<Self> {
        if path.exists() { Self::load_from(path) } else { Ok(Self::default()) }
    }

    pub fn parse(text: &str) -> Result<Self> {
        let mut cfg: Config = toml::from_str(text)?;
        cfg.volume = cfg.volume.min(100);
        if cfg.soundpack.trim().is_empty() {
            cfg.soundpack = crate::soundpack::BUILTIN_ID.to_string();
        }
        match crate::shortcut::Shortcut::parse(&cfg.mute_shortcut) {
            Ok(sc) => cfg.mute_shortcut = sc.to_string(),
            Err(e) => {
                log::warn!("mute_shortcut {e}; using {}", crate::shortcut::DEFAULT);
                cfg.mute_shortcut = crate::shortcut::DEFAULT.to_string();
            }
        }
        Ok(cfg)
    }

    pub fn to_toml(&self) -> Result<String> {
        Ok(format!("{HEADER}\n{}", toml::to_string_pretty(self)?))
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, self.to_toml()?)
            .with_context(|| format!("writing {}", path.display()))
    }

    /// Folders searched for soundpacks: user extras first, then the standard ones.
    pub fn search_dirs(&self) -> Vec<PathBuf> {
        let mut dirs = self.soundpack_dirs.clone();
        for d in crate::soundpack::standard_dirs() {
            if !dirs.contains(&d) {
                dirs.push(d);
            }
        }
        dirs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_file_gives_defaults() {
        assert_eq!(Config::parse("").unwrap(), Config::default());
    }

    #[test]
    fn example_file_documents_the_defaults() {
        let example = include_str!("../typeoxide.toml.example");
        assert_eq!(Config::parse(example).unwrap(), Config::default());
    }

    #[test]
    fn partial_file_keeps_other_defaults() {
        let c = Config::parse("volume = 30\nkeyup_sounds = false\n").unwrap();
        assert_eq!(c.volume, 30);
        assert!(!c.keyup_sounds);
        assert_eq!(c.soundpack, "default");
        assert!(c.autostart);
    }

    #[test]
    fn volume_is_clamped_and_blank_pack_means_default() {
        let c = Config::parse("volume = 250\nsoundpack = \"  \"\n").unwrap();
        assert_eq!(c.volume, 100);
        assert_eq!(c.soundpack, "default");
    }

    #[test]
    fn unknown_and_legacy_keys_are_ignored() {
        let c = Config::parse("soundpack_dir = \"/old\"\nfuture_option = 1\n").unwrap();
        assert_eq!(c, Config::default());
    }

    #[test]
    fn fresh_install_defaults() {
        let c = Config::default();
        assert_eq!(c.volume, 50);
        assert!(c.autostart && c.mute_on_mic && c.mute_hotkey && c.enabled);
        assert!(c.keyup_sounds, "release sounds are on by default");
        assert!(c.fill_release_sounds, "missing release sounds are filled in by default");
        assert_eq!(c.theme, Theme::System);
    }

    #[test]
    fn shortcut_is_normalised_and_invalid_falls_back() {
        assert_eq!(Config::parse("mute_shortcut = \"alt+ctrl+k\"").unwrap().mute_shortcut, "Ctrl+Alt+K");
        assert_eq!(Config::parse("mute_shortcut = \"K\"").unwrap().mute_shortcut, "Ctrl+Alt+M");
    }

    #[test]
    fn theme_names() {
        assert_eq!(Config::parse("theme = \"dark\"").unwrap().theme, Theme::Dark);
        assert_eq!(Config::parse("theme = \"light\"").unwrap().theme, Theme::Light);
        assert!(Config::parse("theme = \"purple\"").is_err());
    }

    #[test]
    fn invalid_values_are_errors() {
        assert!(Config::parse("volume = \"loud\"").is_err());
        assert!(Config::parse("volume = -5").is_err());
    }

    #[test]
    fn round_trip_through_toml() {
        let c = Config {
            enabled: false,
            soundpack: "mv-123".into(),
            volume: 42,
            max_duration_ms: 80,
            keyup_sounds: false,
            fill_release_sounds: false,
            autostart: false,
            mute_on_mic: false,
            mute_hotkey: false,
            mute_shortcut: "Super+F9".into(),
            theme: Theme::Dark,
            soundpack_dirs: vec!["/packs".into()],
            pack_names: [("mv-123".to_string(), "My pack".to_string())].into(),
        };
        let text = c.to_toml().unwrap();
        assert!(text.starts_with("# TypeOxide"));
        assert_eq!(Config::parse(&text).unwrap(), c);
    }

    #[test]
    fn load_creates_default_file_and_save_persists() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("sub/config.toml");
        let c = Config::load_from(&path).unwrap();
        assert_eq!(c, Config::default());
        assert!(path.exists());
        let changed = Config { volume: 5, ..c };
        changed.save_to(&path).unwrap();
        assert_eq!(Config::load_from(&path).unwrap().volume, 5);
    }

    #[test]
    fn extra_dirs_are_searched_first_without_duplicates() {
        let std_dirs = crate::soundpack::standard_dirs();
        let c = Config {
            soundpack_dirs: vec!["/extra".into(), std_dirs[0].clone()],
            ..Config::default()
        };
        let dirs = c.search_dirs();
        assert_eq!(dirs[0], PathBuf::from("/extra"));
        assert_eq!(dirs.iter().filter(|d| **d == std_dirs[0]).count(), 1);
    }
}
