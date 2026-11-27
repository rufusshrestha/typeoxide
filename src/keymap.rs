//! Map Linux evdev key codes to web `KeyboardEvent.code` names used by Mechvibes packs.

use evdev::KeyCode as K;

pub fn web_code(k: K) -> Option<&'static str> {
    Some(match k {
        K::KEY_ESC => "Escape",
        K::KEY_1 => "Digit1",
        K::KEY_2 => "Digit2",
        K::KEY_3 => "Digit3",
        K::KEY_4 => "Digit4",
        K::KEY_5 => "Digit5",
        K::KEY_6 => "Digit6",
        K::KEY_7 => "Digit7",
        K::KEY_8 => "Digit8",
        K::KEY_9 => "Digit9",
        K::KEY_0 => "Digit0",
        K::KEY_MINUS => "Minus",
        K::KEY_EQUAL => "Equal",
        K::KEY_BACKSPACE => "Backspace",
        K::KEY_TAB => "Tab",
        K::KEY_Q => "KeyQ",
        K::KEY_W => "KeyW",
        K::KEY_E => "KeyE",
        K::KEY_R => "KeyR",
        K::KEY_T => "KeyT",
        K::KEY_Y => "KeyY",
        K::KEY_U => "KeyU",
        K::KEY_I => "KeyI",
        K::KEY_O => "KeyO",
        K::KEY_P => "KeyP",
        K::KEY_LEFTBRACE => "BracketLeft",
        K::KEY_RIGHTBRACE => "BracketRight",
        K::KEY_ENTER => "Enter",
        K::KEY_LEFTCTRL => "ControlLeft",
        K::KEY_A => "KeyA",
        K::KEY_S => "KeyS",
        K::KEY_D => "KeyD",
        K::KEY_F => "KeyF",
        K::KEY_G => "KeyG",
        K::KEY_H => "KeyH",
        K::KEY_J => "KeyJ",
        K::KEY_K => "KeyK",
        K::KEY_L => "KeyL",
        K::KEY_SEMICOLON => "Semicolon",
        K::KEY_APOSTROPHE => "Quote",
        K::KEY_GRAVE => "Backquote",
        K::KEY_LEFTSHIFT => "ShiftLeft",
        K::KEY_BACKSLASH => "Backslash",
        K::KEY_Z => "KeyZ",
        K::KEY_X => "KeyX",
        K::KEY_C => "KeyC",
        K::KEY_V => "KeyV",
        K::KEY_B => "KeyB",
        K::KEY_N => "KeyN",
        K::KEY_M => "KeyM",
        K::KEY_COMMA => "Comma",
        K::KEY_DOT => "Period",
        K::KEY_SLASH => "Slash",
        K::KEY_RIGHTSHIFT => "ShiftRight",
        K::KEY_KPASTERISK => "NumpadMultiply",
        K::KEY_LEFTALT => "AltLeft",
        K::KEY_SPACE => "Space",
        K::KEY_CAPSLOCK => "CapsLock",
        K::KEY_F1 => "F1",
        K::KEY_F2 => "F2",
        K::KEY_F3 => "F3",
        K::KEY_F4 => "F4",
        K::KEY_F5 => "F5",
        K::KEY_F6 => "F6",
        K::KEY_F7 => "F7",
        K::KEY_F8 => "F8",
        K::KEY_F9 => "F9",
        K::KEY_F10 => "F10",
        K::KEY_F11 => "F11",
        K::KEY_F12 => "F12",
        K::KEY_NUMLOCK => "NumLock",
        K::KEY_SCROLLLOCK => "ScrollLock",
        K::KEY_KP7 => "Numpad7",
        K::KEY_KP8 => "Numpad8",
        K::KEY_KP9 => "Numpad9",
        K::KEY_KPMINUS => "NumpadSubtract",
        K::KEY_KP4 => "Numpad4",
        K::KEY_KP5 => "Numpad5",
        K::KEY_KP6 => "Numpad6",
        K::KEY_KPPLUS => "NumpadAdd",
        K::KEY_KP1 => "Numpad1",
        K::KEY_KP2 => "Numpad2",
        K::KEY_KP3 => "Numpad3",
        K::KEY_KP0 => "Numpad0",
        K::KEY_KPDOT => "NumpadDecimal",
        K::KEY_102ND => "IntlBackslash",
        K::KEY_KPENTER => "NumpadEnter",
        K::KEY_RIGHTCTRL => "ControlRight",
        K::KEY_KPSLASH => "NumpadDivide",
        K::KEY_SYSRQ => "PrintScreen",
        K::KEY_RIGHTALT => "AltRight",
        K::KEY_HOME => "Home",
        K::KEY_UP => "ArrowUp",
        K::KEY_PAGEUP => "PageUp",
        K::KEY_LEFT => "ArrowLeft",
        K::KEY_RIGHT => "ArrowRight",
        K::KEY_END => "End",
        K::KEY_DOWN => "ArrowDown",
        K::KEY_PAGEDOWN => "PageDown",
        K::KEY_INSERT => "Insert",
        K::KEY_DELETE => "Delete",
        K::KEY_PAUSE => "Pause",
        K::KEY_LEFTMETA => "MetaLeft",
        K::KEY_RIGHTMETA => "MetaRight",
        K::KEY_COMPOSE => "ContextMenu",
        K::KEY_KPEQUAL => "NumpadEqual",
        K::KEY_KPCOMMA => "NumpadComma",
        K::KEY_YEN => "IntlYen",
        K::KEY_RO => "IntlRo",
        K::KEY_HENKAN => "Convert",
        K::KEY_MUHENKAN => "NonConvert",
        K::KEY_KATAKANAHIRAGANA => "KanaMode",
        K::KEY_HANGEUL => "Lang1",
        K::KEY_HANJA => "Lang2",
        K::KEY_F13 => "F13",
        K::KEY_F14 => "F14",
        K::KEY_F15 => "F15",
        K::KEY_F16 => "F16",
        K::KEY_F17 => "F17",
        K::KEY_F18 => "F18",
        K::KEY_F19 => "F19",
        K::KEY_F20 => "F20",
        K::KEY_F21 => "F21",
        K::KEY_F22 => "F22",
        K::KEY_F23 => "F23",
        K::KEY_F24 => "F24",
        K::KEY_MUTE => "AudioVolumeMute",
        K::KEY_VOLUMEDOWN => "AudioVolumeDown",
        K::KEY_VOLUMEUP => "AudioVolumeUp",
        K::KEY_PLAYPAUSE => "MediaPlayPause",
        K::KEY_STOPCD => "MediaStop",
        K::KEY_NEXTSONG => "MediaTrackNext",
        K::KEY_PREVIOUSSONG => "MediaTrackPrevious",
        // Mouse buttons and everything else: no sound.
        _ => return None,
    })
}

