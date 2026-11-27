mod app;
mod audio;
mod autostart;
mod config;
mod events;
mod icon;
mod input;
mod keymap;
mod mic;
mod paths;
mod settings;
mod shortcut;
mod soundpack;
mod tray;
mod uninstall;

use anyhow::{Context, Result};
use config::Config;
use ksni::blocking::TrayMethods;
use paths::Paths;
use std::fs::{File, OpenOptions};
use std::io::{IsTerminal, Write};
use std::sync::{Arc, Mutex};

const HELP: &str = "\
typeoxide - mechanical keyboard sounds for Linux

USAGE:
    typeoxide [OPTIONS]

    (no options)       Start in the background with a tray icon. If it is
                       already running, open the settings window instead.

OPTIONS:
    --settings         Open the settings window
    --no-tray          Run without a tray icon (headless)
    --list             List available soundpacks
    --check <path>     Load a soundpack folder or .zip and report what was found
    --autostart on|off Enable/disable start at login, then exit
    --uninstall [-y] [--all]
                       Remove TypeOxide and everything it created; imported sound
                       packs are kept unless --all is given
    --config-path      Print the config file location
    -h, --help         Show this help

Tray icon: click for settings, scroll for volume. Ctrl+Alt+M toggles mute.
";

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn,typeoxide=info,symphonia_bundle_mp3=error,symphonia_format_ogg=error")).init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let paths = Paths::system();
    let mut no_tray = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print!("{HELP}");
                return Ok(());
            }
            "--config-path" => {
                println!("{}", paths.config_file().display());
                return Ok(());
            }
            "--settings" => return settings::run(),
            "--list" => {
                let cfg = Config::read_or_default(&paths.config_file())?;
                for p in app::list_packs(&cfg) {
                    let mark = if p.id == cfg.soundpack { "*" } else { " " };
                    let location = p.path.map(|p| p.display().to_string()).unwrap_or_default();
                    println!("{mark} {:<40} {:<32} {location}", p.id, p.name);
                }
                let dirs: Vec<String> = cfg.search_dirs().iter().map(|d| d.display().to_string()).collect();
                println!("\nSearched: {}", dirs.join(", "));
                return Ok(());
            }
            "--autostart" => {
                i += 1;
                let on = match args.get(i).map(String::as_str) {
                    Some("on") => true,
                    Some("off") => false,
                    _ => anyhow::bail!("--autostart expects `on` or `off`"),
                };
                let mut cfg = Config::load_from(&paths.config_file())?;
                cfg.autostart = on;
                cfg.save_to(&paths.config_file())?;
                autostart::set_enabled(&paths, on)?;
                println!("autostart {}", if on { "enabled" } else { "disabled" });
                return Ok(());
            }
            "--check" => {
                i += 1;
                let path = args.get(i).context("--check expects a soundpack folder or .zip")?;
                return check_pack(std::path::Path::new(path));
            }
            "--uninstall" => {
                let yes = args.iter().any(|a| a == "-y" || a == "--yes");
                let everything = args.iter().any(|a| a == "--all");
                return run_uninstall(&paths, yes, everything);
            }
            "-y" | "--yes" | "--all" => {}
            "--no-tray" => no_tray = true,
            other => anyhow::bail!("unknown argument {other:?}\n\n{HELP}"),
        }
        i += 1;
    }

    let Some(_lock) = daemon_lock(&paths)? else {
        // Already running (e.g. launched from the app menu): show settings instead.
        if no_tray {
            anyhow::bail!("typeoxide is already running");
        }
        return settings::run();
    };
    run_daemon(paths, no_tray)
}

