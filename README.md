# TypeOxide

Mechanical keyboard sounds for Linux. TypeOxide runs quietly in the background with a tray
icon, starts at login, and plays any [Mechvibes](https://mechvibes.com) keyboard soundpack
you download, with no conversion step.

[![CI](https://github.com/rufusshrestha/typeoxide/actions/workflows/ci.yml/badge.svg)](https://github.com/rufusshrestha/typeoxide/actions/workflows/ci.yml)

**Author:** Rufus Shrestha
**License:** MIT (See LICENSE.md for Terms and Conditions of usage)
**Version:** 1.0.0

<p align="center">
  <a href="docs/media/typeoxide-demo.mp4"><img src="docs/images/settings-light.png" alt="TypeOxide settings window" width="420"></a>
  <br>
  <a href="https://github.com/user-attachments/assets/e91f179d-0255-4c72-84e4-ce9f3a655b10">▶ Watch the demo, with sound</a>
</p>

### Support TypeOxide

If TypeOxide makes your typing a little more enjoyable, consider buying me a coffee.
It keeps this project, and free software like it, going.

[![Donate with PayPal](https://img.shields.io/badge/Donate-PayPal-00457C?logo=paypal&logoColor=white)](https://www.paypal.com/donate/?hosted_button_id=QDKYX6UD6K8T6)

## Table of Contents

- [Features](#features)
- [Screenshots](#screenshots)
- [Installation](#installation)
- [Quick Start](#quick-start)
- [Settings Window](#settings-window)
- [Tray Menu](#tray-menu)
- [Soundpacks](#soundpacks)
- [Configuration](#configuration)
- [Command Line](#command-line)
- [Start at Login](#start-at-login)
- [Uninstall](#uninstall)
- [Resource Use](#resource-use)
- [Troubleshooting](#troubleshooting)
- [Development](#development)
- [License](#license)
- [Credits](#credits)

## Features

- **Works everywhere on Linux**: X11 and Wayland (GNOME, KDE Plasma, XFCE, Cinnamon, Sway,
  Hyprland, ...). Keys are read from the kernel (`/dev/input`), not the display server.
- **Plays any Mechvibes soundpack as downloaded**: v1 and v2 configs, single-file and
  per-key-file packs, press and release sounds, folders or `.zip` files.
- **Finds your existing packs**: Mechvibes 3 and Mechvibes 2 pack folders are scanned
  automatically.
- **Built-in default sound**, synthesized in code, with press and release sounds: works straight after install, no packs needed.
- **Settings window**: click the tray icon to import, rename and delete packs, set volume,
  sound length, start at login, mic auto-mute, shortcut and theme (system / light / dark).
- **Mutes itself during calls**: sounds pause while any app records from a microphone.
- **Mute shortcut** (`Ctrl+Alt+M`, remappable) works from anywhere, X11 and Wayland.
- **Starts at login** (on by default) via the standard XDG autostart entry.
- **Easy on CPU and battery**: no polling loops; the audio device is opened only while
  you type and released after 15 s of quiet; ~11 MB of memory in the background.
- **Clean uninstall**: one button removes everything except packs you imported.
- **Plain config file**: `~/.config/typeoxide/config.toml`, every option optional.

## Screenshots

| Light | Dark |
|---|---|
| ![Settings window, light theme](docs/images/settings-light.png) | ![Settings window, dark theme](docs/images/settings-dark.png) |

<details>
<summary>The whole settings window</summary>

![All settings, dark theme](docs/images/settings-full-dark.png)

</details>

**Tray icon:** ![TypeOxide tray icon](docs/images/tray-icon.png) when sounds are on,
![TypeOxide tray icon, muted](docs/images/tray-icon-muted.png) when muted or paused during a call.

**Demo video:** [typeoxide-demo.mp4](docs/media/typeoxide-demo.mp4) (8 s, with the
built-in sound typing a sentence, including key release sounds).

## Installation

### Requirements

- **Keyboard access**: your user must be in the `input` group:

  ```bash
  sudo usermod -aG input $USER     # then log out and back in
  ```

- **Tray icon** (optional): any StatusNotifierItem host. KDE, XFCE, Cinnamon, MATE, LXQt,
  Budgie and waybar have one built in. On stock GNOME install the
  *AppIndicator and KStatusNotifierItem Support* extension (Ubuntu ships it enabled).
  Without a tray host the sounds still work.

### From a release (recommended)

Download from [GitHub Releases](https://github.com/rufusshrestha/typeoxide/releases/latest)
(x86_64 and arm64; needs glibc 2.35+: Ubuntu 22.04+, Debian 12+, Fedora 36+, openSUSE Leap 15.5+).

| Distribution | File | Install |
|---|---|---|
| Debian / Ubuntu / Mint / Pop!_OS | `typeoxide_<version>-1_amd64.deb` (or `_arm64`) | `sudo apt install ./typeoxide_*.deb` |
| Fedora / RHEL / openSUSE | `typeoxide-<version>-1.x86_64.rpm` (or `.aarch64`) | `sudo dnf install ./typeoxide-*.rpm` (openSUSE: `sudo zypper install ./typeoxide-*.rpm`) |
| Any distribution | `typeoxide-<version>-x86_64-linux.tar.gz` | extract, then copy `typeoxide` to `~/.local/bin/` |

Each release also has the bare executable and `SHA256SUMS`. Then run `typeoxide` (or
open **TypeOxide** from your app menu).

### From source

Needs Rust 1.89+ (edition 2024) and the ALSA headers with `pkg-config`
(works with PipeWire and PulseAudio):

| Distribution | Command |
|---|---|
| Debian / Ubuntu | `sudo apt install build-essential pkg-config libasound2-dev` |
| Fedora | `sudo dnf install gcc pkgconf-pkg-config alsa-lib-devel` |
| Arch | `sudo pacman -S base-devel alsa-lib` |

```bash
git clone https://github.com/rufusshrestha/typeoxide.git
cd typeoxide
cargo install --path .        # installs ~/.cargo/bin/typeoxide
typeoxide                     # first run: adds the app menu entry and start-at-login
```

`cargo install` only copies the program; TypeOxide adds itself to the app menu and to
start-at-login the first time it runs.

## Quick Start

```bash
typeoxide
```

That's it: the tray icon appears, typing clicks (at 50% volume), start-at-login is on,
and TypeOxide appears in your app menu. Launching it again (from the menu or a terminal)
while it's running opens the settings window.

## Settings Window

Click the tray icon (or launch **TypeOxide** from the app menu) to open it:

| Section | What you can do |
|---|---|
| **Sounds on / Muted** | Mute or unmute (same as Ctrl+Alt+M) |
| **Sound pack** | Pick a pack; **Import** (download) a Mechvibes pack into TypeOxide; **Rename** (pencil) and **Delete** (bin) packs that belong to TypeOxide |
| | **Import…** a Mechvibes `.zip` or a single `.ogg`/`.mp3`/`.wav`/`.flac` sound (every key plays it) |
| | **Import folder…** an extracted Mechvibes pack; **Open folder** shows where imports live |
| **Sound** | Volume (default 50%), sound length (Original, or cut to 20–300 ms), key release sounds (default on), fill in missing release sounds (default on). Sliders snap to their default, which is marked with a faint tick; a ↺ reset icon appears when they're elsewhere |
| **Behaviour** | Start at login (default on), mute while a microphone is in use (default on), mute shortcut (default on, `Ctrl+Alt+M`, click it to record a new one) |
| **Appearance** | Theme: System (follows your desktop's light/dark setting), Light, Dark |
| **Reset all settings…** | At the end of the page: back to the initial settings (built-in sound, 50% volume, …), after a confirmation. Imported packs and their names are kept |
| **Uninstall…** | At the end of the page: remove TypeOxide, optionally with all data (see [Uninstall](#uninstall)) |

Changes apply instantly and you hear a preview click; the status line at the bottom of
the window reports each one ("Loaded sound pack …", "Volume set to 60%", "Renamed …",
"Imported …", errors in red). Imports are checked before they're added, so a broken
pack is reported instead of half-installed. The footer also shows the license, a link
to the project on GitHub and the version, and a **Love TypeOxide? Buy me a coffee**
button that opens the PayPal donation page in your browser.

Each pack shows where it comes from ("Synthesized, built in", "Imported to
TypeOxide", "Discovered from Mechvibes"). Packs discovered in the Mechvibes app's
folders are never modified, so they only have **Import**. Import copies the pack into
TypeOxide's own folder; TypeOxide's own packs take priority, so the copy replaces the
Mechvibes entry (same selection) and can then be renamed and deleted. Renaming only
changes the name shown in TypeOxide. Deleting the copy removes it from TypeOxide
completely, custom name included, and the Mechvibes original comes back under its own
name, with its Import button.

**Key release sounds** (on by default): also play a sound when a key comes back up.
The built-in sound has one for every key: a light upstroke tick followed by the
spring and stabiliser rattle (longer on Space, Enter, Backspace and Shift). Holding a
key down (auto-repeat) makes no extra sound; the release plays once, when you let go.

Many packs have no release sounds, or only a few. The Key release row tells you
(e.g. *"Gravastar V60 Pro/Lubed has no release sounds"*), and **Fill in missing release
sounds** (on by default) uses TypeOxide's own release sound for those keys, so every
key makes a sound when it comes back up. Turn it off to hear only what the pack recorded. Mechvibes packs only have them if
they were recorded with one: the official Mechvibes packs (e.g. Cherry MX Blue) do, on
every key; many community packs have none or only a few (e.g. numpad keys only), and
those keys stay silent on release.

The window has its own title bar: drag the header to move it, double-click to maximize,
drag the edges to resize. There's no minimize button: **close** simply returns to the
tray (TypeOxide keeps running), and clicking the tray icon again, or launching
TypeOxide from the app menu, brings the window back to the front.

## Tray Menu

| Action | Effect |
|---|---|
| Left click on icon | Open the settings window |
| Scroll over icon | Volume ±5% |
| **Settings…** | Open the settings window |
| **Sounds enabled** | Mute / unmute (shows *paused: mic in use* while a microphone is recording) |
| **Sound pack ▸** | Pick a pack |
| **Volume ▸** | 10% – 100% |
| **Quit** | Exit |

The icon is a rust-orange keycap; while sounds are off (or paused for the microphone) it turns graphite with a small red speaker badge.

## Soundpacks

### Installing a downloaded pack

1. Download a keyboard pack from [mechvibes.com](https://mechvibes.com) (or anywhere).
2. Settings → **Import…** and choose the `.zip` (or **Import folder…** for an extracted pack).
3. It's checked, copied to `~/.local/share/typeoxide/soundpacks/` and selected.

You can also drop packs into that folder yourself; they appear the next time the settings
window is opened (and in the tray menu after the next settings change).

To test a download first:

```bash
typeoxide --check ~/Downloads/some-pack.zip
```

### Where packs are found

Searched in this order (the first pack with a given name wins):

1. Folders listed in `soundpack_dirs` in the config
2. `~/.local/share/typeoxide/soundpacks`
3. `~/.local/share/mechvibes/soundpacks/keyboard` (Mechvibes 3)
4. `~/mechvibes_custom` (Mechvibes 2)

### Supported formats

| Format | Recognised by | Notes |
|---|---|---|
| Mechvibes v2, single file | `definitions` + `audio_file` | `[start, end]` ms slices; 2nd slice = release sound |
| Mechvibes v2, multi file | `definition_method: "multi"` | per-key `audio_file`; no timing = whole file |
| Mechvibes v1, single file | `defines` + `sound` | numeric key codes, `[start, length]` slices |
| Mechvibes v1, multi file | `key_define_type: "multi"` | one file per key; `null` entries skipped |

Also handled:
- Release sounds written as zero-padded v1 codes (`"030"`).
- `defs` as another name for `definitions`.
- `config_version` written as a number or a string.
- A UTF-8 BOM at the start of `config.json`.
- Windows-style and `#/` file paths.
- Audio file names in any letter case.
- Packs nested one folder deep.
- `__MACOSX` folders in zips.

Audio may be OGG, MP3, WAV or FLAC. The pack's `random_pitch` option is honoured;
`recommended_volume` is ignored.

Keys a pack doesn't define still click: right-hand modifiers use the left-hand sound,
numpad digits use the digit row, then the pack's generic `key` sound, then a
consistent pick from the pack's other keys.

Mouse soundpacks are skipped (TypeOxide plays keyboard sounds only).

## Configuration

Settings live in `~/.config/typeoxide/config.toml`, created on first run. The settings
window covers everything; edits made by hand apply as soon as the file is saved.

```toml
enabled = true
soundpack = "default"
volume = 50
max_duration_ms = 0
keyup_sounds = true
fill_release_sounds = true
autostart = true
mute_on_mic = true
mute_hotkey = true
theme = "system"
soundpack_dirs = []

[pack_names]
```

See **[CONFIG.md](CONFIG.md)** for every option, and `typeoxide.toml.example` for a
commented template.

## Command Line

```
typeoxide [OPTIONS]

    (no options)       Start in the background with the tray icon; if already
                       running, open the settings window
    --settings         Open the settings window
    --no-tray          Run without a tray icon (headless)
    --list             List available soundpacks (* = active) and where they are
    --check <path>     Load a soundpack folder or .zip and report what was found
    --autostart on|off Enable/disable start at login, then exit
    --uninstall [-y] [--all]
                       Remove TypeOxide and everything it created; imported packs
                       are kept unless --all is given
    --config-path      Print the config file location
    -h, --help         Show help
```

Logging uses `RUST_LOG`, e.g. `RUST_LOG=typeoxide=debug typeoxide`.

## Start at Login

By default TypeOxide writes `~/.config/autostart/typeoxide.desktop`, which every major
desktop runs at login inside your graphical session (so it gets the tray and your audio).
The entry always points at the binary you last ran. Toggle it from the tray,
`typeoxide --autostart on|off`, or `autostart` in the config.

**Start at login** uses that desktop entry, not systemd; turning it off deletes it. If
you prefer systemd, install the user unit in `contrib/typeoxide.service`: from then on
the switch enables and disables that unit instead (and the desktop entry isn't used), so
it starts exactly one way and "off" means off.

## Uninstall

Settings window → **Uninstall…**, or:

```bash
typeoxide --uninstall        # asks first; add -y to skip the question
typeoxide --uninstall --all  # also delete your imported sound packs
```

This stops TypeOxide and removes:

| What | Where |
|---|---|
| Settings | `~/.config/typeoxide/` |
| Start-at-login entry | `~/.config/autostart/typeoxide.desktop` |
| App menu entry | `~/.local/share/applications/typeoxide.desktop` |
| systemd unit (if you installed it) | `~/.config/systemd/user/typeoxide.service` |
| Lock files | `$XDG_RUNTIME_DIR/typeoxide*.lock` |
| The program | via `cargo uninstall` for `~/.cargo/bin/typeoxide`, otherwise the file itself |

If you installed the `.deb` or `.rpm`, uninstall removes everything above except the
program, and tells you to finish with `sudo apt remove typeoxide` (or `dnf` / `zypper`).
Removing the package alone doesn't touch your home folder, so run **Uninstall…** first
for a clean removal.

Soundpacks you **imported** (`~/.local/share/typeoxide/soundpacks/`) are kept unless you
tick **Also delete all data** in the uninstall dialog (off by default) or pass `--all`.
If you never imported any, that folder is removed too and nothing is left behind. Shared folders such as
`~/.config/autostart` are only removed if TypeOxide was the last thing in them. Packs in
the Mechvibes app's folders are never touched. A development build in a `target/` folder
is not deleted (run `cargo clean`).

## Resource Use

Measured on Ubuntu (GNOME, Wayland, PipeWire):

| State | Memory | CPU |
|---|---|---|
| Background, not typing | ~11 MB | 0% (no timers; audio device closed) |
| Background, typing | ~11 MB | <1% while the audio device is open |
| Settings window open | +85 MB (graphics driver), only while open | 0% when idle |

How it stays light:
- Keyboards are read with blocking reads; hot-plug, config changes and the main loop are
  all event-driven (inotify / channels), so idle threads sleep.
- The audio device opens on the first key press (~25 ms) and closes after 15 s of quiet,
  letting the sound card and PipeWire power down.
- The only periodic check is the microphone status: one small file read every 2 s, and
  only while *mute while a microphone is in use* is on.
- The settings window is a separate process that exits when closed and only redraws on input.

## Troubleshooting

### No sound when typing

**Problem**: The tray icon is there but typing is silent.

**Solution**:
1. Check that keyboards were found:
   ```bash
   typeoxide --no-tray      # quit the tray instance first
   # expect: "listening on /dev/input/eventN (… keyboard)"
   ```
2. If it warns `no readable keyboards found`, join the `input` group and log out and back in:
   ```bash
   sudo usermod -aG input $USER
   groups | grep input
   ```
3. Check *Sounds enabled* is ticked and the volume isn't 0.

### No tray icon

**Problem**: Sounds play but there's no icon.

**Solution**:
- GNOME: enable the *AppIndicator and KStatusNotifierItem Support* extension.
- Other desktops: make sure the panel has a system tray / status notifier applet.
- TypeOxide keeps running and the icon appears as soon as a tray host starts.

### A soundpack doesn't show up or won't load

**Problem**: A downloaded pack is missing from the menu, or falls back to the default sound.

**Solution**:
```bash
typeoxide --check /path/to/pack-or-zip    # explains what's wrong
typeoxide --list                          # shows every pack found and the folders searched
```
- Mouse packs are skipped on purpose.
- Packs added by hand appear when the settings window is next opened.

### Sounds don't pause during a call

- *Mute while a microphone is in use* must be on (it is by default).
- Built-in and USB microphones are detected. **Bluetooth headset microphones are not**
  (they don't go through ALSA); use Ctrl+Alt+M instead.
- Sounds resume a few seconds after recording stops (PipeWire keeps the microphone open
  for ~5 s afterwards).

### Mute shortcut

`Ctrl+Alt+M` by default; click it in Settings → Behaviour and press a new combination
(Ctrl or Alt plus a letter, number or F-key; Esc cancels). It's read from the keyboard
directly, so it works on Wayland without any desktop configuration. It is not
exclusive: the focused app also receives the key press, so pick something unused.

### "typeoxide is already running"

Only shown with `--no-tray`. Plain `typeoxide` opens the settings window instead. To
stop the running instance, use **Quit** in the tray menu, or `pkill -x typeoxide`.

### Build fails with `alsa` / `pkg-config` errors

Install the ALSA development package for your distribution (see
[Prerequisites](#prerequisites)).

## Development

```bash
cargo test                      # unit tests (pack formats, import/delete, uninstall, config, audio, mic, key maps)
cargo clippy --all-targets
cargo build --release           # target/release/typeoxide (fully optimized; the final link takes ~1-2 min on one core)
cargo install --path . --profile quick   # optimized install for development; rebuilds in seconds
cargo test write_preview -- --ignored   # renders the built-in sound to target/typeoxide-default-preview.wav
```

### Packages

```bash
cargo install --locked cargo-deb cargo-generate-rpm
cargo build --release
cargo deb --no-build            # target/debian/typeoxide_<version>-1_<arch>.deb
cargo generate-rpm              # target/generate-rpm/typeoxide-<version>-1.<arch>.rpm
```

Package metadata lives in `Cargo.toml` (`[package.metadata.deb]`,
`[package.metadata.generate-rpm]`); the system menu entry is `packaging/typeoxide.desktop`.

### Releasing

1. Bump `version` in `Cargo.toml` and add a `## [x.y.z] - YYYY-MM-DD` section to
   `CHANGELOG.md`.
2. Commit, then tag and push:
   ```bash
   git tag v1.0.0
   git push origin v1.0.0
   ```
3. GitHub Actions (`.github/workflows/release.yml`) checks that the tag matches
   `Cargo.toml` and has a CHANGELOG section, runs the tests, builds x86_64 and arm64
   binaries, tarballs, `.deb` and `.rpm` packages, and publishes a GitHub Release with
   that CHANGELOG section as the notes and `SHA256SUMS`. Tags with a suffix
   (e.g. `v1.1.0-rc1`) are marked as pre-releases.

`.github/workflows/ci.yml` runs clippy and the tests on every push to `main` and on pull requests.

Source layout:

| Path | Purpose |
|---|---|
| `src/main.rs` | CLI, single-instance lock, daemon event loop |
| `src/shortcut.rs` | Mute shortcut parsing and matching |
| `src/app.rs` | Daemon state shared by tray, hotkey, mic and config watcher |
| `src/settings.rs` | Settings window (egui), runs as a separate process |
| `src/tray.rs` | Tray icon and menu (StatusNotifierItem) |
| `src/audio.rs` | On-demand audio output, clips, volume, duration cap |
| `src/input.rs` | evdev keyboard capture, inotify hot-plug, Ctrl+Alt+M |
| `src/mic.rs` | Microphone-in-use detection |
| `src/events.rs` | Event channel and config file watcher |
| `src/paths.rs` | Every file TypeOxide creates (used by uninstall) |
| `src/uninstall.rs` | Uninstall |
| `src/keymap.rs` | Linux key codes → web key names |
| `src/soundpack/spec.rs` | All Mechvibes config formats → one normalised spec |
| `src/soundpack/iohook.rs` | Mechvibes v1 numeric key codes |
| `src/soundpack/source.rs` | Pack folders / zips, file lookup, discovery |
| `src/soundpack/mod.rs` | Decoding and key → sound lookup |
| `src/soundpack/manage.rs` | Import / delete |
| `src/soundpack/synth.rs` | The synthesized built-in sound |
| `packaging/` | Desktop entry for .deb / .rpm packages |
| `.github/workflows/` | CI and release automation |
| `src/config.rs` | `config.toml` |
| `src/autostart.rs` | XDG autostart entry |

## License

MIT License

Copyright (c) 2026 Rufus Shrestha

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

The built-in sound is synthesized by TypeOxide's own code (`src/soundpack/synth.rs`) and
is covered by the same license. Soundpacks you import keep their authors' licenses.

## Contributing

Contributions are welcome! Please open an issue or submit a pull request.

## Credits

**Authors:** Rufus Shrestha

**Acknowledgments:**
- The Rust community for amazing tools and libraries (rodio, evdev, ksni, egui, rfd, zip)
