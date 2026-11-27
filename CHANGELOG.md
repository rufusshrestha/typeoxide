# Changelog

All notable changes to the TypeOxide project.

**Author:** Rufus Shrestha
**License:** MIT

## [1.0.0] - 2026-11-28

First release of TypeOxide: mechanical keyboard sounds for Linux.

### Added

#### Sounds
- Key presses captured from `/dev/input` (evdev), so it works on X11 and Wayland alike;
  keyboards plugged in later are picked up automatically (inotify, no polling).
- Built-in default sound, synthesized in code (no third-party audio is shipped): a
  creamy, lubed mechanical keyboard modelled band by band (23 one-third-octave bands,
  each with its own level, onset and decay, plus the pre-travel scrape), calibrated against measurements of a real keyboard, plus lighter, higher
  release sounds. Twelve variants for
  regular keys, each fitted to a different group of real keys, with subtle pitch
  differences; a warm tone; and a deep, resonant thunk for Enter, Space, Backspace
  and Shift. Press sounds are a single hit; the rattle is part of the release, so it's
  heard when a key comes back up, never while it's held.
- Default volume 50%; volume is linear (50% = half amplitude).
- Sound length limit (Original, or cut to 20–300 ms with a short fade-out).
- Key release sounds (on by default, can be switched off): the built-in sound has a light
  upstroke tick followed by the spring/stabiliser rattle for every key (longer on large
  keys); Mechvibes packs play theirs where the pack includes one. Holding a key makes no
  extra sound; the release plays once, when the key is let go.
- Fill in missing release sounds (on by default): keys a pack has no release sound for
  get TypeOxide's own. The settings window shows how many of the selected pack's keys
  have release sounds.
- Keys a pack doesn't define fall back to the left-hand modifier, the digit row, the
  pack's generic `key` sound, or a consistent pick from its other keys.

