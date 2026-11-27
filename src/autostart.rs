//! Desktop entries: start-at-login (XDG autostart, honoured by GNOME, KDE, XFCE,
//! Cinnamon, MATE, LXQt, ...) and an app-menu launcher, so TypeOxide can be
//! found in Activities / the app grid even on desktops without a tray.
//!
//! Both run plain `typeoxide`: it starts the daemon, or opens the settings
//! window if the daemon is already running.

use crate::paths::Paths;
use anyhow::{Context, Result};
use std::path::Path;

/// `icon` is the full path of the installed PNG: a path (rather than a theme icon
/// name) works even when a stale icon-theme cache in `~/.local/share/icons` hides
/// newly added icons from GNOME.
fn entry(exe: &Path, icon: &Path, autostart: bool) -> String {
    let exe = exe.to_string_lossy().replace('"', "\\\"");
    let icon = icon.to_string_lossy();
    let mut s = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=TypeOxide\n\
         GenericName=Keyboard Sounds\n\
         Comment=Mechanical keyboard sounds\n\
         Exec=\"{exe}\"\n\
         Icon={icon}\n\
         Terminal=false\n\
         StartupWMClass=typeoxide\n\
         Categories=Utility;Audio;\n\
         Keywords=keyboard;sound;click;mechvibes;\n\
         StartupNotify=false\n"
    );
    if autostart {
        s.push_str("NoDisplay=true\nX-GNOME-Autostart-enabled=true\nX-GNOME-Autostart-Delay=3\n");
    }
    s
}

fn write_if_changed(path: &Path, contents: &str) -> Result<()> {
    if std::fs::read_to_string(path).is_ok_and(|c| c == contents) {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, contents).with_context(|| format!("writing {}", path.display()))
}

fn remove(path: &Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(e).with_context(|| format!("removing {}", path.display()))
        }
        _ => Ok(()),
    }
}

pub fn is_enabled(paths: &Paths) -> bool {
    paths.autostart_file.exists()
}

/// Turn start-at-login on or off.
///
/// Normally that's the XDG autostart entry (pointing at the running binary). If the
/// optional systemd user unit is installed (`contrib/typeoxide.service`), the unit is
/// enabled or disabled instead, so there is only ever one way it starts, and "off"
/// really means off.
pub fn set_enabled(paths: &Paths, enable: bool) -> Result<()> {
    if paths.systemd_unit.exists() {
        systemctl(&[if enable { "enable" } else { "disable" }, "typeoxide.service"]);
        return remove(&paths.autostart_file);
    }
    if enable {
        let exe = std::env::current_exe().context("locating executable")?;
        install_icon(paths, &exe)?;
        write_if_changed(&paths.autostart_file, &entry(&exe, &paths.icon_file, true))
    } else {
        remove(&paths.autostart_file)
    }
}

/// `systemctl --user ...`, ignoring failures (e.g. no systemd). Never run by tests.
fn systemctl(args: &[&str]) {
    if cfg!(test) {
        return;
    }
    match std::process::Command::new("systemctl").arg("--user").args(args).output() {
        Ok(o) if !o.status.success() => {
            log::warn!("systemctl --user {}: {}", args.join(" "), String::from_utf8_lossy(&o.stderr).trim())
        }
        Err(e) => log::warn!("systemctl: {e}"),
        _ => {}
    }
}

/// Make sure the app-menu entry exists and points at the running binary.
/// Skipped for .deb/.rpm installs, which ship their own system-wide entry.
pub fn install_launcher(paths: &Paths) -> Result<()> {
    let exe = std::env::current_exe().context("locating executable")?;
    if crate::uninstall::package_remove_hint(&exe).is_some()
        && Path::new("/usr/share/applications/typeoxide.desktop").exists()
    {
        remove(&paths.icon_file)?;
        return remove(&paths.launcher_file);
    }
    install_icon(paths, &exe)?;
    write_if_changed(&paths.launcher_file, &entry(&exe, &paths.icon_file, false))
}

/// Put the app icon in the user's icon theme (packages ship it system-wide).
fn install_icon(paths: &Paths, exe: &Path) -> Result<()> {
    if crate::uninstall::package_remove_hint(exe).is_some()
        && Path::new("/usr/share/icons/hicolor/256x256/apps/typeoxide.png").exists()
    {
        return Ok(());
    }
    let png = crate::icon::APP_PNG;
    if std::fs::read(&paths.icon_file).is_ok_and(|c| c == png) {
        return Ok(());
    }
    if let Some(dir) = paths.icon_file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&paths.icon_file, png).with_context(|| format!("writing {}", paths.icon_file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autostart_toggle_and_launcher() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::from_bases(&tmp.path().join("c"), &tmp.path().join("d"), tmp.path());
        assert!(!is_enabled(&paths));
        set_enabled(&paths, true).unwrap();
        assert!(is_enabled(&paths));
        let text = std::fs::read_to_string(&paths.autostart_file).unwrap();
        assert!(text.contains("Exec=\"") && text.contains("NoDisplay=true"));
        set_enabled(&paths, false).unwrap();
        assert!(!is_enabled(&paths));
        set_enabled(&paths, false).unwrap(); // removing twice is fine

        // With a systemd unit installed, the toggle manages that, not the desktop entry.
        std::fs::create_dir_all(paths.systemd_unit.parent().unwrap()).unwrap();
        std::fs::write(&paths.systemd_unit, "[Unit]\n").unwrap();
        set_enabled(&paths, true).unwrap();
        assert!(!is_enabled(&paths), "no duplicate autostart entry next to the unit");
        std::fs::remove_file(&paths.systemd_unit).unwrap();

        install_launcher(&paths).unwrap();
        let text = std::fs::read_to_string(&paths.launcher_file).unwrap();
        assert!(text.contains("Name=TypeOxide") && !text.contains("NoDisplay"));
        assert!(text.contains(&format!("Icon={}", paths.icon_file.display())), "icon by full path");
        let icon = std::fs::read(&paths.icon_file).unwrap();
        assert!(icon.starts_with(b"\x89PNG"), "icon installed");
    }
}
