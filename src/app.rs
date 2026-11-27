use crate::audio::Engine;
use crate::autostart;
use crate::config::Config;
use crate::events::Event;
use crate::mic::MicWatcher;
use crate::paths::Paths;
use crate::soundpack::{self, BUILTIN_ID, PackInfo, PackSource, SoundPack};
use anyhow::Context;
use std::path::Path;
use std::sync::{Arc, Mutex};

pub type SharedApp = Arc<Mutex<App>>;

/// Daemon state: the settings, the loaded pack, and the watchers they control.
pub struct App {
    pub cfg: Config,
    pub engine: Arc<Engine>,
    pub packs: Vec<PackInfo>,
    pub paths: Paths,
    mic: MicWatcher,
    loaded_pack: Option<(String, String)>, // (configured id, display name)
}

impl App {
    pub fn new(cfg: Config, engine: Arc<Engine>, paths: Paths, mic: MicWatcher) -> Self {
        let mut app = Self { cfg, engine, packs: Vec::new(), paths, mic, loaded_pack: None };
        app.refresh_packs();
        app.load_pack();
        app.sync_autostart();
        app.mic.set_enabled(app.cfg.mute_on_mic);
        app
    }

    pub fn pack_name(&self) -> &str {
        self.loaded_pack.as_ref().map(|(_, n)| n.as_str()).unwrap_or("no soundpack loaded")
    }

    fn refresh_packs(&mut self) {
        self.packs = list_packs(&self.cfg);
    }

    fn pack_signature(&self) -> Vec<(String, String)> {
        self.packs.iter().map(|p| (p.id.clone(), p.name.clone())).collect()
    }

    /// Load the pack with the given id (or absolute path).
    fn open_pack(&mut self, id: &str) -> anyhow::Result<SoundPack> {
        if id == BUILTIN_ID {
            return SoundPack::builtin();
        }
        let path = Path::new(id);
        let (path, name) = if path.is_absolute() {
            (path.to_owned(), id.to_owned())
        } else {
            let find = |packs: &[PackInfo]| packs.iter().find(|p| p.id == id).cloned();
            let info = match find(&self.packs) {
                Some(i) => i,
                None => {
                    // Maybe it was added since the last scan.
                    self.refresh_packs();
                    find(&self.packs).with_context(|| {
                        format!("soundpack {id:?} not found in {:?}", self.cfg.search_dirs())
                    })?
                }
            };
            (info.path.context("pack has no path")?, info.name)
        };
        SoundPack::load(&PackSource::open(&path)?, &name)
    }

    /// (Re)load the soundpack if the configured one differs from what is loaded.
    /// Falls back to the built-in sound if a custom pack can't be loaded.
    fn load_pack(&mut self) {
        let id = self.cfg.soundpack.clone();
        if self.loaded_pack.as_ref().is_some_and(|(p, _)| *p == id) {
            return;
        }
        let result = self.open_pack(&id).or_else(|e| {
            log::error!("failed to load soundpack {id:?}: {e:#}");
            log::warn!("falling back to the built-in sound");
            SoundPack::builtin()
        });
        match result {
            Ok(pack) => {
                log::info!("loaded soundpack {:?} ({} keys)", pack.name, pack.key_count());
                let name = self.packs.iter().find(|p| p.id == id).map_or(pack.name.clone(), |p| p.name.clone());
                self.loaded_pack = Some((id, name));
                self.engine.set_pack(Some(Arc::new(pack)));
            }
            Err(e) => {
                log::error!("failed to load soundpack: {e:#}");
                self.loaded_pack = None;
                self.engine.set_pack(None);
            }
        }
    }

    /// Make the autostart entry match the config. When enabled, the entry is
    /// rewritten so it always points at the currently running executable.
    fn sync_autostart(&self) {
        if (self.cfg.autostart || autostart::is_enabled(&self.paths) || self.paths.systemd_unit.exists())
            && let Err(e) = autostart::set_enabled(&self.paths, self.cfg.autostart)
        {
            log::error!("updating autostart: {e:#}");
        }
    }

    /// Apply a settings change from the tray or the mute shortcut: persist it and push
    /// it to the engine. The file is re-read first, so a change just saved by the
    /// settings window is never overwritten with an older copy.
    pub fn update(&mut self, f: impl FnOnce(&mut Config)) {
        self.reload();
        let before = self.cfg.clone();
        f(&mut self.cfg);
        if self.cfg == before {
            return;
        }
        self.apply(&before);
        if let Err(e) = self.cfg.save_to(&self.paths.config_file()) {
            log::error!("saving config: {e:#}");
        }
    }

    pub fn handle(&mut self, event: Event) {
        match event {
            Event::ToggleMute => {
                self.update(|c| c.enabled = !c.enabled);
                log::info!("sounds {} ({})", if self.cfg.enabled { "on" } else { "off" }, self.cfg.mute_shortcut);
            }
            Event::MicActive(active) => self.engine.set_mic_active(active),
            Event::ConfigChanged => self.reload(),
        }
    }

    /// Re-read the config file (written by the settings window or an editor) and
    /// rescan packs. Our own writes come back here too; they change nothing.
    pub fn reload(&mut self) {
        let cfg = match Config::load_from(&self.paths.config_file()) {
            Ok(c) => c,
            Err(e) => return log::error!("reloading config: {e:#}"),
        };
        let packs_before = self.pack_signature();
        let before = std::mem::replace(&mut self.cfg, cfg);
        self.refresh_packs();
        let packs_changed = packs_before != self.pack_signature();
        if self.cfg == before && !packs_changed {
            return;
        }
        if packs_changed {
            self.loaded_pack = None; // the active pack's files or name may have changed
        }
        self.apply(&before);
        log::info!("config reloaded");
    }

