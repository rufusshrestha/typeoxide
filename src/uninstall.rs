//! Remove everything TypeOxide created (see [`Paths`]), except soundpacks the
//! user imported. A fresh install with nothing imported leaves nothing behind.

use crate::paths::Paths;
use anyhow::Result;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug, Default)]
pub struct Report {
    pub removed: Vec<PathBuf>,
    /// Kept on purpose (user-imported soundpacks).
    pub kept: Vec<PathBuf>,
    /// Things that couldn't be removed, with the reason.
    pub problems: Vec<String>,
    /// Set when the binary was left in place (e.g. a development build).
    pub binary_note: Option<String>,
}

/// What uninstall would keep: the user-imported soundpacks.
pub fn user_packs(paths: &Paths) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(paths.soundpack_dir()) else { return Vec::new() };
    let mut v: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .map(|e| e.path())
        .collect();
    v.sort();
    v
}

/// Uninstall. `exe` is the binary to remove (`None` keeps it, used by tests).
/// With `everything`, imported sound packs are deleted too; otherwise they're kept.
pub fn uninstall(paths: &Paths, exe: Option<&Path>, everything: bool) -> Result<Report> {
    let mut r = Report::default();
    stop_daemon(paths);
    disable_systemd_unit(paths, &mut r);

    for f in [&paths.autostart_file, &paths.launcher_file, &paths.icon_file, &paths.daemon_lock(), &paths.settings_lock()] {
        remove_file(f, &mut r);
    }
    remove_dir_all(&paths.config_dir, &mut r);

    // Soundpacks: keep user imports (unless removing everything); drop leftovers like
    // interrupted import staging.
    let keep = if everything { Vec::new() } else { user_packs(paths) };
    if let Ok(entries) = std::fs::read_dir(paths.soundpack_dir()) {
        for e in entries.flatten() {
            if !keep.contains(&e.path()) {
                remove_any(&e.path(), &mut r);
            }
        }
    }
    if keep.is_empty() {
        remove_dir_all(&paths.data_dir, &mut r);
    } else {
        r.kept = keep;
        // Remove anything else we might have put in the data folder.
        if let Ok(entries) = std::fs::read_dir(&paths.data_dir) {
            for e in entries.flatten() {
                if e.path() != paths.soundpack_dir() {
                    remove_any(&e.path(), &mut r);
                }
            }
        }
    }
    // Shared folders (e.g. ~/.config/autostart) are removed only if we left them
    // empty, i.e. TypeOxide was the only thing in them.
    for f in [&paths.autostart_file, &paths.launcher_file] {
        if let Some(dir) = f.parent()
            && std::fs::remove_dir(dir).is_ok()
        {
            r.removed.push(dir.to_owned());
        }
    }
    // icons/hicolor/256x256/apps -> ... -> icons, each only if now empty.
    let mut dir = paths.icon_file.parent();
    for _ in 0..4 {
        let Some(d) = dir else { break };
        if std::fs::remove_dir(d).is_err() {
            break;
        }
        r.removed.push(d.to_owned());
        dir = d.parent();
    }

    if let Some(exe) = exe {
        remove_binary(exe, &mut r);
    }
    Ok(r)
}

