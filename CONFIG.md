# Configuration Guide

**Author:** Rufus Shrestha
**License:** MIT

## Overview

TypeOxide keeps its settings in one TOML file. You rarely need to edit it: every option
is in the settings window (click the tray icon), and changes are written to the file
straight away. Edits made by hand are picked up the moment the file is saved.

## Config File Location

**`~/.config/typeoxide/config.toml`** (or `$XDG_CONFIG_HOME/typeoxide/config.toml`)

- Created with the defaults on first run.
- Print the exact path with `typeoxide --config-path`.
- Removed by `typeoxide --uninstall`.

## Setting Up Config File

Nothing to do: run `typeoxide` once. To start from the commented template instead:

```bash
mkdir -p ~/.config/typeoxide
cp typeoxide.toml.example ~/.config/typeoxide/config.toml
```

Changes apply as soon as you save the file; no restart needed.

## Config File Format

Every option is optional; anything missing takes its default.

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
mute_shortcut = "Ctrl+Alt+M"
theme = "system"
soundpack_dirs = []

[pack_names]
```

## Options

| Option | Type | Default | Settings window | Description |
|---|---|---|---|---|
| `enabled` | bool | `true` | Sounds on / Muted, Ctrl+Alt+M | Play sounds at all |
| `soundpack` | string | `"default"` | Sound pack | Which pack to play (see below) |
| `volume` | 0–100 | `50` | Volume | Volume in percent; values above 100 are treated as 100 |
| `max_duration_ms` | integer | `0` | Sound length | Cut each key sound to this many ms (with a short fade). `0` = original length |
| `keyup_sounds` | bool | `true` | Key release sounds | Also play a sound when a key is released (the built-in sound and packs that include release sounds) |
| `fill_release_sounds` | bool | `true` | Fill in missing release sounds | For keys the pack has no release sound for, play TypeOxide's own (only while `keyup_sounds` is on) |
| `autostart` | bool | `true` | Start at login | Create / remove the XDG autostart entry |
| `mute_on_mic` | bool | `true` | Mute while a microphone is in use | Pause sounds while any app records from a microphone |
| `mute_hotkey` | bool | `true` | Mute shortcut | Enable the global mute shortcut |
| `mute_shortcut` | string | `"Ctrl+Alt+M"` | Shortcut (click to record) | The shortcut; see below |
| `theme` | `"system"`, `"light"`, `"dark"` | `"system"` | Theme | Settings window colours; `system` follows the desktop's light/dark preference |
| `soundpack_dirs` | list of paths | `[]` | — | Extra folders to search for packs, before the standard ones |
| `[pack_names]` | table | empty | Rename | Display names for imported packs, by pack id |

### `soundpack`

| Value | Meaning |
|---|---|
| `"default"` | The sound built into TypeOxide |
| `"mv-7b6a156a19a249d9b8002ab918649c2d"` | A pack's folder name in one of the soundpack folders |
| `"cherry-blue"` | A pack zip `cherry-blue.zip` in one of the soundpack folders |
| `"/home/you/packs/my-pack"` | An absolute path to a pack folder or `.zip` |

`typeoxide --list` shows every available id. If the chosen pack can't be loaded,
TypeOxide logs why and plays the built-in sound.

### `volume`

The volume is linear (50% is half amplitude, −6 dB). A pack's `recommended_volume`
(in its `config.json`) is not applied.

### `mute_on_mic`

Reads the kernel's microphone status (`/proc/asound/.../status`) every 2 seconds, only
while this option is on. Works with PipeWire, PulseAudio and ALSA for built-in and USB
microphones; Bluetooth headset microphones aren't detected. Sounds resume a few seconds
after recording ends.

### `mute_hotkey` and `mute_shortcut`

The shortcut toggles `enabled`. Write it as modifiers plus one key, joined with `+`:
`Ctrl`, `Alt`, `Shift`, `Super` and a key `A`–`Z`, `0`–`9`, `F1`–`F24`, `Space`, `Enter`,
`Tab`, `Backspace`, `Insert`, `Delete`, `Home`, `End`, `PageUp`, `PageDown`, `Up`, `Down`,
`Left`, `Right`, `Comma`, `Period`, `Minus`, `Equals`, `Semicolon`, `Quote`, `Slash`,
`Backslash`, `OpenBracket`, `CloseBracket`, `Backtick`. Ctrl, Alt or Super is required.
An invalid value falls back to `Ctrl+Alt+M`. Either side's modifier keys work.

```toml
mute_shortcut = "Ctrl+Shift+F9"
```

It is read straight from the keyboard, so it works on Wayland and X11 without desktop
configuration, and the focused app still receives the key press.

### `[pack_names]`

Written by **Rename** in the settings window, which is available for packs imported
into TypeOxide. Deleting a pack removes its entry; removing an entry by hand restores
the pack's own name. Names for packs that aren't imported are ignored.

```toml
[pack_names]
"mv-7b6a156a19a249d9b8002ab918649c2d" = "Creamy (office)"
```

### `max_duration_ms`

Useful for packs with long, ringing samples, or for very fast typing. A sound shorter
than the limit plays unchanged.

### `soundpack_dirs`

Folders are searched in this order; when two folders contain a pack with the same
name, the first one wins:

1. Each entry of `soundpack_dirs`, in order
2. `~/.local/share/typeoxide/soundpacks` (where **Import** puts packs; kept on uninstall)
3. `~/.local/share/mechvibes/soundpacks/keyboard` (Mechvibes 3)
4. `~/mechvibes_custom` (Mechvibes 2)

Missing folders are skipped silently.

```toml
soundpack_dirs = ["/home/you/Music/keyboard-packs", "/mnt/shared/mechvibes"]
```

## Valid Examples

```toml
# Quiet, short clicks, no release sounds, dark settings window
theme = "dark"
volume = 20
max_duration_ms = 60
keyup_sounds = true
```

```toml
# A Mechvibes 3 pack, and don't start at login
soundpack = "mv-d8b489290b1a49a99a01d90ce35e737c"
autostart = false
```

```toml
# A downloaded zip kept outside the standard folders
soundpack = "/home/you/Downloads/holy-pandas.zip"
```

## Invalid Examples

If the file exists but is invalid, TypeOxide exits with an error naming the file and
the problem, rather than silently using defaults.

```toml
# ❌ Wrong type
volume = "loud"