fn run_daemon(paths: Paths, no_tray: bool) -> Result<()> {
    let cfg = Config::load_from(&paths.config_file())?;
    if let Err(e) = autostart::install_launcher(&paths) {
        log::warn!("app menu entry: {e:#}");
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let engine = audio::Engine::new(&cfg);
    let mic = mic::MicWatcher::spawn(tx.clone(), cfg.mute_on_mic);
    let app: app::SharedApp = Arc::new(Mutex::new(app::App::new(cfg, engine.clone(), paths.clone(), mic)));
    input::spawn(engine, tx.clone());
    if let Err(e) = events::watch_config(&paths, tx) {
        log::warn!("not watching the config file ({e}); restart to apply manual edits");
    }

    // At login the panel may start after us, so wait for the tray host instead of
    // failing; the icon appears as soon as a StatusNotifier host is available.
    let tray = if no_tray {
        log::info!("running without tray icon");
        None
    } else {
        match tray::Tray::new(app.clone()).assume_sni_available(true).spawn() {
            Ok(handle) => Some(handle),
            Err(e) => {
                log::warn!("tray icon unavailable ({e}); running without it");
                None
            }
        }
    };

    // Main loop: sleeps until a background thread has something to say.
    for event in rx {
        app.lock().unwrap().handle(event);
        // The app lock is released before touching the tray (its callbacks take it).
        if let Some(t) = &tray {
            t.update(|_| ());
        }
    }
    Ok(())
}

/// Single-instance lock; the file holds the daemon's PID for uninstall.
/// Returns `None` if another instance holds it.
fn daemon_lock(paths: &Paths) -> Result<Option<File>> {
    let path = paths.daemon_lock();
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .with_context(|| format!("opening {}", path.display()))?;
    match file.try_lock() {
        Ok(()) => {
            file.set_len(0)?;
            write!(file, "{}", std::process::id())?;
            Ok(Some(file))
        }
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(e).with_context(|| format!("locking {}", path.display())),
    }
}

fn run_uninstall(paths: &Paths, yes: bool, everything: bool) -> Result<()> {
    let packs = uninstall::user_packs(paths);
    println!("This stops TypeOxide and removes its settings, start-at-login and app menu entries, and the program.");
    if !packs.is_empty() {
        if everything {
            println!("Your {} imported sound pack(s) in {} will be deleted too.", packs.len(), paths.soundpack_dir().display());
        } else {
            println!(
                "Your {} imported sound pack(s) in {} will be kept (add --all to delete them).",
                packs.len(),
                paths.soundpack_dir().display()
            );
        }
    }
    if !yes {
        if !std::io::stdin().is_terminal() {
            anyhow::bail!("refusing to uninstall without a terminal; pass --yes");
        }
        print!("Uninstall? [y/N] ");
        std::io::stdout().flush()?;
        let mut answer = String::new();
        std::io::stdin().read_line(&mut answer)?;
        if !answer.trim().eq_ignore_ascii_case("y") {
            println!("Cancelled.");
            return Ok(());
        }
    }
    let exe = std::env::current_exe().ok();
    let r = uninstall::uninstall(paths, exe.as_deref(), everything)?;
    for p in &r.removed {
        println!("removed  {}", p.display());
    }
    for p in &r.kept {
        println!("kept     {}", p.display());
    }
    for p in &r.problems {
        println!("problem  {p}");
    }
    if let Some(note) = &r.binary_note {
        println!("note     {note}");
    }
    println!("TypeOxide was uninstalled.");
    Ok(())
}

fn check_pack(path: &std::path::Path) -> Result<()> {
    let source = soundpack::PackSource::open(path)?;
    let spec = soundpack::spec::parse(&source.read_config()?)?;
    if spec.kind == soundpack::spec::PackKind::Mouse {
        anyhow::bail!("{} is a mouse soundpack; typeoxide plays keyboard packs", path.display());
    }
    let defined = spec.keys.len();
    let with_release = spec.keys.values().filter(|k| k.up.is_some()).count();
    let fallback = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let pack = soundpack::SoundPack::load(&source, &fallback)?;
    println!("OK  {}", pack.name);
    println!("    keys defined:    {defined} ({with_release} with release sounds)");
    println!("    keys playable:   {}", pack.key_count());
    println!("    audio files:     {}", pack.buffers.len());
    if pack.recommended_volume != 1.0 || pack.random_pitch {
        println!(
            "    options:         volume x{}, random pitch {}",
            pack.recommended_volume, pack.random_pitch
        );
    }
    Ok(())
}
