use crate::config::Config;
use crate::shortcut::{Held, Shortcut};
use crate::soundpack::{Buffer, Slice, SoundPack};
use rodio::{ChannelCount, DeviceSinkBuilder, MixerDeviceSink, Sample, SampleRate, Source};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::time::{Duration, Instant};

/// Settings the audio path needs on every key press.
#[derive(Clone, Copy)]
struct PlaySettings {
    enabled: bool,
    gain: f32,
    max_duration_ms: u32,
    keyup_sounds: bool,
    fill_release_sounds: bool,
    mute_on_mic: bool,
}

impl From<&Config> for PlaySettings {
    fn from(c: &Config) -> Self {
        // Linear: 50% = half amplitude = -6 dB.
        let v = c.volume.min(100) as f32 / 100.0;
        Self {
            enabled: c.enabled,
            gain: v,
            max_duration_ms: c.max_duration_ms,
            keyup_sounds: c.keyup_sounds,
            fill_release_sounds: c.fill_release_sounds,
            mute_on_mic: c.mute_on_mic,
        }
    }
}

fn shortcut_of(cfg: &Config) -> Option<Shortcut> {
    cfg.mute_hotkey.then(|| Shortcut::parse(&cfg.mute_shortcut).unwrap_or_else(|_| Shortcut::default_shortcut()))
}

/// How long the audio device stays open after the last sound. While it is
/// closed, typeoxide uses no CPU and lets the sound card power down.
const IDLE_CLOSE: Duration = Duration::from_secs(15);

struct Output {
    sink: MixerDeviceSink,
    /// When the last queued sound finishes.
    busy_until: Instant,
}

/// Plays key sounds. Shared between threads as `Arc<Engine>`.
///
/// The audio output is opened on the first key press and closed again after
/// [`IDLE_CLOSE`] of silence, so an idle typeoxide costs nothing.
pub struct Engine {
    output: Mutex<Option<Output>>,
    output_changed: Condvar,
    open_failed: AtomicBool,
    pack: RwLock<Option<Arc<SoundPack>>>,
    settings: RwLock<PlaySettings>,
    mic_active: AtomicBool,
    /// The mute shortcut, if enabled.
    shortcut: RwLock<Option<Shortcut>>,
    /// The built-in sound, used for release sounds a pack doesn't have.
    fallback: Option<Arc<SoundPack>>,
}

impl Engine {
    pub fn new(cfg: &Config) -> Arc<Self> {
        let engine = Arc::new(Self {
            output: Mutex::new(None),
            output_changed: Condvar::new(),
            open_failed: AtomicBool::new(false),
            pack: RwLock::new(None),
            settings: RwLock::new(cfg.into()),
            mic_active: AtomicBool::new(false),
            shortcut: RwLock::new(shortcut_of(cfg)),
            fallback: SoundPack::builtin().ok().map(Arc::new),
        });
        let closer = engine.clone();
        std::thread::Builder::new()
            .name("audio-idle".into())
            .spawn(move || closer.close_when_idle())
            .expect("spawn audio idle thread");
        engine
    }

    /// Sleeps (no polling) until the output has been silent for `IDLE_CLOSE`, then closes it.
    fn close_when_idle(&self) {
        let mut out = self.output.lock().unwrap();
        loop {
            let deadline = out.as_ref().map(|o| o.busy_until + IDLE_CLOSE);
            out = match deadline {
                None => self.output_changed.wait(out).unwrap(),
                Some(d) => {
                    let now = Instant::now();
                    if now >= d {
                        *out = None;
                        log::debug!("audio output closed (idle)");
                        continue;
                    }
                    self.output_changed.wait_timeout(out, d - now).unwrap().0
                }
            };
        }
    }

    pub fn apply_config(&self, cfg: &Config) {
        *self.settings.write().unwrap() = cfg.into();
        *self.shortcut.write().unwrap() = shortcut_of(cfg);
    }

    pub fn set_pack(&self, pack: Option<Arc<SoundPack>>) {
        *self.pack.write().unwrap() = pack;
    }

    pub fn set_mic_active(&self, active: bool) {
        self.mic_active.store(active, Ordering::Relaxed);
    }

    /// Does this key press (keyboard code + held modifiers) trigger the mute shortcut?
    pub fn is_mute_shortcut(&self, code: &str, held: Held) -> bool {
        self.shortcut.read().unwrap().as_ref().is_some_and(|s| s.matches(code, held))
    }

