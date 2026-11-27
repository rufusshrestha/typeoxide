//! The mute shortcut: parsing, display and matching.
//!
//! Written like `Ctrl+Alt+M`: modifiers (`Ctrl`, `Alt`, `Shift`, `Super`) and one
//! key, named as in the settings window (`A`–`Z`, `0`–`9`, `F1`–`F24`, `Space`,
//! `Up`, `Comma`, ...). At least Ctrl, Alt or Super is required so normal typing
//! can never toggle mute.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortcut {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub sup: bool,
    /// Key name as shown to the user (e.g. `M`, `F9`, `Space`).
    pub key: String,
}

pub const DEFAULT: &str = "Ctrl+Alt+M";

/// Which modifiers are held right now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Held {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub sup: bool,
}

/// Key names that can be used, with the keyboard code (`KeyboardEvent.code`) each means.
const NAMED: &[(&str, &str)] = &[
    ("Space", "Space"),
    ("Enter", "Enter"),
    ("Tab", "Tab"),
    ("Backspace", "Backspace"),
    ("Insert", "Insert"),
    ("Delete", "Delete"),
    ("Home", "Home"),
    ("End", "End"),
    ("PageUp", "PageUp"),
    ("PageDown", "PageDown"),
    ("Up", "ArrowUp"),
    ("Down", "ArrowDown"),
    ("Left", "ArrowLeft"),
    ("Right", "ArrowRight"),
    ("Comma", "Comma"),
    ("Period", "Period"),
    ("Minus", "Minus"),
    ("Equals", "Equal"),
    ("Semicolon", "Semicolon"),
    ("Quote", "Quote"),
    ("Slash", "Slash"),
    ("Backslash", "Backslash"),
    ("OpenBracket", "BracketLeft"),
    ("CloseBracket", "BracketRight"),
    ("Backtick", "Backquote"),
];

/// The keyboard code for a key name, if it's a usable shortcut key.
pub fn key_code(name: &str) -> Option<String> {
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        if c.is_ascii_alphabetic() {
            return Some(format!("Key{}", c.to_ascii_uppercase()));
        }
        if c.is_ascii_digit() {
            return Some(format!("Digit{c}"));
        }
    }
    if let Some(n) = name.strip_prefix(['F', 'f']).and_then(|n| n.parse::<u8>().ok())
        && (1..=24).contains(&n)
    {
        return Some(format!("F{n}"));
    }
    NAMED.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, code)| (*code).to_string())
}

impl Shortcut {
    pub fn parse(s: &str) -> Result<Self, String> {
        let mut sc = Shortcut { ctrl: false, alt: false, shift: false, sup: false, key: String::new() };
        for part in s.split('+').map(str::trim) {
            match part.to_ascii_lowercase().as_str() {
                "" => return Err(format!("{s:?}: empty part")),
                "ctrl" | "control" => sc.ctrl = true,
                "alt" => sc.alt = true,
                "shift" => sc.shift = true,
                "super" | "meta" | "win" | "cmd" => sc.sup = true,
                _ if !sc.key.is_empty() => return Err(format!("{s:?}: more than one key")),
                _ => {
                    if key_code(part).is_none() {
                        return Err(format!("{s:?}: unknown key {part:?}"));
                    }
                    sc.key = canonical_name(part);
                }
            }
        }
        if sc.key.is_empty() {
            return Err(format!("{s:?}: no key"));
        }
        if !(sc.ctrl || sc.alt || sc.sup) {
            return Err(format!("{s:?}: needs Ctrl, Alt or Super"));
        }
        Ok(sc)
    }

    /// The default shortcut (always valid).
    pub fn default_shortcut() -> Self {
        Self::parse(DEFAULT).expect("default shortcut is valid")
    }

    /// Does pressing the key with keyboard code `code` while `held` trigger this shortcut?
    pub fn matches(&self, code: &str, held: Held) -> bool {
        held.ctrl == self.ctrl
            && held.alt == self.alt
            && held.shift == self.shift
            && held.sup == self.sup
            && key_code(&self.key).as_deref() == Some(code)
    }
}

fn canonical_name(name: &str) -> String {
    if name.len() == 1 {
        return name.to_ascii_uppercase();
    }
    if let Some((n, _)) = NAMED.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)) {
        return (*n).to_string();
    }
    name.to_ascii_uppercase() // F-keys
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (on, name) in [(self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift"), (self.sup, "Super")] {
            if on {
                write!(f, "{name}+")?;
            }
        }
        write!(f, "{}", self.key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_display_round_trip() {
        for s in ["Ctrl+Alt+M", "Ctrl+Shift+F9", "Super+Space", "Alt+1", "Ctrl+Alt+Up", "Ctrl+Comma"] {
            assert_eq!(Shortcut::parse(s).unwrap().to_string(), s);
        }
        assert_eq!(Shortcut::parse("alt + control + m").unwrap().to_string(), "Ctrl+Alt+M");
        assert_eq!(Shortcut::parse("Meta+f12").unwrap().to_string(), "Super+F12");
    }

    #[test]
    fn invalid_shortcuts_are_rejected() {
        for s in ["", "M", "Shift+M", "Ctrl+Alt", "Ctrl+M+N", "Ctrl+Hyper", "Ctrl++M", "Ctrl+F25"] {
            assert!(Shortcut::parse(s).is_err(), "{s:?} should be invalid");
        }
    }

    #[test]
    fn matching_needs_exact_modifiers() {
        let sc = Shortcut::parse("Ctrl+Alt+M").unwrap();
        let ca = Held { ctrl: true, alt: true, ..Held::default() };
        assert!(sc.matches("KeyM", ca));
        assert!(!sc.matches("KeyN", ca));
        assert!(!sc.matches("KeyM", Held { ctrl: true, ..Held::default() }));
        assert!(!sc.matches("KeyM", Held { shift: true, ..ca }), "extra Shift doesn't match");
        let f = Shortcut::parse("Super+F9").unwrap();
        assert!(f.matches("F9", Held { sup: true, ..Held::default() }));
    }

    #[test]
    fn every_named_key_maps_to_a_real_keyboard_code() {
        let names: std::collections::HashSet<_> = crate::keymap::all_names().collect();
        for (_, code) in NAMED {
            assert!(names.contains(code), "{code} is not produced by any key");
        }
        assert!(names.contains(key_code("M").unwrap().as_str()));
        assert!(names.contains(key_code("7").unwrap().as_str()));
        assert!(names.contains(key_code("F12").unwrap().as_str()));
    }
}