/// Every key name this module can produce.
pub fn all_names() -> impl Iterator<Item = &'static str> {
    (0..=0x2ffu16).filter_map(|c| web_code(K::new(c)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn all_names() -> HashSet<&'static str> {
        super::all_names().collect()
    }

    #[test]
    fn names_are_unique_per_key() {
        let mut seen = HashSet::new();
        for c in 0..=0x2ffu16 {
            if let Some(n) = web_code(K::new(c)) {
                assert!(seen.insert(n), "{n} mapped twice");
            }
        }
    }

    #[test]
    fn base_keys_match_mechvibes_v1_codes() {
        // Linux key codes 1..=83 equal the iohook codes Mechvibes v1 packs use.
        for code in 1..=83u16 {
            assert_eq!(
                web_code(K::new(code)),
                crate::soundpack::spec::v1_key_name(code as u32),
                "code {code}"
            );
        }
    }

    #[test]
    fn every_key_a_pack_can_define_is_reachable() {
        let names = all_names();
        for key in [
            "Escape", "Backquote", "Digit1", "Minus", "Equal", "Backspace", "Tab", "KeyQ",
            "BracketLeft", "BracketRight", "Backslash", "CapsLock", "Semicolon", "Quote", "Enter",
            "ShiftLeft", "ShiftRight", "Comma", "Period", "Slash", "ControlLeft", "ControlRight",
            "MetaLeft", "MetaRight", "AltLeft", "AltRight", "Space", "ContextMenu", "F1", "F12",
            "F13", "F24", "PrintScreen", "ScrollLock", "Pause", "Insert", "Delete", "Home", "End",
            "PageUp", "PageDown", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "NumLock",
            "NumpadDivide", "NumpadMultiply", "NumpadSubtract", "NumpadAdd", "NumpadEnter",
            "NumpadDecimal", "NumpadEqual", "Numpad0", "Numpad9", "IntlBackslash",
        ] {
            assert!(names.contains(key), "{key} is not produced by any Linux key");
        }
    }

    #[test]
    fn mouse_buttons_are_silent() {
        assert_eq!(web_code(K::BTN_LEFT), None);
        assert_eq!(web_code(K::BTN_RIGHT), None);
    }
}