    /// Whether key presses currently make a sound.
    pub fn is_audible(&self) -> bool {
        let s = *self.settings.read().unwrap();
        s.enabled && !(s.mute_on_mic && self.mic_active.load(Ordering::Relaxed))
    }

    /// Which sound (if any) a key event plays, given the current settings.
    fn choose(&self, code: &str, seed: u16, down: bool) -> Option<(Arc<SoundPack>, Slice, PlaySettings)> {
        let s = *self.settings.read().unwrap();
        if !self.is_audible() || s.gain <= 0.0 || (!down && !s.keyup_sounds) {
            return None;
        }
        let pack = self.pack.read().unwrap().clone()?;
        let sound = pack.sound_for(code, seed);
        if down {
            return Some((pack, sound.down, s));
        }
        match sound.up {
            Some(up) => Some((pack, up, s)),
            // The pack has no release sound for this key: borrow the built-in one.
            None if s.fill_release_sounds => {
                let fallback = self.fallback.clone()?;
                let up = fallback.sound_for(code, seed).up?;
                Some((fallback, up, s))
            }
            None => None,
        }
    }

    /// Called from input threads. `code` is a web-style key code (e.g. `KeyA`).
    pub fn key(&self, code: &str, seed: u16, down: bool) {
        let Some((pack, slice, s)) = self.choose(code, seed, down) else { return };
        // The pack's `recommended_volume` is not applied.
        let gain = s.gain;
        let clip = Clip::new(&pack.buffers[slice.buffer], slice, gain, s.max_duration_ms);
        let length = clip.total_duration().unwrap_or_default();
        self.play(clip, pack.random_pitch, length);
    }

    fn play(&self, clip: Clip, random: bool, length: Duration) {
        let mut out = self.output.lock().unwrap();
        if out.is_none() {
            let started = Instant::now();
            match DeviceSinkBuilder::open_default_sink() {
                Ok(mut sink) => {
                    sink.log_on_drop(false);
                    log::debug!("audio output opened in {:?}", started.elapsed());
                    self.open_failed.store(false, Ordering::Relaxed);
                    *out = Some(Output { sink, busy_until: Instant::now() });
                }
                Err(e) => {
                    if !self.open_failed.swap(true, Ordering::Relaxed) {
                        log::error!("opening audio output: {e}");
                    }
                    return;
                }
            }
        }
        let o = out.as_mut().expect("opened above");
        o.busy_until = o.busy_until.max(Instant::now() + length);
        if random {
            o.sink.mixer().add(clip.speed(random_pitch()));
        } else {
            o.sink.mixer().add(clip);
        }
        self.output_changed.notify_one();
    }

    /// Play a sample keystroke (used when settings change, so the user hears the result).
    pub fn preview(&self) {
        self.key("KeyA", 0, true);
    }

    /// Would this key event make a sound right now? (for tests elsewhere)
    #[cfg(test)]
    pub(crate) fn would_play(&self, code: &str, seed: u16, down: bool) -> bool {
        self.choose(code, seed, down).is_some()
    }

    #[cfg(test)]
    fn output_open(&self) -> bool {
        self.output.lock().unwrap().is_some()
    }
}