fn remove_file(path: &Path, r: &mut Report) {
    match std::fs::remove_file(path) {
        Ok(()) => r.removed.push(path.to_owned()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => r.problems.push(format!("{}: {e}", path.display())),
    }
}

fn remove_dir_all(path: &Path, r: &mut Report) {
    match std::fs::remove_dir_all(path) {
        Ok(()) => r.removed.push(path.to_owned()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => r.problems.push(format!("{}: {e}", path.display())),
    }
}

fn remove_any(path: &Path, r: &mut Report) {
    if path.is_dir() { remove_dir_all(path, r) } else { remove_file(path, r) }
}

/// Is `pid` a running typeoxide process (other than this one)?
pub(crate) fn is_typeoxide(pid: i32) -> bool {
    pid > 0
        && pid as u32 != std::process::id()
        && std::fs::read_link(format!("/proc/{pid}/exe"))
            .is_ok_and(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("typeoxide")))
}

fn stop_daemon(paths: &Paths) {
    let Some(pid) = std::fs::read_to_string(paths.daemon_lock())
        .ok()
        .and_then(|s| s.trim().parse::<i32>().ok())
        .filter(|p| is_typeoxide(*p))
    else {
        return;
    };
    // SAFETY: plain syscall with a PID we just verified belongs to typeoxide.
    unsafe { libc::kill(pid, libc::SIGTERM) };
    let deadline = Instant::now() + Duration::from_secs(3);
    while is_typeoxide(pid) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    if is_typeoxide(pid) {
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
}

fn disable_systemd_unit(paths: &Paths, r: &mut Report) {
    if !paths.systemd_unit.exists() {
        return;
    }
    let _ = std::process::Command::new("systemctl")
        .args(["--user", "disable", "--now", "typeoxide.service"])
        .output();
    remove_file(&paths.systemd_unit, r);
    let _ = std::process::Command::new("systemctl").args(["--user", "daemon-reload"]).output();
}

/// Installed by a .deb / .rpm? Then the package manager owns the binary.
pub fn package_remove_hint(exe: &Path) -> Option<String> {
    if !(exe.starts_with("/usr") && !exe.starts_with("/usr/local")) {
        return None;
    }
    let cmd = if Path::new("/var/lib/dpkg/info/typeoxide.list").exists() {
        "sudo apt remove typeoxide"
    } else if Path::new("/usr/bin/zypper").exists() {
        "sudo zypper remove typeoxide"
    } else if Path::new("/usr/bin/dnf").exists() {
        "sudo dnf remove typeoxide"
    } else {
        "your package manager"
    };
    Some(format!("The program was installed as a system package; remove it with: {cmd}"))
}

fn remove_binary(exe: &Path, r: &mut Report) {
    if let Some(hint) = package_remove_hint(exe) {
        r.binary_note = Some(hint);
        return;
    }
    if exe.components().any(|c| c.as_os_str() == "target") {
        r.binary_note = Some(format!(
            "{} is a development build; delete it yourself (e.g. `cargo clean`).",
            exe.display()
        ));
        return;
    }
    // Installed with `cargo install`: let cargo remove it and its records.
    let in_cargo_bin = exe.parent().is_some_and(|d| d.ends_with(".cargo/bin"));
    if in_cargo_bin {
        let ok = std::process::Command::new("cargo")
            .args(["uninstall", "typeoxide"])
            .output()
            .is_ok_and(|o| o.status.success());
        if ok || !exe.exists() {
            r.removed.push(exe.to_owned());
            return;
        }
    }
    remove_file(exe, r);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_paths() -> (tempfile::TempDir, Paths) {
        let tmp = tempfile::tempdir().unwrap();
        let p = Paths::from_bases(&tmp.path().join("config"), &tmp.path().join("data"), &tmp.path().join("run"));
        std::fs::create_dir_all(&p.runtime_dir).unwrap();
        (tmp, p)
    }

    /// Everything a fresh install creates.
    fn fresh_install(p: &Paths) {
        crate::config::Config::default().save_to(&p.config_file()).unwrap();
        crate::autostart::set_enabled(p, true).unwrap();
        crate::autostart::install_launcher(p).unwrap();
        std::fs::write(p.daemon_lock(), "999999999").unwrap();
        std::fs::write(p.settings_lock(), "").unwrap();
        std::fs::create_dir_all(p.soundpack_dir()).unwrap(); // "Open soundpack folder" was used
    }

    fn files_under(root: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut stack = vec![root.to_owned()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                if e.path().is_dir() { stack.push(e.path()) } else { out.push(e.path()) }
            }
        }
        out
    }

    #[test]
    fn fresh_install_leaves_nothing_behind() {
        let (tmp, p) = temp_paths();
        fresh_install(&p);
        let r = uninstall(&p, None, false).unwrap();
        assert!(r.problems.is_empty(), "{:?}", r.problems);
        assert!(r.kept.is_empty());
        assert_eq!(files_under(tmp.path()), Vec::<PathBuf>::new());
        assert!(!p.config_dir.exists());
        assert!(!p.data_dir.exists());
        assert!(!p.autostart_file.parent().unwrap().exists());
    }

    #[test]
    fn user_imported_packs_are_kept() {
        let (tmp, p) = temp_paths();
        fresh_install(&p);
        let pack = p.soundpack_dir().join("My Pack");
        std::fs::create_dir_all(&pack).unwrap();
        std::fs::write(pack.join("config.json"), "{}").unwrap();
        std::fs::write(p.soundpack_dir().join("other.zip"), "zip").unwrap();
        std::fs::create_dir_all(p.soundpack_dir().join(".import-123")).unwrap();

        let r = uninstall(&p, None, false).unwrap();
        assert_eq!(r.kept.len(), 2);
        let mut left = files_under(tmp.path());
        left.sort();
        assert_eq!(left, vec![p.soundpack_dir().join("My Pack/config.json"), p.soundpack_dir().join("other.zip")]);
    }

    #[test]
    fn shared_folders_with_other_apps_are_kept() {
        let (_tmp, p) = temp_paths();
        fresh_install(&p);
        let other = p.autostart_file.with_file_name("other-app.desktop");
        std::fs::write(&other, "x").unwrap();
        uninstall(&p, None, false).unwrap();
        assert!(other.exists());
        assert!(!p.launcher_file.parent().unwrap().exists(), "empty one is removed");
    }

    #[test]
    fn everything_removes_imported_packs_too() {
        let (tmp, p) = temp_paths();
        fresh_install(&p);
        let pack = p.soundpack_dir().join("My Pack");
        std::fs::create_dir_all(&pack).unwrap();
        std::fs::write(pack.join("config.json"), "{}").unwrap();
        let r = uninstall(&p, None, true).unwrap();
        assert!(r.kept.is_empty());
        assert_eq!(files_under(tmp.path()), Vec::<PathBuf>::new(), "nothing left at all");
        assert!(!p.data_dir.exists());
    }

    #[test]
    fn uninstall_twice_is_harmless() {
        let (_tmp, p) = temp_paths();
        fresh_install(&p);
        uninstall(&p, None, false).unwrap();
        let r = uninstall(&p, None, false).unwrap();
        assert!(r.removed.is_empty() && r.problems.is_empty());
    }

    #[test]
    fn development_builds_are_not_deleted() {
        let (tmp, p) = temp_paths();
        let exe = tmp.path().join("proj/target/release/typeoxide");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "bin").unwrap();
        let r = uninstall(&p, Some(&exe), false).unwrap();
        assert!(exe.exists());
        assert!(r.binary_note.is_some());
    }

    #[test]
    fn installed_binary_is_removed() {
        let (tmp, p) = temp_paths();
        let exe = tmp.path().join("bin/typeoxide");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "bin").unwrap();
        let r = uninstall(&p, Some(&exe), false).unwrap();
        assert!(!exe.exists());
        assert!(r.removed.contains(&exe));
    }

    #[test]
    fn package_installs_are_left_to_the_package_manager() {
        assert!(package_remove_hint(Path::new("/usr/bin/typeoxide")).is_some());
        assert!(package_remove_hint(Path::new("/usr/local/bin/typeoxide")).is_none());
        assert!(package_remove_hint(Path::new("/home/u/.cargo/bin/typeoxide")).is_none());
    }

    #[test]
    fn stale_pid_is_ignored() {
        assert!(!is_typeoxide(999_999_999));
        assert!(!is_typeoxide(std::process::id() as i32), "never kills itself");
    }
}
