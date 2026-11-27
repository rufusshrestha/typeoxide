//! Mechvibes soundpacks: discovery, parsing (all config versions) and decoding.

mod iohook;
pub mod manage;
pub mod source;
pub mod spec;
pub mod synth;

pub use source::{PackInfo, PackSource};

use anyhow::{Context, Result, bail};
use rodio::decoder::DecoderBuilder;
use rodio::{ChannelCount, SampleRate, Source};
use spec::{PackKind, PackSpec, Segment};
use std::collections::HashMap;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Arc;

/// Id of the built-in (synthesized) sound.
pub const BUILTIN_ID: &str = "default";
pub const BUILTIN_NAME: &str = "Default (built-in)";

/// One decoded audio file.
pub struct Buffer {
    pub samples: Arc<[f32]>,
    pub channels: ChannelCount,
    pub sample_rate: SampleRate,
}

/// A range of interleaved samples within one of the pack's buffers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Slice {
    pub buffer: usize,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySound {
    pub down: Slice,
    pub up: Option<Slice>,
}

pub struct SoundPack {
    pub name: String,
    pub buffers: Vec<Buffer>,
    /// Pack author's volume hint (1.0 = unchanged).
    pub recommended_volume: f32,
    pub random_pitch: bool,
    keys: HashMap<String, KeySound>,
    /// Sorted key names, for deterministic fallback selection.
    key_names: Vec<String>,
}

impl SoundPack {
    /// The built-in sound, synthesized at startup (see [`synth`]). Every key gets a
    /// press and a release sound; each key always uses the same variant.
    pub fn builtin() -> Result<Self> {
        let r = synth::render_all();
        let slice = |(start, end): (usize, usize)| Slice { buffer: 0, start, end };
        let sound = |p: synth::Pair| KeySound { down: slice(p.press), up: Some(slice(p.release)) };
        let mut keys: HashMap<String, KeySound> = crate::keymap::all_names()
            .map(|name| {
                let pair = if synth::is_large_key(name) {
                    r.large
                } else {
                    // FNV-1a of the name: stable variant per key.
                    let h = name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
                        (h ^ b as u64).wrapping_mul(0x100_0000_01b3)
                    });
                    r.regular[(h % synth::VARIANTS as u64) as usize]
                };
                (name.to_string(), sound(pair))
            })
            .collect();
        keys.insert("key".into(), sound(r.regular[0]));
        let mut key_names: Vec<String> = keys.keys().cloned().collect();
        key_names.sort();
        Ok(Self {
            name: BUILTIN_NAME.to_string(),
            buffers: vec![Buffer {
                samples: r.samples.into(),
                channels: ChannelCount::new(1).expect("non-zero"),
                sample_rate: SampleRate::new(synth::RATE).expect("non-zero"),
            }],
            recommended_volume: 1.0,
            random_pitch: false,
            keys,
            key_names,
        })
    }

    pub fn load(source: &PackSource, fallback_name: &str) -> Result<Self> {
        let spec = spec::parse(&source.read_config()?)?;
        if spec.kind == PackKind::Mouse {
            bail!("this is a mouse soundpack; typeoxide plays keyboard packs");
        }
        let mut pack = Self::from_spec(spec, |f| source.read_file(f))?;
        if pack.name.is_empty() {
            pack.name = fallback_name.to_string();
        }
        Ok(pack)
    }

    /// Decode every file the spec references (each once) and resolve key slices.
    /// Files that fail to decode only silence the keys using them.
    pub fn from_spec(spec: PackSpec, read: impl Fn(&str) -> Result<Vec<u8>>) -> Result<Self> {
        let mut buffers: Vec<Buffer> = Vec::new();
        let mut index: HashMap<String, Option<usize>> = HashMap::new();
        let mut first_error = None;

        let mut slice_of = |seg: &Segment, buffers: &mut Vec<Buffer>| -> Option<Slice> {
            let idx = *index.entry(source::normalise(&seg.file).to_lowercase()).or_insert_with(|| {
                match read(&seg.file).and_then(|bytes| decode(bytes, &seg.file)) {
                    Ok(buf) => {
                        buffers.push(buf);
                        Some(buffers.len() - 1)
                    }
                    Err(e) => {
                        log::warn!("soundpack audio {:?}: {e:#}", seg.file);
                        first_error.get_or_insert(e);
                        None
                    }
                }
            });
            idx.and_then(|i| to_slice(&buffers[i], i, seg.range))
        };

        let mut keys = HashMap::new();
        for (name, k) in &spec.keys {
            let Some(down) = slice_of(&k.down, &mut buffers) else { continue };
            let up = k.up.as_ref().and_then(|u| slice_of(u, &mut buffers));
            keys.insert(name.clone(), KeySound { down, up });
        }
        if keys.is_empty() {
            return Err(first_error.unwrap_or_else(|| anyhow::anyhow!("no usable key sounds")))
                .context("soundpack has no playable key sounds");
        }
        let mut key_names: Vec<String> = keys.keys().cloned().collect();
        key_names.sort();

        Ok(Self {
            name: spec.name.unwrap_or_default(),
            buffers,
            recommended_volume: spec.recommended_volume,
            random_pitch: spec.random_pitch,
            keys,
            key_names,
        })
    }

    pub fn key_count(&self) -> usize {
        self.keys.len()
    }

    /// Find the sound for a key code. Falls back to aliases, the pack's generic
    /// `key` entry, and finally a deterministic pick so every key makes a sound.
    pub fn sound_for(&self, code: &str, fallback_seed: u16) -> KeySound {
        if let Some(s) = self.keys.get(code) {
            return *s;
        }
        let alias = match code {
            "Delete" => Some("Del".to_string()),
            "Insert" => Some("Ins".to_string()),
            "Pause" => Some("Break".to_string()),
            "NumpadEnter" => Some("Enter".to_string()),
            c if c.ends_with("Right") && !c.starts_with("Arrow") => {
                Some(c.trim_end_matches("Right").to_string() + "Left")
            }
            c if c.starts_with("Numpad") && c.len() == 7 => Some(format!("Digit{}", &c[6..])),
            _ => None,
        };
        if let Some(s) = alias.and_then(|a| self.keys.get(&a)) {
            return *s;
        }
        if let Some(s) = self.keys.get("key") {
            return *s;
        }
        let name = &self.key_names[fallback_seed as usize % self.key_names.len()];
        self.keys[name]
    }
}

