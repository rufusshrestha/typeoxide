//! The built-in sound, synthesized in code (no third-party audio is shipped).
//!
//! A keystroke is modelled as band-limited noise in 23 one-third-octave bands
//! (100 Hz – 16 kHz). Each band has its own level, onset delay and decay time:
//! high bands give the instant, short "click", low bands start a few ms later and
//! ring longer (the "thock"). Before the hit comes a quiet pre-onset scrape (the
//! key travelling). Press sounds are a single hit; the spring/stabiliser rattle is
//! part of the release sound, so it's heard when the key comes back up, never
//! while it's held.
//!
//! The parameter tables were fitted by closed-loop calibration (render, measure each
//! band's level, delay and decay with a filter bank, adjust, repeat) against
//! measurements of a creamy, lubed mechanical keyboard: one model per brightness
//! group of its keys, so variants differ the way real keys do. On top of that the
//! sound is made warmer, variants get subtle pitch offsets, and large keys get a
//! deeper resonant thunk that swells in with the click. Only measured numbers are
//! used, never recorded audio.
//! Rendering is deterministic.

pub const RATE: u32 = 48_000;

/// Number of variants for regular keys (measured brightness groups, plus pitch, noise and level).
pub const VARIANTS: usize = 12;

const NBANDS: usize = 23;
/// Silence + pre-onset before the hit, and length after it.
const LEAD_MS: f64 = 6.0;
const LEN_MS: f64 = 60.0;
/// Steepness of the synthesis band filters (three cascaded band-passes of this Q).
const BAND_Q: f64 = 3.0;

struct Model {
    /// Relative level per band (dB).
    gain_db: [f64; NBANDS],
    /// Time from the hit to the band's peak (ms).
    delay_ms: [f64; NBANDS],
    /// Amplitude decay time constant after the peak (ms).
    tau_ms: [f64; NBANDS],
    /// Pre-onset scrape level (dB) and length (ms).
    pre_db: f64,
    pre_ms: f64,
    /// Peak 0.5 ms RMS of the result (dBFS).
    peak_dbfs: f64,
}

