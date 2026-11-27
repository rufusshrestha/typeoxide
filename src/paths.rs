//! Every file and folder TypeOxide creates, in one place.
//!
//! Uninstall removes exactly what is listed here (keeping user-imported
//! soundpacks), so anything new the app writes must be added to [`Paths`].

use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Paths {
    /// `~/.config/typeoxide/` (holds `config.toml`).
    pub config_dir: PathBuf,
    /// `~/.config/autostart/typeoxide.desktop`: start at login.
    pub autostart_file: PathBuf,
    /// `~/.local/share/applications/typeoxide.desktop`: app menu entry.
    pub launcher_file: PathBuf,
    /// `~/.local/share/icons/hicolor/256x256/apps/typeoxide.png`: app icon.
    pub icon_file: PathBuf,
    /// `~/.local/share/typeoxide/`.
    pub data_dir: PathBuf,
    /// `~/.config/systemd/user/typeoxide.service`, if the user installed the optional unit.
    pub systemd_unit: PathBuf,
    /// `$XDG_RUNTIME_DIR` (lock files live here).
    pub runtime_dir: PathBuf,
}

impl Paths {
    pub fn system() -> Self {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp"));
        let config = dirs::config_dir().unwrap_or_else(|| home.join(".config"));
        let data = dirs::data_dir().unwrap_or_else(|| home.join(".local/share"));
        let runtime = dirs::runtime_dir().unwrap_or_else(std::env::temp_dir);
        Self::from_bases(&config, &data, &runtime)
    }

    pub fn from_bases(config: &Path, data: &Path, runtime: &Path) -> Self {
        Self {
            config_dir: config.join("typeoxide"),
            autostart_file: config.join("autostart/typeoxide.desktop"),
            launcher_file: data.join("applications/typeoxide.desktop"),
            icon_file: data.join("icons/hicolor/256x256/apps/typeoxide.png"),
            data_dir: data.join("typeoxide"),
            systemd_unit: config.join("systemd/user/typeoxide.service"),
            runtime_dir: runtime.to_owned(),
        }
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    /// Where imported soundpacks are stored. Everything in here was added by the user.
    pub fn soundpack_dir(&self) -> PathBuf {
        self.data_dir.join("soundpacks")
    }

    /// Daemon single-instance lock; contains the daemon's PID.
    pub fn daemon_lock(&self) -> PathBuf {
        self.runtime_dir.join("typeoxide.lock")
    }

    /// Settings window single-instance lock.
    pub fn settings_lock(&self) -> PathBuf {
        self.runtime_dir.join("typeoxide-settings.lock")
    }
}
