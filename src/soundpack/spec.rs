//! Parse every Mechvibes `config.json` flavour into one normalised description.
//!
//! Supported formats:
//!
//! | Format | Detected by | Keys | Timing |
//! |---|---|---|---|
//! | v1 single | `defines` + `sound` | iohook codes (`"30"`, release `"030"`) | `[start_ms, length_ms]` in `sound` |
//! | v1 multi  | `key_define_type: "multi"` | iohook codes | one file per key, played whole |
//! | v2 single | `definitions` (or `defs`) | web codes (`KeyA`) | `[[start_ms, end_ms], [up…]]` in `audio_file` |
//! | v2 multi  | `definition_method: "multi"` | web codes | per-key `audio_file`, optional timing |
//!
//! No audio is touched here, which keeps the format rules unit-testable.

use super::iohook;
use anyhow::{Result, bail};
use serde_json::{Map, Value};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackKind {
    Keyboard,
    Mouse,
}

/// Part of an audio file. `range` is `[start_ms, end_ms]`; `None` = the whole file.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub file: String,
    pub range: Option<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeySpec {
    pub down: Segment,
    pub up: Option<Segment>,
}

#[derive(Debug, Clone)]
pub struct PackSpec {
    pub name: Option<String>,
    pub kind: PackKind,
    pub recommended_volume: f32,
    pub random_pitch: bool,
    pub keys: HashMap<String, KeySpec>,
}

/// Web key name for a Mechvibes v1 (iohook) key code.
#[cfg_attr(not(test), allow(dead_code))]
pub fn v1_key_name(code: u32) -> Option<&'static str> {
    iohook::web_code(code)
}

pub fn parse(json: &str) -> Result<PackSpec> {
    let value: Value = serde_json::from_str(json)?;
    let Some(obj) = value.as_object() else {
        bail!("config.json is not a JSON object");
    };

    let keys = if let Some(defines) = obj.get("defines").and_then(Value::as_object) {
        parse_v1(obj, defines)?
    } else if let Some(defs) = obj
        .get("definitions")
        .or_else(|| obj.get("defs"))
        .and_then(Value::as_object)
    {
        parse_v2(obj, defs)?
    } else {
        bail!("not a Mechvibes soundpack (no `defines` or `definitions`)");
    };

    let options = obj.get("options");
    let recommended_volume = options
        .and_then(|o| o.get("recommended_volume"))
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite() && *v > 0.0)
        .map_or(1.0, |v| v.min(2.0) as f32);
    let random_pitch = options
        .and_then(|o| o.get("random_pitch"))
        .and_then(Value::as_bool)
        .unwrap_or(false);

    Ok(PackSpec {
        name: str_field(obj, "name").map(str::to_owned),
        kind: detect_kind(obj, &keys),
        recommended_volume,
        random_pitch,
        keys,
    })
}

fn str_field<'a>(obj: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    obj.get(key).and_then(Value::as_str).filter(|s| !s.is_empty())
}

fn detect_kind(obj: &Map<String, Value>, keys: &HashMap<String, KeySpec>) -> PackKind {
    if let Some(t) = str_field(obj, "soundpack_type") {
        return if t.eq_ignore_ascii_case("mouse") { PackKind::Mouse } else { PackKind::Keyboard };
    }
    let mouse_like = |k: &String| ["Mouse", "Button", "Wheel"].iter().any(|p| k.starts_with(p));
    if !keys.is_empty() && keys.keys().all(mouse_like) {
        PackKind::Mouse
    } else {
        PackKind::Keyboard
    }
}

fn parse_v1(obj: &Map<String, Value>, defines: &Map<String, Value>) -> Result<HashMap<String, KeySpec>> {
    let multi = str_field(obj, "key_define_type").is_some_and(|t| t.eq_ignore_ascii_case("multi"));
    let sound = str_field(obj, "sound");
    if !multi && sound.is_none() {
        bail!("v1 soundpack has no `sound` file");
    }

    // Presses before releases, and real keys before their Num-Lock-off twins, so
    // the result does not depend on the order the JSON was written in.
    let mut entries: Vec<(u32, bool, &Value)> = defines
        .iter()
        .filter_map(|(k, v)| iohook::code_and_press(k).map(|(c, press)| (c, press, v)))
        .collect();
    entries.sort_by_key(|(code, press, _)| (!*press, iohook::is_numpad_navigation(*code), *code));

    let mut keys: HashMap<String, KeySpec> = HashMap::new();
    for (code, press, value) in entries {
        let Some(name) = iohook::web_code(code) else { continue };
        let segment = if multi {
            match value.as_str() {
                Some(f) if !f.is_empty() && f != "null" => {
                    Segment { file: f.to_owned(), range: None }
                }
                _ => continue,
            }
        } else {
            let Some(arr) = value.as_array() else { continue };
            let (Some(start), Some(len)) = (
                arr.first().and_then(Value::as_f64),
                arr.get(1).and_then(Value::as_f64),
            ) else {
                continue;
            };
            Segment { file: sound.unwrap_or_default().to_owned(), range: Some((start, start + len)) }
        };

        if press {
            if iohook::is_numpad_navigation(code) && keys.contains_key(name) {
                continue;
            }
            keys.insert(name.to_owned(), KeySpec { down: segment, up: None });
        } else if let Some(k) = keys.get_mut(name)
            && k.up.is_none()
        {
            k.up = Some(segment);
        }
    }
    Ok(keys)
}