fn decode(bytes: Vec<u8>, name: &str) -> Result<Buffer> {
    let mut builder = DecoderBuilder::new().with_data(Cursor::new(bytes));
    if let Some(ext) = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()) {
        builder = builder.with_hint(&ext);
    }
    let decoder = builder.build().context("unsupported or corrupt audio")?;
    let channels = decoder.channels();
    let sample_rate = decoder.sample_rate();
    let samples: Arc<[f32]> = decoder.collect();
    if samples.is_empty() {
        bail!("audio file is empty");
    }
    Ok(Buffer { samples, channels, sample_rate })
}

fn to_slice(buf: &Buffer, buffer: usize, range: Option<(f64, f64)>) -> Option<Slice> {
    let total = buf.samples.len();
    let ch = buf.channels.get() as usize;
    let Some((start_ms, end_ms)) = range else {
        return Some(Slice { buffer, start: 0, end: total });
    };
    let to_index = |ms: f64| -> usize {
        let frame = (ms.max(0.0) / 1000.0 * buf.sample_rate.get() as f64) as usize;
        frame.saturating_mul(ch).min(total)
    };
    let (start, end) = (to_index(start_ms), to_index(end_ms));
    (end > start).then_some(Slice { buffer, start, end })
}

/// Standard places Mechvibes and typeoxide keep keyboard soundpacks.
/// TypeOxide's own folder first, then the Mechvibes app's folders.
pub fn standard_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![crate::paths::Paths::system().soundpack_dir()];
    dirs.extend(mechvibes_dirs());
    dirs
}

/// Where the Mechvibes app keeps keyboard soundpacks (read, never modified).
pub fn mechvibes_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(data) = dirs::data_dir() {
        dirs.push(data.join("mechvibes/soundpacks/keyboard")); // Mechvibes 3 (library downloads)
    }
    if let Some(home) = dirs::home_dir() {
        dirs.push(home.join("mechvibes_custom")); // Mechvibes 2
    }
    dirs
}