/// Regular keys: one model per brightness group of the measured keyboard (darkest first).
const REGULAR: [Model; VARIANTS] = [
    // variant 0: 7 keys, centroid 615-1583 Hz
    Model {
        gain_db: [-10.3, -11.2, -13.7, -14.6, -12.6, -11.7, -11.2, -8.8, -6.4, -6.2, -7.6, -8.6, -7.2, -5.8, -9.0, -18.6, -28.2, -33.5, -36.6, -40.1, -43.3, -45.0, -45.0],
        delay_ms: [0.0, 0.0, 0.0, 0.0, 0.2, 2.2, 6.8, 7.6, 3.5, 0.7, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        tau_ms: [24.0, 28.7, 24.8, 16.6, 12.0, 5.1, 2.0, 1.1, 0.8, 0.8, 1.1, 1.2, 1.1, 1.1, 1.0, 0.9, 1.0, 1.3, 1.7, 3.0, 5.8, 7.2, 7.0],
        pre_db: -15.6, pre_ms: 5.0, peak_dbfs: -29.1,
    },
    // variant 1: 7 keys, centroid 1595-1711 Hz
    Model {
        gain_db: [-26.3, -28.5, -30.8, -31.1, -28.9, -24.6, -19.7, -16.3, -15.0, -14.0, -11.6, -9.5, -8.6, -9.0, -13.2, -22.4, -32.4, -37.3, -39.6, -42.5, -44.9, -45.0, -45.0],
        delay_ms: [13.0, 13.0, 13.0, 11.3, 8.1, 4.5, 2.3, 1.3, 0.9, 0.6, 0.4, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        tau_ms: [30.0, 30.0, 26.7, 15.0, 7.8, 4.5, 2.9, 1.9, 1.5, 1.3, 1.3, 1.4, 1.2, 1.1, 1.0, 0.9, 0.8, 0.8, 0.8, 0.8, 0.8, 0.8, 0.8],
        pre_db: -23.9, pre_ms: 5.0, peak_dbfs: -20.5,
    },
    // variant 2: 7 keys, centroid 1712-1766 Hz
    Model {
        gain_db: [-37.6, -38.1, -37.9, -34.7, -30.1, -25.4, -21.4, -18.0, -14.5, -10.6, -6.8, -3.6, -2.2, -3.5, -8.8, -19.4, -29.5, -34.8, -37.1, -40.8, -44.8, -45.0, -45.0],
        delay_ms: [13.0, 13.0, 9.5, 5.9, 2.5, 0.4, 0.0, 0.1, 0.2, 0.3, 0.2, 0.0, 0.0, 0.0, 0.0, 0.1, 0.2, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0],
        tau_ms: [23.0, 20.7, 23.1, 22.3, 18.8, 11.7, 5.7, 2.7, 1.5, 1.3, 1.2, 1.2, 1.2, 1.1, 1.0, 1.1, 1.3, 1.4, 1.5, 1.6, 1.7, 1.7, 1.6],
        pre_db: -24.8, pre_ms: 5.0, peak_dbfs: -18.5,
    },
    // variant 3: 6 keys, centroid 1772-1823 Hz
    Model {
        gain_db: [-24.8, -26.9, -29.6, -29.7, -27.0, -23.1, -20.5, -19.6, -18.6, -16.0, -11.3, -6.7, -5.2, -6.4, -11.1, -20.5, -30.0, -34.5, -36.6, -40.1, -43.8, -45.0, -45.0],
        delay_ms: [13.0, 12.2, 7.8, 6.4, 6.2, 5.3, 4.4, 3.3, 2.0, 1.1, 0.7, 0.5, 0.3, 0.2, 0.2, 0.1, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        tau_ms: [30.0, 30.0, 30.0, 26.7, 18.5, 9.9, 5.2, 2.2, 1.3, 1.2, 1.1, 1.2, 1.2, 1.2, 1.1, 1.2, 1.4, 1.4, 1.3, 1.3, 1.3, 1.3, 1.2],
        pre_db: -28.0, pre_ms: 5.0, peak_dbfs: -18.1,
    },
    // variant 4: 7 keys, centroid 1828-1856 Hz
    Model {
        gain_db: [-27.3, -31.7, -35.9, -35.6, -32.7, -28.9, -25.3, -23.4, -22.0, -19.3, -15.1, -11.0, -8.4, -8.7, -12.8, -22.0, -32.5, -38.8, -42.0, -44.2, -45.0, -45.0, -45.0],
        delay_ms: [13.0, 13.0, 9.4, 7.6, 6.5, 5.4, 4.0, 2.4, 1.0, 0.3, 0.1, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        tau_ms: [29.0, 30.0, 30.0, 20.2, 11.2, 6.5, 4.6, 3.5, 2.7, 1.9, 1.5, 1.3, 1.2, 1.2, 1.0, 0.9, 0.8, 0.9, 0.9, 0.9, 0.8, 0.8, 0.8],
        pre_db: -23.6, pre_ms: 5.0, peak_dbfs: -19.4,
    },
    // variant 5: 7 keys, centroid 1872-1896 Hz
    Model {
        gain_db: [-26.1, -28.4, -29.8, -28.7, -26.2, -24.7, -22.9, -20.8, -18.6, -15.6, -12.0, -9.4, -7.4, -6.2, -9.4, -17.4, -27.0, -33.1, -36.5, -39.3, -42.1, -44.9, -45.0],
        delay_ms: [13.0, 12.2, 7.5, 6.9, 8.1, 6.9, 3.8, 1.4, 0.3, 0.1, 0.5, 0.6, 0.3, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        tau_ms: [28.9, 30.0, 30.0, 20.4, 10.0, 5.2, 2.7, 1.6, 1.5, 1.4, 1.3, 1.3, 1.2, 1.1, 1.0, 1.0, 0.9, 1.0, 1.0, 1.0, 1.0, 1.1, 1.1],
        pre_db: -29.0, pre_ms: 5.0, peak_dbfs: -17.5,
    },
    // variant 6: 7 keys, centroid 1897-1923 Hz
    Model {
        gain_db: [-31.2, -33.4, -35.3, -34.3, -31.7, -28.8, -25.4, -23.3, -21.6, -19.4, -16.1, -12.0, -8.4, -7.4, -12.2, -23.1, -34.0, -39.9, -42.6, -45.0, -45.0, -45.0, -45.0],
        delay_ms: [13.0, 13.0, 11.5, 10.9, 10.0, 6.7, 4.2, 2.4, 0.9, 0.2, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        tau_ms: [30.0, 30.0, 29.2, 16.5, 11.6, 6.4, 3.1, 2.4, 2.1, 1.6, 1.4, 1.2, 1.1, 1.1, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.9, 0.8, 0.8],
        pre_db: -24.2, pre_ms: 5.0, peak_dbfs: -19.2,
    },
    // variant 7: 7 keys, centroid 1930-1964 Hz
    Model {
        gain_db: [-28.9, -30.4, -33.4, -35.2, -34.3, -31.6, -28.6, -26.5, -24.6, -21.5, -17.0, -12.3, -8.6, -7.4, -11.6, -21.4, -31.7, -37.1, -40.4, -43.6, -45.0, -45.0, -45.0],
        delay_ms: [13.0, 13.0, 13.0, 13.0, 13.0, 10.7, 6.9, 3.6, 1.3, 0.3, 0.1, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        tau_ms: [30.0, 30.0, 30.0, 15.4, 11.1, 8.0, 4.5, 2.8, 2.2, 1.7, 1.3, 1.1, 1.1, 1.0, 0.8, 0.8, 1.0, 1.1, 1.1, 1.1, 1.2, 1.1, 1.0],
        pre_db: -23.6, pre_ms: 5.0, peak_dbfs: -19.7,
    },
    // variant 8: 7 keys, centroid 1964-1988 Hz
    Model {
        gain_db: [-32.2, -32.4, -31.8, -30.2, -28.4, -26.1, -23.8, -22.4, -21.0, -19.0, -15.6, -10.6, -6.1, -4.3, -7.7, -17.2, -27.9, -34.6, -37.9, -40.7, -43.7, -45.0, -45.0],
        delay_ms: [13.0, 13.0, 8.6, 6.4, 6.0, 4.6, 3.6, 2.0, 0.8, 0.1, 0.0, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        tau_ms: [30.0, 30.0, 28.7, 22.9, 15.9, 10.2, 5.0, 3.2, 2.6, 2.1, 1.8, 1.4, 1.2, 1.0, 0.9, 0.8, 0.9, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
        pre_db: -21.7, pre_ms: 5.0, peak_dbfs: -18.8,
    },
    // variant 9: 6 keys, centroid 1995-2004 Hz
    Model {
        gain_db: [-25.0, -27.6, -30.5, -30.5, -27.3, -23.6, -20.2, -18.5, -18.8, -18.2, -16.0, -12.3, -7.4, -6.0, -9.9, -17.4, -25.7, -29.8, -32.8, -37.2, -41.7, -45.0, -45.0],
        delay_ms: [13.0, 13.0, 12.5, 9.7, 6.7, 3.1, 1.1, 0.2, 0.0, 0.0, 0.1, 0.2, 0.2, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        tau_ms: [18.0, 13.9, 8.7, 7.8, 5.4, 4.1, 2.7, 1.8, 1.7, 1.3, 1.3, 1.4, 1.2, 1.0, 1.0, 1.0, 1.0, 1.1, 1.2, 1.2, 1.2, 1.2, 1.2],
        pre_db: -20.9, pre_ms: 5.0, peak_dbfs: -16.3,
    },
    // variant 10: 7 keys, centroid 2007-2026 Hz
    Model {
        gain_db: [-28.4, -30.0, -32.2, -31.9, -30.4, -28.7, -26.6, -25.1, -23.9, -21.4, -17.4, -13.2, -9.9, -8.1, -10.7, -20.0, -30.6, -35.9, -38.5, -41.8, -45.0, -45.0, -45.0],
        delay_ms: [12.4, 12.1, 11.3, 12.5, 12.1, 9.5, 6.3, 3.5, 1.7, 0.9, 0.6, 0.5, 0.3, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        tau_ms: [30.0, 24.4, 19.8, 18.4, 11.2, 5.6, 2.8, 1.6, 1.2, 1.3, 1.3, 1.3, 1.2, 1.1, 0.9, 0.8, 0.9, 0.9, 1.0, 1.1, 1.2, 1.2, 1.0],
        pre_db: -24.3, pre_ms: 5.0, peak_dbfs: -17.3,
    },
    // variant 11: 7 keys, centroid 2035-2103 Hz
    Model {
        gain_db: [-40.5, -39.3, -37.4, -34.2, -31.9, -30.0, -27.0, -24.8, -23.1, -20.0, -16.6, -14.0, -10.7, -7.4, -9.6, -19.4, -31.0, -37.4, -40.3, -43.5, -45.0, -45.0, -45.0],
        delay_ms: [13.0, 13.0, 13.0, 9.4, 6.5, 3.4, 1.9, 0.9, 0.2, 0.1, 0.2, 0.3, 0.1, 0.0, 0.1, 0.2, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        tau_ms: [30.0, 30.0, 30.0, 22.9, 22.7, 20.4, 10.4, 5.3, 3.0, 1.8, 1.2, 1.1, 1.2, 1.0, 0.9, 0.8, 0.8, 1.0, 1.1, 1.1, 1.1, 1.1, 1.1],
        pre_db: -22.8, pre_ms: 5.0, peak_dbfs: -18.2,
    },
];
/// Large stabilised keys (Space, Enter, Backspace, Shift, Caps Lock), as measured.
/// The deeper thunk is added on top (see [`render`]).
const LARGE: Model = Model {
    gain_db: [-31.7, -32.5, -33.1, -32.5, -29.2, -28.5, -27.4, -24.8, -21.7, -18.4, -14.7, -11.3, -9.0, -8.5, -13.2, -24.1, -34.9, -40.7, -43.4, -45.0, -45.0, -45.0, -45.0],
    delay_ms: [13.0, 13.0, 13.0, 11.3, 9.8, 7.5, 4.1, 1.7, 0.5, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    tau_ms: [30.0, 22.8, 8.2, 5.1, 5.8, 8.2, 4.9, 2.6, 1.7, 1.4, 1.3, 1.2, 1.0, 0.9, 0.8, 1.0, 1.3, 1.3, 1.3, 1.3, 1.3, 1.3, 1.2],
    pre_db: -22.7, pre_ms: 5.0, peak_dbfs: -17.4,
};

// --- Design adjustments on top of the measured models -------------------------

/// Subtle pitch differences between variants (band-frequency scale, within ±4 %).
const VARIANT_PITCH: [f64; VARIANTS] = [1.0, 0.97, 1.03, 0.985, 1.015, 0.96, 1.04, 0.99, 1.01, 0.975, 1.025, 1.0];
/// Longest delay between the click and a band's peak (ms).
const BODY_DELAY_MAX_MS: f64 = 3.0;

/// Small level differences between variants (dB).
const VARIANT_LEVEL_DB: [f64; VARIANTS] = [0.0, -1.0, 0.8, -0.4, 1.2, -0.8, 0.4, -1.4, 1.0, -0.2, 0.6, -0.6];
/// Pre-travel scrape is softened by this much (dB): it reads as hiss when synthesized.
const SCRAPE_DB: f64 = -3.0;

/// A little more body than the measured keyboard (per band, dB).
fn warmth_db(fc: f64) -> f64 {
    if (150.0..=500.0).contains(&fc) { 1.5 } else { 0.0 }
}

/// Less bright than the measured keyboard: a high shelf on the mixed sound
/// (corner Hz, gain dB). Applied to the sum, so it also tames spill-over from
/// the strong 2 kHz click into the bands above it.
const WARM_SHELF: (f64, f64) = (2000.0, -10.0);

/// RBJ high-shelf filter (shelf slope 1), applied in place.
fn high_shelf(samples: &mut [f64], fc: f64, gain_db: f64) {
    let a = 10f64.powf(gain_db / 40.0);
    let w0 = std::f64::consts::TAU * fc / RATE as f64;
    let (cos, alpha) = (w0.cos(), w0.sin() / 2.0 * std::f64::consts::SQRT_2);
    let sq = 2.0 * a.sqrt() * alpha;
    let b0 = a * ((a + 1.0) + (a - 1.0) * cos + sq);
    let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos);
    let b2 = a * ((a + 1.0) + (a - 1.0) * cos - sq);
    let a0 = (a + 1.0) - (a - 1.0) * cos + sq;
    let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos);
    let a2 = (a + 1.0) - (a - 1.0) * cos - sq;
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    for s in samples.iter_mut() {
        let x = *s;
        let y = (b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2) / a0;
        x2 = x1;
        x1 = x;
        y2 = y1;
        y1 = y;
        *s = y;
    }
}

/// Extra low end for large keys (dB): +8 dB up to 250 Hz, fading out by 500 Hz.
fn thunk_db(fc: f64) -> f64 {
    8.0 * (1.0 - ((fc / 250.0).log2().clamp(0.0, 1.0)))
}

/// Damped resonances added to large keys: (start Hz, end Hz, level dB vs. the click, decay ms).
/// A falling 140 -> 115 Hz "thunk" and the stabiliser's ~300 Hz tone.
const LARGE_MODES: [(f64, f64, f64, f64); 2] = [(140.0, 115.0, -6.0, 24.0), (305.0, 300.0, -15.0, 28.0)];

/// Small deterministic PRNG (xorshift64*), so the sound is identical on every run.
struct Rng(u64);

impl Rng {
    /// Uniform in [-1, 1).
    fn signed(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        ((x.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11) as f64) / (1u64 << 53) as f64 * 2.0 - 1.0
    }
}

/// RBJ band-pass biquad (0 dB peak gain).
struct Biquad {
    b0: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl Biquad {
    fn bandpass(fc: f64, q: f64) -> Self {
        let w0 = std::f64::consts::TAU * fc / RATE as f64;
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            b2: -alpha / a0,
            a1: -2.0 * w0.cos() / a0,
            a2: (1.0 - alpha) / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn run(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.b2 * self.x2 - self.a1 * self.y1 - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

fn band_centre(b: usize) -> f64 {
    100.0 * 2f64.powf(b as f64 / 3.0)
}

fn db_to_amp(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// How one clip deviates from its measured model.
struct Style {
    seed: u64,
    level_db: f64,
    pitch: f64,
    large: bool,
    /// The key coming back up: lighter, higher, shorter, no scrape or thunk.
    release: bool,
}

/// Key-up sound relative to the press: level (dB), pitch factor, decay factor.
const RELEASE: (f64, f64, f64) = (-11.0, 1.22, 0.55);

/// Spring / stabiliser rattle after the release tick: number of ticks, window
/// (ms after the release), and the first tick's level relative to the release (dB).
/// Each later tick is quieter. Large keys rattle longer.
const RATTLE: (usize, f64, f64) = (3, 24.0, -8.0);
const RATTLE_LARGE: (usize, f64, f64) = (5, 34.0, -7.0);

/// The rattle ticks of a release, as (ms after release, amplitude), in time order.
fn rattle_ticks(seed: u64, large: bool) -> Vec<(f64, f64)> {
    let (count, window, first_db) = if large { RATTLE_LARGE } else { RATTLE };
    let mut rng = Rng(seed ^ 0x5eed_0a77_1e00_0001);
    let mut times: Vec<f64> = (0..count).map(|_| 4.0 + (window - 4.0) * (0.5 + 0.5 * rng.signed())).collect();
    times.sort_by(f64::total_cmp);
    times.iter().enumerate().map(|(k, &t)| (t, db_to_amp(first_db - 4.0 * k as f64 + 1.5 * rng.signed()))).collect()
}

fn render(m: &Model, st: &Style) -> Vec<f32> {
    let seed = st.seed;
    let n = ((LEAD_MS + LEN_MS) / 1000.0 * RATE as f64) as usize;
    let mut out = vec![0.0f64; n];

    let pre_amp = if st.release { 0.0 } else { db_to_amp(m.pre_db + SCRAPE_DB) };
    let large = st.large && !st.release;
    // The rattle belongs to the key springing back up: only in release sounds.
    let ticks = if st.release { rattle_ticks(seed, st.large) } else { Vec::new() };

    for b in 0..NBANDS {
        let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15).wrapping_add(b as u64 * 7919 + 1));
        let fc = band_centre(b);
        let pitch = if st.release { st.pitch * RELEASE.1 } else { st.pitch };
        let mut filters = [0; 3].map(|_| Biquad::bandpass(fc * pitch, BAND_Q));
        let extra = warmth_db(fc) + if large { thunk_db(fc) } else { 0.0 };
        // A release is a light tick: much less low body.
        let thin = if st.release { -12.0 * (1.0 - (fc / 500.0).log2().clamp(0.0, 1.0)) } else { 0.0 };
        let gain = db_to_amp(m.gain_db[b] + extra + thin);
        let tau = if large && fc <= 250.0 { m.tau_ms[b] * 1.8 } else { m.tau_ms[b] };
        let tau = if st.release { (tau * RELEASE.2).max(0.5) } else { tau };
        // The body follows straight on from the click (at most 3 ms later), so there is
        // no dip-then-swell that could be heard as a second click.
        let delay = m.delay_ms[b].min(BODY_DELAY_MAX_MS) * if st.release { 0.4 } else { 1.0 };
        let attack = delay.max(0.25);
        // A rattle tick: sharp onset, very short decay.
        let tick_tau = tau.min(1.5);
        let tick = |t: f64| if t < 0.0 { 0.0 } else if t < 0.15 { t / 0.15 } else { (-(t - 0.15) / tick_tau).exp() };
        for (i, o) in out.iter_mut().enumerate() {
            let t = i as f64 / RATE as f64 * 1000.0 - LEAD_MS; // ms relative to the hit
            let x = filters.iter_mut().fold(rng.signed(), |x, f| f.run(x));
            let mut env = if t < -m.pre_ms {
                0.0
            } else if t < 0.0 {
                pre_amp * ((t + m.pre_ms) / m.pre_ms).powi(2)
            } else if t < attack {
                (0.5 - 0.5 * (std::f64::consts::PI * t / attack).cos()).max(pre_amp)
            } else {
                (-(t - attack) / tau).exp()
            };
            for &(tick_t, amp) in &ticks {
                env += amp * tick(t - tick_t);
            }
            *o += x * gain * env;
        }
    }

    high_shelf(&mut out, WARM_SHELF.0, WARM_SHELF.1);

    let peak_rms = |v: &[f64]| {
        v.chunks(RATE as usize / 2000)
            .map(|c| c.iter().map(|x| x * x).sum::<f64>() / c.len() as f64)
            .fold(0.0, f64::max)
            .max(1e-20)
            .sqrt()
    };
    if large {
        // Resonant thunk: damped sines relative to the click's level.
        let click = peak_rms(&out);
        for &(f0, f1, level_db, decay_ms) in &LARGE_MODES {
            let amp = click * db_to_amp(level_db) * std::f64::consts::SQRT_2;
            let mut phase = 0.0f64;
            for (i, o) in out.iter_mut().enumerate() {
                let t = i as f64 / RATE as f64 * 1000.0 - LEAD_MS; // starts with the click
                if t < 0.0 {
                    continue;
                }
                let hz = f1 + (f0 - f1) * (-t / 6.0).exp();
                phase += std::f64::consts::TAU * hz / RATE as f64;
                // Smooth swell (raised cosine over 6 ms): depth, not a second strike.
                let attack = if t < 6.0 { 0.5 - 0.5 * (std::f64::consts::PI * t / 6.0).cos() } else { 1.0 };
                *o += amp * attack * (-t / decay_ms).exp() * phase.sin();
            }
        }
    }

    // Fade the last 3 ms to exactly zero.
    let fade = (0.003 * RATE as f64) as usize;
    for i in 0..fade {
        out[n - 1 - i] *= i as f64 / fade as f64;
    }
    // Normalise the loudest 0.5 ms to the measured level.
    let release_db = if st.release { RELEASE.0 } else { 0.0 };
    let k = db_to_amp(m.peak_dbfs + st.level_db + release_db) / peak_rms(&out);
    out.iter().map(|x| (x * k) as f32).collect()
}

/// Sample ranges of one key's press and release sounds.
#[derive(Debug, Clone, Copy)]
pub struct Pair {
    pub press: (usize, usize),
    pub release: (usize, usize),
}

pub struct Rendered {
    /// Mono samples at [`RATE`].
    pub samples: Vec<f32>,
    /// The regular-key variants.
    pub regular: [Pair; VARIANTS],
    /// The large-key sound.
    pub large: Pair,
}

/// Render every variant into one buffer (a few milliseconds of CPU at startup).
pub fn render_all() -> Rendered {
    let mut samples = Vec::new();
    let mut push = |clip: Vec<f32>| {
        let start = samples.len();
        samples.extend(clip);
        (start, samples.len())
    };
    let mut pair = |m: &Model, st: Style| {
        let press = push(render(m, &st));
        let release = push(render(m, &Style { release: true, seed: st.seed + 500, ..st }));
        Pair { press, release }
    };
    let regular = std::array::from_fn(|i| {
        let st = Style { seed: 1000 + i as u64, level_db: VARIANT_LEVEL_DB[i], pitch: VARIANT_PITCH[i], large: false, release: false };
        pair(&REGULAR[i], st)
    });
    let large = pair(&LARGE, Style { seed: 2000, level_db: 0.0, pitch: 1.0, large: true, release: false });
    Rendered { samples, regular, large }
}

/// Keys that get the deeper "stabilised key" sound.
pub fn is_large_key(code: &str) -> bool {
    matches!(code, "Space" | "Enter" | "NumpadEnter" | "Backspace" | "ShiftLeft" | "ShiftRight" | "CapsLock")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 0.5 ms RMS envelope in dB.
    fn envelope_db(s: &[f32]) -> Vec<f64> {
        s.chunks(RATE as usize / 2000)
            .map(|c| 10.0 * (c.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / c.len() as f64).max(1e-20).log10())
            .collect()
    }

    #[test]
    fn levels_match_the_model() {
        let r = render_all();
        for (i, pair) in r.regular.iter().enumerate() {
            let (a, b) = pair.press;
            let peak = envelope_db(&r.samples[a..b]).into_iter().fold(f64::MIN, f64::max);
            assert!((peak - (REGULAR[i].peak_dbfs + VARIANT_LEVEL_DB[i])).abs() < 0.01, "variant {i}: {peak}");
            let (c, d) = pair.release;
            let rel = envelope_db(&r.samples[c..d]).into_iter().fold(f64::MIN, f64::max);
            assert!((peak - rel - (-RELEASE.0)).abs() < 0.01, "release is {} dB quieter", -RELEASE.0);
        }
        let (a, b) = r.large.press;
        let peak = envelope_db(&r.samples[a..b]).into_iter().fold(f64::MIN, f64::max);
        assert!((peak - LARGE.peak_dbfs).abs() < 0.01);
        let (ra, rb) = r.regular[0].press;
        let regular_peak = envelope_db(&r.samples[ra..rb]).into_iter().fold(f64::MIN, f64::max);
        assert!(peak > regular_peak, "large keys are louder");
        assert!(r.samples.iter().all(|s| s.abs() < 1.0), "no clipping");
    }

    #[test]
    fn sharp_attack_and_fast_decay() {
        let r = render_all();
        let hit = (LEAD_MS * 2.0) as usize; // 0.5 ms frames
        let mut t20s = vec![];
        for &(a, b) in r.regular.iter().flat_map(|p| [&p.press, &p.release]) {
            let env = envelope_db(&r.samples[a..b]);
            let (pi, pv) = env.iter().enumerate().fold((0, f64::MIN), |m, (i, v)| if *v > m.1 { (i, *v) } else { m });
            assert!(pi.abs_diff(hit) <= 2, "peak at the hit, got frame {pi}");
            assert!(env[hit.saturating_sub(2)] < pv - 15.0, "quiet before the hit");
            let after = |db: f64| env.iter().skip(pi).position(|v| *v < pv - db).map(|n| n as f64 * 0.5);
            t20s.push(after(20.0).expect("decays 20 dB"));
            assert!(after(40.0).expect("decays 40 dB") < 40.0);
            assert_eq!(r.samples[b - 1], 0.0, "ends at zero");
            assert_eq!(r.samples[a], 0.0, "starts silent");
        }
        t20s.sort_by(f64::total_cmp);
        let median = t20s[t20s.len() / 2];
        assert!(median <= 5.0, "typical key is down 20 dB within 5 ms, got {median}");
    }

    /// A held key must not sound released: after the hit, the click band (above
    /// ~1 kHz, where clicks live) may not jump back up like a second click. The low
    /// "thock" is excluded because 1 ms windows see its individual wave cycles.
    #[test]
    fn press_sounds_have_no_second_click() {
        // 2 ms energy envelope of a 2nd-order high-pass at 1 kHz, in dB.
        let hf_env = |c: &[f32]| -> Vec<f64> {
            let w0 = std::f64::consts::TAU * 1000.0 / RATE as f64;
            let (cs, al) = (w0.cos(), w0.sin() / (2.0 * std::f64::consts::FRAC_1_SQRT_2));
            let a0 = 1.0 + al;
            let (b0, b1, b2, a1, a2) = ((1.0 + cs) / 2.0 / a0, -(1.0 + cs) / a0, (1.0 + cs) / 2.0 / a0, -2.0 * cs / a0, (1.0 - al) / a0);
            let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
            let y: Vec<f64> = c
                .iter()
                .map(|&x| {
                    let x = x as f64;
                    let v = b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
                    (x2, x1, y2, y1) = (x1, x, y1, v);
                    v
                })
                .collect();
            y.chunks(RATE as usize / 500).map(|f| 10.0 * (f.iter().map(|v| v * v).sum::<f64>() / f.len() as f64).max(1e-20).log10()).collect()
        };
        // A second click: the click band jumps >= 6 dB over the previous 2 ms window,
        // to within 20 dB of the hit.
        let second_click = |c: &[f32]| -> Option<(usize, f64)> {
            let env = hf_env(c);
            let (pk, pv) = env.iter().enumerate().fold((0, f64::MIN), |m, (i, v)| if *v > m.1 { (i, *v) } else { m });
            // Windows are 2 ms long; report milliseconds.
            (pk + 2..env.len()).find(|&i| env[i] > pv - 20.0 && env[i] - env[i - 1] >= 6.0).map(|i| ((i - pk) * 2, pv - env[i]))
        };
        let r = render_all();
        for (n, &(a, b)) in r.regular.iter().chain([&r.large]).map(|p| &p.press).enumerate() {
            if let Some((ms, below)) = second_click(&r.samples[a..b]) {
                panic!("clip {n}: second click {ms} ms after the hit, {below:.1} dB below it");
            }
        }
        // The check itself must catch a real tick (like the old rattle).
        let (a, b) = r.regular[0].press;
        let mut ticked = r.samples[a..b].to_vec();
        let at = ((LEAD_MS + 15.0) / 1000.0 * RATE as f64) as usize;
        let peak = ticked.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        for (k, x) in ticked[at..at + 48].iter_mut().enumerate() {
            *x += peak * 0.5 * (-(k as f32) / 8.0).exp() * if k % 2 == 0 { 1.0 } else { -1.0 };
        }
        assert!(second_click(&ticked).is_some(), "detector must flag an added tick");

        // Releases, on the other hand, end with the spring/stabiliser rattle.
        for (n, &(a, b)) in r.regular.iter().chain([&r.large]).map(|p| &p.release).enumerate() {
            let (ms, _) = second_click(&r.samples[a..b]).unwrap_or_else(|| panic!("release {n} has no rattle"));
            assert!((3..=36).contains(&ms), "release {n}: rattle at {ms} ms");
        }
    }

    #[test]
    fn variants_differ_and_rendering_is_deterministic() {
        let a = render_all();
        let b = render_all();
        assert_eq!(a.samples, b.samples);
        let clip = |(s, e): (usize, usize)| a.samples[s..e].to_vec();
        assert_ne!(clip(a.regular[0].press), clip(a.regular[1].press));
        assert_ne!(clip(a.regular[0].press), clip(a.regular[0].release));
    }

    /// `cargo test write_preview -- --ignored` writes `target/typeoxide-default-preview.wav`:
    /// each regular variant, then the large-key sound, twice.
    #[test]
    #[ignore]
    fn write_preview() {
        let r = render_all();
        let gap = vec![0.0f32; RATE as usize / 4];
        let mut out = Vec::new();
        for _ in 0..2 {
            for p in r.regular.iter().chain([&r.large]) {
                out.extend_from_slice(&r.samples[p.press.0..p.press.1]);
                out.extend_from_slice(&gap[..gap.len() / 2]);
                out.extend_from_slice(&r.samples[p.release.0..p.release.1]);
                out.extend_from_slice(&gap);
            }
        }
        let data: Vec<u8> = out.iter().flat_map(|s| ((s * 32767.0) as i16).to_le_bytes()).collect();
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + data.len() as u32).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(RATE.to_le_bytes());
        wav.extend((RATE * 2).to_le_bytes());
        wav.extend(2u16.to_le_bytes());
        wav.extend(16u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend((data.len() as u32).to_le_bytes());
        wav.extend(data);
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/target/typeoxide-default-preview.wav"), wav).unwrap();
    }

    /// Development aid: dump each clip as raw f32 (fixed 100 ms slots) for analysis.
    #[test]
    #[ignore]
    fn dump_variants() {
        let r = render_all();
        let slot = RATE as usize / 10;
        let mut out = Vec::new();
        for &(s, e) in r.regular.iter().chain([&r.large]).map(|p| &p.press) {
            let mut clip = r.samples[s..e].to_vec();
            clip.resize(slot, 0.0);
            out.extend(clip.iter().flat_map(|x| x.to_le_bytes()));
        }
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/target/synth-variants.f32"), out).unwrap();
    }
}