fn parse_v2(obj: &Map<String, Value>, defs: &Map<String, Value>) -> Result<HashMap<String, KeySpec>> {
    let multi = str_field(obj, "definition_method").is_some_and(|m| m.eq_ignore_ascii_case("multi"));
    let pack_file = str_field(obj, "audio_file");
    if !multi && pack_file.is_none() {
        bail!("soundpack has no `audio_file`");
    }

    let mut keys = HashMap::new();
    for (name, def) in defs {
        let timing = parse_timing(def.get("timing"));
        let file = if multi {
            def.get("audio_file").and_then(Value::as_str).filter(|s| !s.is_empty()).or(pack_file)
        } else {
            pack_file
        };
        let Some(file) = file else { continue };

        let mut segments: Vec<Segment> = timing
            .iter()
            .map(|&(s, e)| Segment { file: file.to_owned(), range: Some((s, e)) })
            .collect();
        match segments.len() {
            // Multi keys without timing play their whole file.
            0 if multi => segments.push(Segment { file: file.to_owned(), range: None }),
            0 => continue,
            1 | 2 => {}
            // More than two segments is not a valid key definition: no sound.
            _ => continue,
        }
        let mut it = segments.into_iter();
        let down = it.next().expect("non-empty");
        keys.insert(name.clone(), KeySpec { down, up: it.next() });
    }
    Ok(keys)
}