# ❌ Negative number
volume = -5

# ❌ Not TOML (YAML-style)
volume: 80
```

Unknown keys are ignored, so a config from a newer or older version still loads.

## Start at Login

`autostart = true` writes `~/.config/autostart/typeoxide.desktop`, honoured by GNOME,
KDE, XFCE, Cinnamon, MATE, LXQt and others. The entry is rewritten on every start so it
always points at the binary you're running. `autostart = false` removes it.

If you installed the optional systemd user unit (`~/.config/systemd/user/typeoxide.service`),
`autostart` enables or disables that unit instead and no desktop entry is written.

From the command line:

```bash
typeoxide --autostart on
typeoxide --autostart off
```

## Verifying Configuration

```bash
typeoxide --config-path             # where the file is
cat "$(typeoxide --config-path)"    # what's in it
typeoxide --list                    # packs found, active one marked *, folders searched
typeoxide --check /path/to/pack     # test a pack folder or zip
```

## Environment Variables

| Variable | Effect |
|---|---|
| `XDG_CONFIG_HOME` | Base folder for `typeoxide/config.toml` and `autostart/` (default `~/.config`) |
| `XDG_DATA_HOME` | Base folder for soundpack folders (default `~/.local/share`) |
| `RUST_LOG` | Log level, e.g. `RUST_LOG=typeoxide=debug` |