#### Mechvibes soundpacks, as downloaded
- v2 single-file packs (`definitions`, `[start, end]` slices, release sound as 2nd slice)
- v2 multi-file packs (per-key `audio_file`; whole file when no timing)
- v1 single-file packs (`defines` by numeric key code, `[start, length]` slices)
- v1 multi-file packs (one file per key)
- Zero-padded v1 codes as release sounds, Num-Lock-off codes, `defs` alias, numeric
  `config_version`, UTF-8 BOM, `#/` and `\` paths, case-insensitive file names
- Packs as folders, folders nested one level (as many zips extract), or `.zip` files
- OGG, MP3, WAV and FLAC audio; the pack's `random_pitch` option (`recommended_volume` is ignored)
- Packs found in `~/.local/share/typeoxide/soundpacks`, Mechvibes 3
  (`~/.local/share/mechvibes/soundpacks/keyboard`), Mechvibes 2 (`~/mechvibes_custom`)
  and any folders listed in `soundpack_dirs`. Mouse packs are skipped.

#### Settings window
- Opened by clicking the tray icon, launching TypeOxide from the app menu, or
  `typeoxide --settings`.
- Sound pack list: select, **Import** (Mechvibes `.zip`, pack folder, or a single
  `.ogg`/`.mp3`/`.wav`/`.flac` sound that every key plays), **Rename**, **Delete**
  (imported packs only; Mechvibes app packs are never modified). Imports are validated
  before they're added.
- Each pack shows its origin ("Discovered from Mechvibes", "Imported to TypeOxide",
  "Synthesized, built in"); Mechvibes packs can be imported into TypeOxide with one
  click, replacing the read-only original in the list until the copy is deleted.
- Icon buttons (with labels on hover and for screen readers): Import on Mechvibes
  packs; Rename and Delete on packs imported into TypeOxide. Deleting removes the pack
  from TypeOxide completely, custom name included.
- Volume, sound length, key release sounds, start at login, mute while a microphone is
  in use, mute shortcut, System / Light / Dark theme, Reset all settings (with
  confirmation; imported packs and their names are kept), Uninstall. Sliders snap to their
  default (marked with a faint tick) and show a reset icon when moved away.
- Card-based design with switches, origin labels and a rust-orange accent, in light
  and dark. Its own title bar (drag to move, double-click to maximize, resizable
  edges) with just maximize and close: closing returns to the tray.
- A status line at the bottom of the window reports every action (pack loaded, renamed,
  imported, deleted, volume, switches, shortcut, theme; errors in red); the footer
  shows the copyright, MIT license, a GitHub link and the version.
- Clicking the tray icon (or launching TypeOxide from the app menu) while the window
  is open brings it to the front, including on Wayland.
- "Love TypeOxide? Buy me a coffee" button in the footer, opening the PayPal donation
  page in your browser.
- Runs as its own process: it only redraws on input and frees its memory when closed.

#### Desktop integration
- TypeOxide icon (a rust-orange keycap) for the tray, the settings window and the app
  menu; while muted or paused the tray icon turns graphite with a red speaker badge.
- Tray icon (StatusNotifierItem): click for settings, scroll for volume; menu with
  Settings, mute, sound pack, volume and quit. Waits for the tray host if the panel
  starts later.
- Start at login, on by default (`~/.config/autostart/typeoxide.desktop`, always pointing
  at the binary you last ran). Optional systemd user unit in `contrib/typeoxide.service`;
  when installed, the Start at login switch enables/disables it instead.
- App menu entry, so TypeOxide can be opened on desktops without a tray.
- Running `typeoxide` while it's already running opens the settings window.
- Mute while a microphone is in use, on by default: sounds pause during calls and
  recordings (built-in and USB microphones).
- Mute shortcut, `Ctrl+Alt+M` by default and remappable in Settings (click, press the
  new keys), works from anywhere including Wayland.

#### Efficiency
- No polling loops: keyboards, hot-plug, config changes and the main loop are all
  event-driven; the microphone check is one small file read every 2 s, only when enabled.
- The audio device opens on the first key press and closes after 15 s of quiet, so an
  idle TypeOxide uses 0% CPU and lets the sound card power down. ~11 MB of memory.
- Single-instance lock so sounds never play twice.

#### Configuration
- `~/.config/typeoxide/config.toml` with `enabled`, `soundpack`, `volume`,
  `max_duration_ms`, `keyup_sounds`, `fill_release_sounds`, `autostart`, `mute_on_mic`, `mute_hotkey`, `theme`,
  `mute_shortcut`, `soundpack_dirs` and `[pack_names]`; every key optional, unknown keys ignored.
- Edits to the file apply as soon as it is saved.

#### Uninstall
- Settings window or `typeoxide --uninstall`: stops TypeOxide and removes its settings,
  autostart and app menu entries, optional systemd unit, lock files and the binary
  (via `cargo uninstall` for cargo installs).
- Soundpacks the user imported are kept unless "Also delete all data" is ticked (off by
  default) or `--all` is passed; with none imported, nothing is left behind.

#### Packages and releases
- Pushing a `v*` tag builds and publishes a GitHub Release automatically: x86_64 and
  arm64 executables, `.tar.gz` archives, `.deb` (Debian / Ubuntu) and `.rpm`
  (Fedora / RHEL / openSUSE) packages, `SHA256SUMS`, and this changelog's section as the
  release notes.
- Packages install `/usr/bin/typeoxide` and a system app menu entry; in-app uninstall
  points to the package manager for removing the program itself.
- CI runs clippy and the tests on every push and pull request.

#### Command line
- `--settings`, `--no-tray`, `--list`, `--check <path>`, `--autostart on|off`,
  `--uninstall [-y] [--all]`, `--config-path`.

#### Quality
- Unit tests for every pack format, import/delete, folder/zip discovery, config parsing,
  audio clips, mic detection, the mute shortcut, autostart entries, uninstall, and the
  Linux / Mechvibes key code tables.
- Documentation: README.md (with screenshots, tray icon states, a short demo video and a
  donation link), CONFIG.md, CHANGELOG.md, LICENSE.md, `typeoxide.toml.example`.
