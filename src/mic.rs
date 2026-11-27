//! Detect whether any application is recording from a microphone.
//!
//! Reads the kernel's ALSA capture status (`/proc/asound/card*/pcm*c/sub*/status`),
//! which shows `state: RUNNING` while a capture device is open. That works with
//! PipeWire, PulseAudio and plain ALSA, for built-in and USB microphones, and costs
//! one tiny file read every couple of seconds. Bluetooth headset microphones don't
//! go through ALSA and are not detected.

use crate::events::Event;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;

const POLL: Duration = Duration::from_secs(2);

/// Handle to the watcher thread. It only runs while enabled.
pub struct MicWatcher {
    enabled: Arc<AtomicBool>,
    thread: std::thread::Thread,
}

impl MicWatcher {
    pub fn spawn(tx: Sender<Event>, enabled: bool) -> Self {
        let flag = Arc::new(AtomicBool::new(enabled));
        let f = flag.clone();
        let handle = std::thread::Builder::new()
            .name("mic-watch".into())
            .spawn(move || run(&f, &tx, Path::new("/proc/asound")))
            .expect("spawn mic watcher");
        Self { enabled: flag, thread: handle.thread().clone() }
    }

    pub fn set_enabled(&self, enabled: bool) {
        if self.enabled.swap(enabled, Ordering::Relaxed) != enabled {
            self.thread.unpark();
        }
    }
}

fn run(enabled: &AtomicBool, tx: &Sender<Event>, root: &Path) {
    let mut last = false;
    loop {
        if !enabled.load(Ordering::Relaxed) {
            if last {
                last = false;
                let _ = tx.send(Event::MicActive(false));
            }
            std::thread::park(); // sleeps until re-enabled
            continue;
        }
        let active = capture_running(root);
        if active != last {
            last = active;
            log::info!("microphone {}", if active { "in use: muting" } else { "released" });
            if tx.send(Event::MicActive(active)).is_err() {
                return;
            }
        }
        std::thread::park_timeout(POLL);
    }
}

/// True if any ALSA capture substream under `root` is running.
pub fn capture_running(root: &Path) -> bool {
    let Ok(cards) = std::fs::read_dir(root) else { return false };
    cards
        .flatten()
        .filter(|c| c.file_name().to_string_lossy().starts_with("card"))
        .filter_map(|c| std::fs::read_dir(c.path()).ok())
        .flatten()
        .flatten()
        .filter(|pcm| {
            let n = pcm.file_name();
            let n = n.to_string_lossy();
            n.starts_with("pcm") && n.ends_with('c')
        })
        .filter_map(|pcm| std::fs::read_dir(pcm.path()).ok())
        .flatten()
        .flatten()
        .map(|sub| -> PathBuf { sub.path().join("status") })
        .any(|status| {
            std::fs::read_to_string(status)
                .is_ok_and(|s| s.lines().next().is_some_and(|l| l.trim() == "state: RUNNING"))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake(root: &Path, card: &str, pcm: &str, status: &str) {
        let d = root.join(card).join(pcm).join("sub0");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("status"), status).unwrap();
    }

    #[test]
    fn detects_running_capture_only() {
        let tmp = tempfile::tempdir().unwrap();
        let r = tmp.path();
        assert!(!capture_running(r));
        fake(r, "card0", "pcm0c", "closed\n");
        fake(r, "card0", "pcm0p", "state: RUNNING\n"); // playback doesn't count
        assert!(!capture_running(r));
        fake(r, "card1", "pcm1c", "state: RUNNING\nowner_pid   : 123\n");
        assert!(capture_running(r));
    }

    #[test]
    fn missing_proc_is_not_an_error() {
        assert!(!capture_running(Path::new("/nonexistent/asound")));
    }

    #[test]
    fn watcher_reports_changes_and_sleeps_when_disabled() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().to_owned();
        fake(&root, "card0", "pcm0c", "state: RUNNING\n");
        let (tx, rx) = std::sync::mpsc::channel();
        let flag = Arc::new(AtomicBool::new(true));
        let f = flag.clone();
        let r = root.clone();
        let t = std::thread::spawn(move || run(&f, &tx, &r));
        assert!(matches!(rx.recv_timeout(Duration::from_secs(1)), Ok(Event::MicActive(true))));
        flag.store(false, Ordering::Relaxed);
        t.thread().unpark();
        assert!(matches!(rx.recv_timeout(Duration::from_secs(3)), Ok(Event::MicActive(false))));
    }
}