    fn apply(&mut self, before: &Config) {
        log::debug!(
            "applying settings: enabled={} volume={} keyup_sounds={} max_duration_ms={}",
            self.cfg.enabled,
            self.cfg.volume,
            self.cfg.keyup_sounds,
            self.cfg.max_duration_ms
        );
        if self.cfg.soundpack_dirs != before.soundpack_dirs || self.cfg.pack_names != before.pack_names {
            self.refresh_packs();
            self.loaded_pack = None;
        }
        self.load_pack();
        self.engine.apply_config(&self.cfg);
        self.mic.set_enabled(self.cfg.mute_on_mic);
        if self.cfg.autostart != before.autostart {
            self.sync_autostart();
        }
        let audible_change = self.cfg.volume != before.volume
            || self.cfg.soundpack != before.soundpack
            || self.cfg.max_duration_ms != before.max_duration_ms
            || (self.cfg.enabled && !before.enabled);
        if audible_change {
            self.engine.preview();
        }
    }
}

/// Built-in pack plus every pack found, with custom names applied to imported packs.
pub fn list_packs(cfg: &Config) -> Vec<PackInfo> {
    let mut packs = soundpack::list_packs(&cfg.search_dirs());
    apply_custom_names(&mut packs, cfg, &Paths::system().soundpack_dir());
    packs
}

/// Custom names ("Rename") exist only for packs imported into TypeOxide (`own_dir`);
/// Mechvibes packs always show their own name.
pub fn apply_custom_names(packs: &mut [PackInfo], cfg: &Config, own_dir: &Path) {
    for p in packs.iter_mut() {
        let imported = p.path.as_deref().is_some_and(|path| path.parent() == Some(own_dir));
        if let Some(name) = cfg.pack_names.get(&p.id).filter(|_| imported) {
            p.name = name.clone();
        }
    }
}

/// Open the settings window in its own process. It only exists while open, so
/// the daemon never carries the GUI's memory.
///
/// `activation_token` comes from the tray click; on Wayland it lets the new window
/// come to the front. If the window is already open, the new process replaces it
/// (see `settings::run`), which is how an open window is brought forward.
pub fn open_settings(activation_token: Option<String>) {
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => return log::error!("locating executable: {e}"),
    };
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("--settings");
    match activation_token {
        Some(token) => {
            cmd.env("XDG_ACTIVATION_TOKEN", token);
        }
        None => {
            cmd.env_remove("XDG_ACTIVATION_TOKEN");
        }
    }
    match cmd.spawn() {
        // Reap the child when it exits so it doesn't linger as a zombie.
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
        }
        Err(e) => log::error!("opening settings: {e}"),
    }
}

/// Open a folder, file or URL with the desktop's default application.
/// Never launches anything from tests.
pub fn xdg_open(target: impl AsRef<std::ffi::OsStr>) {
    let target = target.as_ref();
    if cfg!(test) {
        return;
    }
    // The opened app (browser, file manager) must not write into our terminal/log.
    let quiet = std::process::Stdio::null;
    match std::process::Command::new("xdg-open").arg(target).stdin(quiet()).stdout(quiet()).stderr(quiet()).spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
        }
        Err(e) => log::error!("xdg-open {}: {e}", target.to_string_lossy()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_changes_reach_the_engine() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::from_bases(&tmp.path().join("c"), &tmp.path().join("d"), tmp.path());
        let cfg = Config { autostart: false, ..Config::default() };
        cfg.save_to(&paths.config_file()).unwrap();
        let engine = Engine::new(&cfg);
        let (tx, _rx) = std::sync::mpsc::channel();
        let mic = MicWatcher::spawn(tx, false);
        let mut app = App::new(cfg, engine.clone(), paths.clone(), mic);
        assert!(engine.would_play("KeyA", 0, false), "release sound plays (default on)");

        // The settings window turns key release sounds off and saves.
        let off = Config { keyup_sounds: false, ..app.cfg.clone() };
        off.save_to(&paths.config_file()).unwrap();
        app.handle(Event::ConfigChanged);
        assert!(!app.cfg.keyup_sounds);
        assert!(!engine.would_play("KeyA", 0, false), "no release sound after turning it off");
        assert!(engine.would_play("KeyA", 0, true), "presses still play");
    }

    #[test]
    fn tray_changes_never_overwrite_a_newer_saved_setting() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::from_bases(&tmp.path().join("c"), &tmp.path().join("d"), tmp.path());
        let cfg = Config { autostart: false, ..Config::default() };
        cfg.save_to(&paths.config_file()).unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        let mut app = App::new(cfg.clone(), Engine::new(&cfg), paths.clone(), MicWatcher::spawn(tx, false));

        // The settings window saves key release sounds = off, and before the daemon has
        // processed that, the user scrolls the tray icon to change the volume.
        Config { keyup_sounds: false, ..cfg }.save_to(&paths.config_file()).unwrap();
        app.update(|c| c.volume = 70);

        let on_disk = Config::load_from(&paths.config_file()).unwrap();
        assert_eq!(on_disk.volume, 70, "the tray change is saved");
        assert!(!on_disk.keyup_sounds, "and the settings window's change survives");
        assert!(!app.engine.would_play("KeyA", 0, false));
    }
}
