//! Global keyboard capture via evdev (`/dev/input/event*`).
//!
//! Works on X11, Wayland and the console alike, because it reads the kernel input
//! devices directly. The user must be able to read those devices, which on most
//! distributions means being a member of the `input` group.

use crate::audio::Engine;
use crate::events::Event;
use crate::keymap::web_code;
use crate::shortcut::Held;
use evdev::{Device, EventSummary, KeyCode};
use inotify::{Inotify, WatchMask};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Open every keyboard now, then open new ones when they are plugged in.
/// Hot-plug uses inotify on `/dev/input`, so nothing runs while nothing changes.
pub fn spawn(engine: Arc<Engine>, tx: Sender<Event>) {
    std::thread::Builder::new()
        .name("input-scan".into())
        .spawn(move || scan_loop(engine, tx))
        .expect("spawn input scanner");
}

fn is_keyboard(dev: &Device) -> bool {
    dev.supported_keys().is_some_and(|keys| {
        keys.contains(KeyCode::KEY_A)
            && keys.contains(KeyCode::KEY_Z)
            && keys.contains(KeyCode::KEY_SPACE)
            && keys.contains(KeyCode::KEY_ENTER)
    })
}

fn scan_loop(engine: Arc<Engine>, tx: Sender<Event>) {
    let open: Arc<Mutex<HashSet<PathBuf>>> = Arc::default();
    let found = scan(&engine, &tx, &open);
    if found == 0 {
        log::warn!(
            "no readable keyboards found in /dev/input. Add yourself to the `input` group: \
             sudo usermod -aG input $USER (then log out and back in)"
        );
    }

    let inotify = Inotify::init().and_then(|i| {
        // ATTRIB: udev sets permissions just after creating the node.
        i.watches().add("/dev/input", WatchMask::CREATE | WatchMask::ATTRIB).map(|_| i)
    });
    let mut inotify = match inotify {
        Ok(i) => i,
        Err(e) => {
            log::warn!("can't watch /dev/input for new keyboards ({e}); checking every 10 s");
            loop {
                std::thread::sleep(Duration::from_secs(10));
                scan(&engine, &tx, &open);
            }
        }
    };
    let mut buf = [0u8; 4096];
    loop {
        let Ok(events) = inotify.read_events_blocking(&mut buf) else { return };
        if events.into_iter().any(|e| e.name.is_some_and(|n| n.to_string_lossy().starts_with("event"))) {
            std::thread::sleep(Duration::from_millis(300)); // let udev finish
            scan(&engine, &tx, &open);
        }
    }
}

/// Open keyboards not yet open. Returns how many keyboards exist.
fn scan(engine: &Arc<Engine>, tx: &Sender<Event>, open: &Arc<Mutex<HashSet<PathBuf>>>) -> usize {
    let mut found = 0;
    for (path, dev) in evdev::enumerate() {
        if !is_keyboard(&dev) {
            continue;
        }
        found += 1;
        if !open.lock().unwrap().insert(path.clone()) {
            continue;
        }
        log::info!("listening on {} ({})", path.display(), dev.name().unwrap_or("unknown"));
        let (engine, tx, open) = (engine.clone(), tx.clone(), open.clone());
        std::thread::Builder::new()
            .name(format!("input-{}", short(&path)))
            .spawn(move || {
                read_device(dev, &engine, &tx);
                log::info!("device {} closed", path.display());
                open.lock().unwrap().remove(&path);
            })
            .expect("spawn input thread");
    }
    found
}

fn short(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Tracks the modifier keys held on one keyboard.
#[derive(Default)]
struct Modifiers {
    ctrl: [bool; 2],
    alt: [bool; 2],
    shift: [bool; 2],
    sup: [bool; 2],
}

impl Modifiers {
    /// Feed a key event; returns true if the key is a modifier.
    fn feed(&mut self, code: KeyCode, value: i32) -> bool {
        let pressed = value != 0;
        let slot = match code {
            KeyCode::KEY_LEFTCTRL => &mut self.ctrl[0],
            KeyCode::KEY_RIGHTCTRL => &mut self.ctrl[1],
            KeyCode::KEY_LEFTALT => &mut self.alt[0],
            KeyCode::KEY_RIGHTALT => &mut self.alt[1],
            KeyCode::KEY_LEFTSHIFT => &mut self.shift[0],
            KeyCode::KEY_RIGHTSHIFT => &mut self.shift[1],
            KeyCode::KEY_LEFTMETA => &mut self.sup[0],
            KeyCode::KEY_RIGHTMETA => &mut self.sup[1],
            _ => return false,
        };
        *slot = pressed;
        true
    }

    fn held(&self) -> Held {
        Held {
            ctrl: self.ctrl.contains(&true),
            alt: self.alt.contains(&true),
            shift: self.shift.contains(&true),
            sup: self.sup.contains(&true),
        }
    }
}

fn read_device(mut dev: Device, engine: &Engine, tx: &Sender<Event>) {
    let mut mods = Modifiers::default();
    loop {
        let events = match dev.fetch_events() {
            Ok(ev) => ev,
            Err(e) => {
                log::debug!("read error: {e}");
                return; // device unplugged
            }
        };
        for ev in events {
            if let EventSummary::Key(_, code, value) = ev.destructure() {
                let is_modifier = mods.feed(code, value);
                if !is_modifier
                    && value == 1
                    && let Some(name) = web_code(code)
                    && engine.is_mute_shortcut(name, mods.held())
                {
                    let _ = tx.send(Event::ToggleMute);
                    continue;
                }
                // 1 = press, 0 = release, 2 = autorepeat (ignored)
                let down = match value {
                    1 => true,
                    0 => false,
                    _ => continue,
                };
                if let Some(name) = web_code(code) {
                    engine.key(name, code.code(), down);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_are_tracked_on_either_side() {
        let mut m = Modifiers::default();
        assert_eq!(m.held(), Held::default());
        assert!(m.feed(KeyCode::KEY_LEFTCTRL, 1));
        assert!(m.feed(KeyCode::KEY_RIGHTALT, 1));
        assert!(!m.feed(KeyCode::KEY_M, 1), "M is not a modifier");
        assert_eq!(m.held(), Held { ctrl: true, alt: true, ..Held::default() });
        m.feed(KeyCode::KEY_RIGHTMETA, 2); // autorepeat still counts as held
        assert!(m.held().sup);
        m.feed(KeyCode::KEY_LEFTCTRL, 0);
        assert!(!m.held().ctrl);
    }
}