/// `timing` is a list of `[start, end]` pairs; also accept a single bare pair.
fn parse_timing(v: Option<&Value>) -> Vec<(f64, f64)> {
    let Some(arr) = v.and_then(Value::as_array) else { return Vec::new() };
    let pair = |v: &Value| -> Option<(f64, f64)> {
        let a = v.as_array()?;
        Some((a.first()?.as_f64()?, a.get(1)?.as_f64()?))
    };
    if let [Some(start), Some(end)] = [arr.first(), arr.get(1)].map(|v| v.and_then(Value::as_f64))
        && arr.len() == 2
    {
        return vec![(start, end)];
    }
    arr.iter().filter_map(pair).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(file: &str, s: f64, e: f64) -> Segment {
        Segment { file: file.into(), range: Some((s, e)) }
    }

    #[test]
    fn v2_single_with_press_and_release() {
        let p = parse(
            r#"{"config_version":"2","name":"P","audio_file":"a.ogg","definition_method":"single",
                "definitions":{"KeyA":{"timing":[[10,20]]},"Space":{"timing":[[30,40],[50,60]]}}}"#,
        )
        .unwrap();
        assert_eq!(p.name.as_deref(), Some("P"));
        assert_eq!(p.kind, PackKind::Keyboard);
        assert_eq!(p.keys["KeyA"], KeySpec { down: seg("a.ogg", 10.0, 20.0), up: None });
        assert_eq!(p.keys["Space"].up, Some(seg("a.ogg", 50.0, 60.0)));
    }

    #[test]
    fn v2_numeric_config_version_and_defs_alias() {
        let p = parse(r#"{"config_version":2,"audio_file":"a.ogg","defs":{"KeyA":{"timing":[[0,5]]}}}"#)
            .unwrap();
        assert!(p.keys.contains_key("KeyA"));
    }

    #[test]
    fn v2_more_than_two_segments_is_silent() {
        let p = parse(
            r#"{"audio_file":"a.ogg","definitions":{"KeyA":{"timing":[[0,1],[1,2],[2,3]]},"KeyB":{"timing":[[0,1]]}}}"#,
        )
        .unwrap();
        assert!(!p.keys.contains_key("KeyA"));
        assert!(p.keys.contains_key("KeyB"));
    }

    #[test]
    fn v2_single_without_audio_file_is_an_error() {
        assert!(parse(r#"{"definitions":{"KeyA":{"timing":[[0,1]]}}}"#).is_err());
    }

    #[test]
    fn v2_multi_per_key_files_and_fallbacks() {
        let p = parse(
            r#"{"definition_method":"multi","audio_file":"pack.ogg","definitions":{
                "KeyA":{"audio_file":"a.ogg","timing":[[0,40]]},
                "KeyB":{"audio_file":"b.ogg"},
                "Space":{"timing":[[5,45]]},
                "Enter":{"audio_file":"","timing":[[0,10]]}}}"#,
        )
        .unwrap();
        assert_eq!(p.keys["KeyA"].down, seg("a.ogg", 0.0, 40.0));
        assert_eq!(p.keys["KeyB"].down, Segment { file: "b.ogg".into(), range: None });
        assert_eq!(p.keys["Space"].down, seg("pack.ogg", 5.0, 45.0));
        assert_eq!(p.keys["Enter"].down.file, "pack.ogg", "empty name falls back to pack file");
    }

    #[test]
    fn v1_single_converts_length_to_end_and_codes_to_names() {
        let p = parse(
            r#"{"id":"x","name":"Old","key_define_type":"single","sound":"s.ogg",
                "defines":{"30":[100,50],"57":[200,80],"3612":[300,20],"57416":[400,10]}}"#,
        )
        .unwrap();
        assert_eq!(p.keys["KeyA"].down, seg("s.ogg", 100.0, 150.0));
        assert_eq!(p.keys["Space"].down, seg("s.ogg", 200.0, 280.0));
        assert!(p.keys.contains_key("NumpadEnter"));
        assert!(p.keys.contains_key("ArrowUp"));
    }

    #[test]
    fn v1_zero_padded_code_is_the_release() {
        let p = parse(r#"{"sound":"s.ogg","defines":{"030":[500,10],"30":[100,50]}}"#).unwrap();
        assert_eq!(p.keys["KeyA"].down, seg("s.ogg", 100.0, 150.0));
        assert_eq!(p.keys["KeyA"].up, Some(seg("s.ogg", 500.0, 510.0)));
    }

    #[test]
    fn v1_num_lock_off_code_never_replaces_the_real_key() {
        let p = parse(r#"{"sound":"s.ogg","defines":{"61000":[900,10],"57416":[100,10]}}"#).unwrap();
        assert_eq!(p.keys["ArrowUp"].down, seg("s.ogg", 100.0, 110.0));
        // ...but fills in when the real key is missing.
        let p = parse(r#"{"sound":"s.ogg","defines":{"61000":[900,10]}}"#).unwrap();
        assert_eq!(p.keys["ArrowUp"].down, seg("s.ogg", 900.0, 910.0));
    }

    #[test]
    fn v1_multi_skips_null_entries() {
        let p = parse(
            r#"{"key_define_type":"multi","sound":"","defines":{"30":"a.wav","31":null,"32":"null","33":""}}"#,
        )
        .unwrap();
        assert_eq!(p.keys.len(), 1);
        assert_eq!(p.keys["KeyA"].down, Segment { file: "a.wav".into(), range: None });
    }

    #[test]
    fn v1_unknown_codes_are_ignored() {
        let p = parse(r#"{"sound":"s.ogg","defines":{"9999":[0,1],"30":[0,1]}}"#).unwrap();
        assert_eq!(p.keys.len(), 1);
    }

    #[test]
    fn mouse_packs_are_detected() {
        let explicit = parse(
            r#"{"soundpack_type":"Mouse","audio_file":"m.ogg","definitions":{"MouseLeft":{"timing":[[0,1]]}}}"#,
        )
        .unwrap();
        assert_eq!(explicit.kind, PackKind::Mouse);
        let inferred = parse(
            r#"{"audio_file":"m.ogg","definitions":{"MouseLeft":{"timing":[[0,1]]},"WheelUp":{"timing":[[1,2]]}}}"#,
        )
        .unwrap();
        assert_eq!(inferred.kind, PackKind::Mouse);
    }

    #[test]
    fn options_are_read_and_clamped() {
        let p = parse(
            r#"{"audio_file":"a","definitions":{},"options":{"recommended_volume":5,"random_pitch":true}}"#,
        )
        .unwrap();
        assert_eq!(p.recommended_volume, 2.0);
        assert!(p.random_pitch);
        let p = parse(r#"{"audio_file":"a","definitions":{},"options":{"recommended_volume":-1}}"#).unwrap();
        assert_eq!(p.recommended_volume, 1.0);
    }

    #[test]
    fn non_packs_are_rejected() {
        assert!(parse("[]").is_err());
        assert!(parse(r#"{"name":"nothing"}"#).is_err());
        assert!(parse("not json").is_err());
    }
}
