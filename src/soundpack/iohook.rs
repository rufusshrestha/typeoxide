//! Mechvibes v1 packs key their sounds by iohook virtual key codes. This maps them
//! to web `KeyboardEvent.code` names, following the table in Mechvibes' own v1→v2
//! converter (`src/utils/config_converter.rs` in the Mechvibes repository).

/// Parse a v1 `defines` key. A zero-padded multi-digit code (`"030"`) is the
/// *release* sound of that key; anything else is a press.
pub fn code_and_press(key: &str) -> Option<(u32, bool)> {
    let is_press = !(key.len() > 1 && key.starts_with('0'));
    let code = key.parse::<u32>().ok()?;
    Some((code, is_press))
}

/// Numpad keys with Num Lock off (0xEE00 | scancode). They play as the key they
/// stand for, but never replace that key's own sound.
pub fn is_numpad_navigation(code: u32) -> bool {
    matches!(code, 60999 | 61000 | 61001 | 61003 | 61004 | 61005 | 61007..=61011)
}

pub fn web_code(code: u32) -> Option<&'static str> {
    Some(match code {
        1 => "Escape",
        2 => "Digit1",
        3 => "Digit2",
        4 => "Digit3",
        5 => "Digit4",
        6 => "Digit5",
        7 => "Digit6",
        8 => "Digit7",
        9 => "Digit8",
        10 => "Digit9",
        11 => "Digit0",
        12 => "Minus",
        13 => "Equal",
        14 => "Backspace",
        15 => "Tab",
        16 => "KeyQ",
        17 => "KeyW",
        18 => "KeyE",
        19 => "KeyR",
        20 => "KeyT",
        21 => "KeyY",
        22 => "KeyU",
        23 => "KeyI",
        24 => "KeyO",
        25 => "KeyP",
        26 => "BracketLeft",
        27 => "BracketRight",
        28 => "Enter",
        29 => "ControlLeft",
        30 => "KeyA",
        31 => "KeyS",
        32 => "KeyD",
        33 => "KeyF",
        34 => "KeyG",
        35 => "KeyH",
        36 => "KeyJ",
        37 => "KeyK",
        38 => "KeyL",
        39 => "Semicolon",
        40 => "Quote",
        41 => "Backquote",
        42 => "ShiftLeft",
        43 => "Backslash",
        44 => "KeyZ",
        45 => "KeyX",
        46 => "KeyC",
        47 => "KeyV",
        48 => "KeyB",
        49 => "KeyN",
        50 => "KeyM",
        51 => "Comma",
        52 => "Period",
        53 => "Slash",
        54 => "ShiftRight",
        55 => "NumpadMultiply",
        56 => "AltLeft",
        57 => "Space",
        58 => "CapsLock",
        59 => "F1",
        60 => "F2",
        61 => "F3",
        62 => "F4",
        63 => "F5",
        64 => "F6",
        65 => "F7",
        66 => "F8",
        67 => "F9",
        68 => "F10",
        69 => "NumLock",
        70 => "ScrollLock",
        71 => "Numpad7",
        72 => "Numpad8",
        73 => "Numpad9",
        74 => "NumpadSubtract",
        75 => "Numpad4",
        76 => "Numpad5",
        77 => "Numpad6",
        78 => "NumpadAdd",
        79 => "Numpad1",
        80 => "Numpad2",
        81 => "Numpad3",
        82 => "Numpad0",
        83 => "NumpadDecimal",
        87 => "F11",
        88 => "F12",
        91 => "F13",
        92 => "F14",
        93 => "F15",
        94 => "IntlBackslash",
        99 => "F16",
        100 => "F17",
        101 => "F18",
        102 => "F19",
        103 => "F20",
        104 => "F21",
        105 => "F22",
        106 => "F23",
        107 => "F24",
        112 => "Convert",
        115 => "Lang1",
        119 => "Lang2",
        121 => "KanaMode",
        123 => "HiraganaKatakana",
        125 => "IntlYen",
        126 => "NumpadComma",
        // Extended keys as Mechvibes 2 recorded them (0x0Exx).
        3597 => "NumpadEqual",
        3612 => "NumpadEnter",
        3613 => "ControlRight",
        3637 => "NumpadDivide",
        3639 => "PrintScreen",
        3640 => "AltRight",
        3653 => "Pause",
        3655 => "Home",
        3657 => "PageUp",
        3663 => "End",
        3665 => "PageDown",
        3666 => "Insert",
        3667 => "Delete",
        3675 => "MetaLeft",
        3676 => "MetaRight",
        3677 => "ContextMenu",
        // The same keys in the 0xE0xx range other iohook builds report.
        57399 => "PrintScreen",
        57400 => "AltRight",
        57415 => "Home",
        57416 => "ArrowUp",
        57417 => "PageUp",
        57419 => "ArrowLeft",
        57421 => "ArrowRight",
        57423 => "End",
        57424 => "ArrowDown",
        57425 => "PageDown",
        57426 => "Insert",
        57427 => "Delete",
        57435 => "MetaLeft",
        57436 => "MetaRight",
        57437 => "ContextMenu",
        58437 => "Pause",
        58444 => "Clear",
        58470 => "IntlBackslash",
        // Media keys.
        57360 => "MediaTrackPrevious",
        57369 => "MediaTrackNext",
        57376 => "AudioVolumeMute",
        57378 => "MediaPlayPause",
        57380 => "MediaStop",
        57390 => "AudioVolumeDown",
        57392 => "AudioVolumeUp",
        // Numpad with Num Lock off.
        60999 => "Home",
        61000 => "ArrowUp",
        61001 => "PageUp",
        61003 => "ArrowLeft",
        61004 => "Clear",
        61005 => "ArrowRight",
        61007 => "End",
        61008 => "ArrowDown",
        61009 => "PageDown",
        61010 => "Insert",
        61011 => "Delete",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_codes_are_presses() {
        assert_eq!(code_and_press("30"), Some((30, true)));
        assert_eq!(code_and_press("0"), Some((0, true)));
        assert_eq!(code_and_press("10"), Some((10, true)));
    }

    #[test]
    fn zero_padded_codes_are_releases() {
        assert_eq!(code_and_press("030"), Some((30, false)));
        assert_eq!(code_and_press("01"), Some((1, false)));
    }

    #[test]
    fn non_numeric_keys_are_rejected() {
        assert_eq!(code_and_press("KeyA"), None);
        assert_eq!(code_and_press(""), None);
    }

    #[test]
    fn extended_and_alternate_codes_name_the_same_key() {
        assert_eq!(web_code(3655), web_code(57415)); // Home
        assert_eq!(web_code(3667), web_code(57427)); // Delete
        assert_eq!(web_code(61000), Some("ArrowUp"));
        assert!(is_numpad_navigation(61000));
        assert!(!is_numpad_navigation(57416));
    }
}