/// The built-in pack followed by all packs found in `dirs`.
pub fn list_packs(dirs: &[PathBuf]) -> Vec<PackInfo> {
    let mut out =
        vec![PackInfo { id: BUILTIN_ID.into(), name: BUILTIN_NAME.into(), path: None }];
    out.extend(source::discover(dirs));
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A mono 16-bit PCM WAV of `ms` milliseconds at 1 kHz sample rate where
    /// sample *i* has value `i` (so slices are easy to check).
    pub fn wav(ms: u32) -> Vec<u8> {
        let rate = 1000u32;
        let n = rate * ms / 1000;
        let data: Vec<u8> = (0..n).flat_map(|i| (i as i16).to_le_bytes()).collect();
        let mut v = Vec::new();
        v.extend(b"RIFF");
        v.extend((36 + data.len() as u32).to_le_bytes());
        v.extend(b"WAVEfmt ");
        v.extend(16u32.to_le_bytes());
        v.extend(1u16.to_le_bytes()); // PCM
        v.extend(1u16.to_le_bytes()); // mono
        v.extend(rate.to_le_bytes());
        v.extend((rate * 2).to_le_bytes());
        v.extend(2u16.to_le_bytes());
        v.extend(16u16.to_le_bytes());
        v.extend(b"data");
        v.extend((data.len() as u32).to_le_bytes());
        v.extend(data);
        v
    }

    fn files(map: &[(&str, Vec<u8>)]) -> impl Fn(&str) -> Result<Vec<u8>> {
        let map: HashMap<String, Vec<u8>> =
            map.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
        move |name| map.get(name).cloned().context("missing")
    }

    #[test]
    fn single_pack_slices_by_milliseconds() {
        let spec = spec::parse(
            r#"{"name":"T","audio_file":"a.wav","definitions":{
                "KeyA":{"timing":[[100,200],[300,350]]},
                "KeyB":{"timing":[[900,5000]]},
                "KeyC":{"timing":[[50,50]]}}}"#,
        )
        .unwrap();
        let pack = SoundPack::from_spec(spec, files(&[("a.wav", wav(1000))])).unwrap();
        let a = pack.sound_for("KeyA", 0);
        assert_eq!(a.down, Slice { buffer: 0, start: 100, end: 200 });
        assert_eq!(a.up, Some(Slice { buffer: 0, start: 300, end: 350 }));
        assert_eq!(pack.sound_for("KeyB", 0).down.end, 1000, "clamped to file end");
        assert_eq!(pack.key_count(), 2, "empty range is dropped");
        assert_eq!(pack.buffers.len(), 1);
    }

    #[test]
    fn multi_pack_decodes_each_file_once() {
        let spec = spec::parse(
            r#"{"definition_method":"multi","definitions":{
                "KeyA":{"audio_file":"a.wav"},"KeyB":{"audio_file":"a.wav","timing":[[0,10]]},
                "KeyC":{"audio_file":"c.wav"},"KeyD":{"audio_file":"missing.wav"}}}"#,
        )
        .unwrap();
        let pack =
            SoundPack::from_spec(spec, files(&[("a.wav", wav(100)), ("c.wav", wav(50))])).unwrap();
        assert_eq!(pack.buffers.len(), 2);
        assert_eq!(pack.key_count(), 3, "key with missing file is skipped");
        assert_eq!(pack.sound_for("KeyA", 0).down.end, 100);

        let spec = spec::parse(
            r##"{"definition_method":"multi","definitions":{
                "KeyA":{"audio_file":"a.wav"},"KeyB":{"audio_file":"#/A.wav"}}}"##,
        )
        .unwrap();
        let pack = SoundPack::from_spec(spec, |_| Ok(wav(10))).unwrap();
        assert_eq!(pack.buffers.len(), 1, "same file under different spellings decodes once");
    }

    #[test]
    fn v1_pack_loads() {
        let spec =
            spec::parse(r#"{"sound":"s.wav","defines":{"30":[10,20],"030":[40,5]}}"#).unwrap();
        let pack = SoundPack::from_spec(spec, files(&[("s.wav", wav(100))])).unwrap();
        let a = pack.sound_for("KeyA", 0);
        assert_eq!((a.down.start, a.down.end), (10, 30));
        assert_eq!(a.up.map(|u| (u.start, u.end)), Some((40, 45)));
    }

    #[test]
    fn pack_with_no_playable_audio_is_an_error() {
        let spec = spec::parse(r#"{"audio_file":"x.wav","definitions":{"KeyA":{"timing":[[0,1]]}}}"#)
            .unwrap();
        assert!(SoundPack::from_spec(spec.clone(), files(&[])).is_err());
        assert!(SoundPack::from_spec(spec, files(&[("x.wav", b"garbage".to_vec())])).is_err());
    }

    #[test]
    fn fallbacks_for_undefined_keys() {
        let spec = spec::parse(
            r#"{"audio_file":"a.wav","definitions":{
                "ShiftLeft":{"timing":[[0,10]]},"Del":{"timing":[[10,20]]},
                "Digit5":{"timing":[[20,30]]},"Enter":{"timing":[[30,40]]}}}"#,
        )
        .unwrap();
        let pack = SoundPack::from_spec(spec, files(&[("a.wav", wav(100))])).unwrap();
        let start = |code| pack.sound_for(code, 0).down.start;
        assert_eq!(start("ShiftRight"), 0);
        assert_eq!(start("Delete"), 10);
        assert_eq!(start("Numpad5"), 20);
        assert_eq!(start("NumpadEnter"), 30);
        // Unknown keys still get a (deterministic) sound.
        assert_eq!(pack.sound_for("F7", 3), pack.sound_for("F7", 3));
    }

    #[test]
    fn generic_key_entry_is_the_fallback() {
        let spec = spec::parse(
            r#"{"audio_file":"a.wav","definitions":{"KeyA":{"timing":[[0,10]]},"key":{"timing":[[50,60]]}}}"#,
        )
        .unwrap();
        let pack = SoundPack::from_spec(spec, files(&[("a.wav", wav(100))])).unwrap();
        assert_eq!(pack.sound_for("F1", 0).down.start, 50);
    }

    #[test]
    fn builtin_pack_covers_every_key() {
        let pack = SoundPack::builtin().unwrap();
        assert_eq!(pack.name, BUILTIN_NAME);
        assert_eq!(pack.buffers.len(), 1);
        for name in crate::keymap::all_names() {
            let s = pack.keys.get(name).unwrap_or_else(|| panic!("{name} has no sound"));
            assert!(s.up.is_some(), "{name}: has a release sound");
        }
        assert_ne!(pack.sound_for("Space", 0), pack.sound_for("KeyA", 0), "space is deeper");
        assert_eq!(pack.sound_for("Enter", 0), pack.sound_for("Space", 0));
        let variants: std::collections::HashSet<_> =
            ["KeyA", "KeyS", "KeyD", "KeyF", "KeyJ", "KeyK", "KeyL"].iter().map(|k| pack.sound_for(k, 0).down).collect();
        assert!(variants.len() > 1, "letters don't all sound identical");
    }

    #[test]
    fn load_from_folder_on_disk() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("config.json"),
            r##"{"audio_file":"#/Click.WAV","definitions":{"KeyA":{"timing":[[0,10]]}}}"##,
        )
        .unwrap();
        std::fs::write(tmp.path().join("click.wav"), wav(100)).unwrap();
        let src = PackSource::open(tmp.path()).unwrap();
        let pack = SoundPack::load(&src, "folder").unwrap();
        assert_eq!(pack.name, "folder");
        assert_eq!(pack.key_count(), 1);
    }

    #[test]
    fn list_packs_starts_with_builtin() {
        let packs = list_packs(&[]);
        assert_eq!(packs[0].id, BUILTIN_ID);
        assert!(packs[0].path.is_none());
    }

    /// `cargo test write_typing_demo -- --ignored` writes `target/typeoxide-typing-demo.wav`:
    /// a phrase typed with the built-in sound (press + release, natural timing), for the
    /// README demo video.
    #[test]
    #[ignore]
    fn write_typing_demo() {
        let pack = SoundPack::builtin().unwrap();
        let buf = &pack.buffers[0];
        let rate = buf.sample_rate.get() as usize;
        let text = "TypeOxide brings your keyboard to life\n";
        let mut rng = 0x1234_5678_9abc_def0u64;
        let mut next = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            (rng % 1000) as f64 / 1000.0
        };
        let mut events: Vec<(f64, Slice)> = Vec::new(); // (seconds, sound)
        let mut t = 0.4;
        for ch in text.chars() {
            let code = match ch {
                ' ' => "Space".to_string(),
                '\n' => "Enter".to_string(),
                c => format!("Key{}", c.to_ascii_uppercase()),
            };
            let s = pack.sound_for(&code, ch as u16);
            events.push((t, s.down));
            if let Some(up) = s.up {
                events.push((t + 0.07 + 0.05 * next(), up));
            }
            t += 0.11 + 0.09 * next() + if ch == ' ' { 0.06 } else { 0.0 };
        }
        let len = ((t + 1.0) * rate as f64) as usize;
        let mut mix = vec![0.0f32; len];
        let gain = 0.5; // the default volume
        for (at, s) in events {
            let start = (at * rate as f64) as usize;
            for (k, v) in buf.samples[s.start..s.end].iter().enumerate() {
                if let Some(m) = mix.get_mut(start + k) {
                    *m += v * gain;
                }
            }
        }
        let data: Vec<u8> = mix.iter().map(|x| (x.clamp(-1.0, 1.0) * 32767.0) as i16).flat_map(i16::to_le_bytes).collect();
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + data.len() as u32).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend((rate as u32).to_le_bytes());
        wav.extend((rate as u32 * 2).to_le_bytes());
        wav.extend(2u16.to_le_bytes());
        wav.extend(16u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend((data.len() as u32).to_le_bytes());
        wav.extend(data);
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/target/typeoxide-typing-demo.wav"), wav).unwrap();
    }
}
