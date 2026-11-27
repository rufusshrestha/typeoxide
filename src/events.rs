//! Messages from background threads to the main loop.

use crate::paths::Paths;
use inotify::{Inotify, WatchMask};
use std::sync::mpsc::Sender;

#[derive(Debug)]
pub enum Event {
    /// Ctrl+Alt+M was pressed.
    ToggleMute,
    /// A microphone started or stopped recording.
    MicActive(bool),
    /// `config.toml` was written (by the settings window, an editor, or us).
    ConfigChanged,
}

/// Watch the config folder with inotify (no polling) and report writes to `config.toml`.
pub fn watch_config(paths: &Paths, tx: Sender<Event>) -> std::io::Result<()> {
    let dir = paths.config_dir.clone();
    std::fs::create_dir_all(&dir)?;
    let mut inotify = Inotify::init()?;
    inotify.watches().add(&dir, WatchMask::CLOSE_WRITE | WatchMask::MOVED_TO)?;
    std::thread::Builder::new().name("config-watch".into()).spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            let Ok(events) = inotify.read_events_blocking(&mut buf) else { return };
            let changed = events.into_iter().any(|e| e.name.is_some_and(|n| n == "config.toml"));
            if changed && tx.send(Event::ConfigChanged).is_err() {
                return;
            }
        }
    })?;
    Ok(())
}