/// A playback-speed factor in roughly ±5%, for packs with `random_pitch`.
fn random_pitch() -> f32 {
    use std::sync::atomic::AtomicU64;
    static STATE: AtomicU64 = AtomicU64::new(0x2545_f491_4f6c_dd1d);
    // xorshift64*: plenty for jitter, no extra dependency.
    let mut x = STATE.load(Ordering::Relaxed);
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    STATE.store(x, Ordering::Relaxed);
    let unit = (x.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32 / (1u64 << 24) as f32;
    0.95 + unit * 0.10
}

/// A slice of a decoded soundpack buffer, with gain and an optional length cap.
struct Clip {
    samples: Arc<[f32]>,
    pos: usize,
    end: usize,
    fade_start: usize,
    gain: f32,
    channels: ChannelCount,
    sample_rate: SampleRate,
}

const FADE_MS: usize = 8;

impl Clip {
    fn new(buf: &Buffer, slice: Slice, gain: f32, max_ms: u32) -> Self {
        let ch = buf.channels.get() as usize;
        let rate = buf.sample_rate.get() as usize;
        let mut end = slice.end;
        let mut fade_start = end;
        if max_ms > 0 {
            let cap = slice.start + max_ms as usize * rate / 1000 * ch;
            if cap < end {
                end = cap;
                // Short fade-out to avoid a click when truncating.
                let fade = (FADE_MS * rate / 1000 * ch).min(end - slice.start);
                fade_start = end - fade;
            }
        }
        Self {
            samples: buf.samples.clone(),
            pos: slice.start,
            end,
            fade_start,
            gain,
            channels: buf.channels,
            sample_rate: buf.sample_rate,
        }
    }
}

impl Iterator for Clip {
    type Item = Sample;
    fn next(&mut self) -> Option<Sample> {
        if self.pos >= self.end {
            return None;
        }
        let mut g = self.gain;
        if self.pos >= self.fade_start {
            g *= (self.end - self.pos) as f32 / (self.end - self.fade_start) as f32;
        }
        let v = self.samples[self.pos] * g;
        self.pos += 1;
        Some(v as Sample)
    }
}

impl Source for Clip {
    fn current_span_len(&self) -> Option<usize> {
        Some(self.end - self.pos)
    }
    fn channels(&self) -> ChannelCount {
        self.channels
    }
    fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }
    fn total_duration(&self) -> Option<Duration> {
        let frames = (self.end - self.pos) / self.channels.get() as usize;
        Some(Duration::from_secs_f64(
            frames as f64 / self.sample_rate.get() as f64,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::num::NonZero;

    /// 1 kHz mono buffer of 1.0s, 1 second long.
    fn buffer() -> Buffer {
        Buffer {
            samples: vec![1.0f32; 1000].into(),
            channels: NonZero::new(1).unwrap(),
            sample_rate: NonZero::new(1000).unwrap(),
        }
    }

    fn slice(start: usize, end: usize) -> Slice {
        Slice { buffer: 0, start, end }
    }

    #[test]
    fn clip_plays_the_slice_with_gain() {
        let out: Vec<f32> = Clip::new(&buffer(), slice(100, 200), 0.5, 0).collect();
        assert_eq!(out.len(), 100);
        assert!(out.iter().all(|v| (*v - 0.5).abs() < 1e-6));
    }

    #[test]
    fn max_duration_truncates_with_fade_out() {
        let clip = Clip::new(&buffer(), slice(0, 500), 1.0, 50);
        assert_eq!(clip.total_duration(), Some(Duration::from_millis(50)));
        let out: Vec<f32> = clip.collect();
        assert_eq!(out.len(), 50);
        assert_eq!(out[0], 1.0);
        assert!(out[49] < 0.2, "fades to near silence, got {}", out[49]);
        assert!(out.windows(2).skip(42).all(|w| w[1] <= w[0]), "monotonic fade");
    }

    #[test]
    fn max_duration_longer_than_slice_changes_nothing() {
        let out: Vec<f32> = Clip::new(&buffer(), slice(0, 30), 1.0, 500).collect();
        assert_eq!(out.len(), 30);
        assert!(out.iter().all(|v| *v == 1.0), "no fade when not truncated");
    }

    #[test]
    fn volume_curve() {
        let cfg = |volume| Config { volume, ..Config::default() };
        assert_eq!(PlaySettings::from(&cfg(0)).gain, 0.0);
        assert_eq!(PlaySettings::from(&cfg(100)).gain, 1.0);
        // Linear amplitude.
        assert!((PlaySettings::from(&cfg(50)).gain - 0.5).abs() < 1e-6);
        assert!((PlaySettings::from(&cfg(30)).gain - 0.3).abs() < 1e-6);
    }

    #[test]
    fn mic_mutes_only_when_enabled() {
        let engine = Engine::new(&Config::default());
        assert!(engine.is_audible());
        engine.set_mic_active(true);
        assert!(!engine.is_audible(), "mute_on_mic is on by default");
        engine.apply_config(&Config { mute_on_mic: false, ..Config::default() });
        assert!(engine.is_audible());
        engine.apply_config(&Config { enabled: false, ..Config::default() });
        engine.set_mic_active(false);
        assert!(!engine.is_audible());
    }

    #[test]
    fn muted_engine_never_opens_the_audio_device() {
        let engine = Engine::new(&Config { enabled: false, ..Config::default() });
        engine.set_pack(Some(Arc::new(crate::soundpack::SoundPack::builtin().unwrap())));
        engine.key("KeyA", 0, true);
        assert!(!engine.output_open());
    }

    #[test]
    fn mute_shortcut_follows_config() {
        let engine = Engine::new(&Config::default());
        let ca = Held { ctrl: true, alt: true, ..Held::default() };
        assert!(engine.is_mute_shortcut("KeyM", ca));
        engine.apply_config(&Config { mute_shortcut: "Super+F9".into(), ..Config::default() });
        assert!(!engine.is_mute_shortcut("KeyM", ca));
        assert!(engine.is_mute_shortcut("F9", Held { sup: true, ..Held::default() }));
        engine.apply_config(&Config { mute_hotkey: false, ..Config::default() });
        assert!(!engine.is_mute_shortcut("KeyM", ca), "disabled");
    }

    #[test]
    fn release_sounds_play_only_when_enabled_and_available() {
        let builtin = Arc::new(crate::soundpack::SoundPack::builtin().unwrap());
        let engine = Engine::new(&Config { keyup_sounds: false, ..Config::default() });
        engine.set_pack(Some(builtin.clone()));
        assert!(engine.choose("KeyA", 0, true).is_some(), "press plays");
        assert!(engine.choose("KeyA", 0, false).is_none(), "release sounds switched off");

        engine.apply_config(&Config::default()); // on by default
        let (_, up, _) = engine.choose("KeyA", 0, false).expect("built-in pack has release sounds");
        let (_, down, _) = engine.choose("KeyA", 0, true).unwrap();
        assert_ne!(up, down, "release is a different sound");

        // A pack without release sounds (like Creamy thingy) borrows the built-in
        // release by default, and stays silent on key up when that's switched off.
        let spec = crate::soundpack::spec::parse(r#"{"audio_file":"a.wav","definitions":{"KeyA":{"timing":[[0,10]]}}}"#).unwrap();
        let press_only = Arc::new(crate::soundpack::SoundPack::from_spec(spec, |_| Ok(crate::soundpack::tests::wav(50))).unwrap());
        engine.set_pack(Some(press_only.clone()));
        assert!(engine.choose("KeyA", 0, true).is_some());
        let (from, _, _) = engine.choose("KeyA", 0, false).expect("filled in from the built-in sound");
        assert_eq!(from.name, crate::soundpack::BUILTIN_NAME);
        let (from, _, _) = engine.choose("KeyA", 0, true).unwrap();
        assert!(Arc::ptr_eq(&from, &press_only), "presses still come from the pack");
        engine.apply_config(&Config { fill_release_sounds: false, ..Config::default() });
        assert!(engine.choose("KeyA", 0, false).is_none(), "no fill-in when switched off");
        engine.apply_config(&Config { keyup_sounds: false, ..Config::default() });
        assert!(engine.choose("KeyA", 0, false).is_none(), "no release at all when release sounds are off");
        engine.apply_config(&Config::default());

        // A Mechvibes v2 pack with a second timing segment plays it on key up.
        let spec = crate::soundpack::spec::parse(
            r#"{"audio_file":"a.wav","definitions":{"KeyA":{"timing":[[0,10],[20,30]]}}}"#,
        )
        .unwrap();
        let with_release = crate::soundpack::SoundPack::from_spec(spec, |_| Ok(crate::soundpack::tests::wav(50))).unwrap();
        engine.set_pack(Some(Arc::new(with_release)));
        let (_, up, _) = engine.choose("KeyA", 0, false).unwrap();
        assert_eq!((up.start, up.end), (20, 30));
    }

    #[test]
    fn sound_length_setting_reaches_playback() {
        let engine = Engine::new(&Config::default());
        engine.set_pack(Some(Arc::new(crate::soundpack::SoundPack::builtin().unwrap())));
        let clip_ms = |engine: &Engine| {
            let (pack, slice, s) = engine.choose("KeyA", 0, true).unwrap();
            let clip = Clip::new(&pack.buffers[slice.buffer], slice, s.gain, s.max_duration_ms);
            clip.total_duration().unwrap().as_secs_f64() * 1000.0
        };
        let full = clip_ms(&engine);
        assert!(full > 60.0, "full sample by default ({full} ms)");
        engine.apply_config(&Config { max_duration_ms: 40, ..Config::default() });
        assert!((clip_ms(&engine) - 40.0).abs() < 0.1, "cut to 40 ms");
    }

    #[test]
    fn random_pitch_stays_in_range() {
        for _ in 0..1000 {
            let p = random_pitch();
            assert!((0.95..=1.05).contains(&p), "{p}");
        }
    }
}
