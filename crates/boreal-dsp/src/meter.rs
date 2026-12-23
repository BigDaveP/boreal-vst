//! Level meters: the RMS for the VU needles (one-pole average of the squared
//! signal, 300 ms time constant), never the peak; and the peak for the
//! settings panel's input ladder.

/// Time constant of the average of the squared signal.
pub const RMS_TIME_CONSTANT_S: f32 = 0.3;
/// Below this mean square (-300 dB) the average is flushed to zero, so a
/// long silence never leaves it denormal (`coef * FLUSH` is still normal).
const FLUSH: f32 = 1e-30;
/// Largest squared sample counted (+300 dB).
const MAX_SQUARE: f32 = 1e30;

/// One-pole RMS meter. `push` on the audio thread, `rms` anywhere after.
#[derive(Clone, Copy, Debug)]
pub struct RmsMeter {
    /// Weight of each new squared sample: 1 - exp(-1 / (tau * sr)).
    coef: f32,
    mean_square: f32,
}

impl RmsMeter {
    /// A meter prepared for 48 kHz.
    pub fn new() -> Self {
        let mut m = Self {
            coef: 0.0,
            mean_square: 0.0,
        };
        m.prepare(48_000.0);
        m
    }

    /// Sets the sample rate and clears the average.
    pub fn prepare(&mut self, sr: f32) {
        let samples = (RMS_TIME_CONSTANT_S * sr.max(1.0)) as f64;
        self.coef = (1.0 - (-1.0 / samples).exp()) as f32;
        self.reset();
    }

    pub fn reset(&mut self) {
        self.mean_square = 0.0;
    }

    /// Audio thread: averages `x` in (no allocation). Non-finite samples
    /// count as silence; the square is capped so the average stays finite.
    pub fn push(&mut self, x: &[f32]) {
        let (c, mut ms) = (self.coef, self.mean_square);
        for &v in x {
            let sq = if v.is_finite() {
                (v * v).min(MAX_SQUARE)
            } else {
                0.0
            };
            ms += c * (sq - ms);
            if ms < FLUSH {
                ms = 0.0;
            }
        }
        self.mean_square = ms;
    }

    /// Current RMS, linear (a full-scale sine reads 0.707).
    pub fn rms(&self) -> f32 {
        self.mean_square.sqrt()
    }
}

impl Default for RmsMeter {
    fn default() -> Self {
        Self::new()
    }
}

/// How fast the peak meter falls once the signal is quieter.
pub const PEAK_FALL_DB_PER_S: f32 = 20.0;
/// Below this (-120 dB) the falling peak is flushed to zero.
const PEAK_FLUSH: f32 = 1e-6;

/// Peak meter: up at once, down at [`PEAK_FALL_DB_PER_S`]. `push` on the
/// audio thread, `peak` anywhere after.
#[derive(Clone, Copy, Debug)]
pub struct PeakMeter {
    /// Gain of the fall over one sample.
    fall: f32,
    peak: f32,
}

impl PeakMeter {
    pub fn new(sr: f32) -> Self {
        let per_sample = -f64::from(PEAK_FALL_DB_PER_S) / f64::from(sr.max(1.0));
        Self {
            fall: 10f64.powf(per_sample / 20.0) as f32,
            peak: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.peak = 0.0;
    }

    /// Audio thread: takes `x` in (no allocation). Non-finite samples count
    /// as silence, and nothing reads above full scale.
    pub fn push(&mut self, x: &[f32]) {
        let mut peak = self.peak;
        for &v in x {
            let v = if v.is_finite() { v.abs().min(1.0) } else { 0.0 };
            peak = v.max(peak * self.fall);
            if peak < PEAK_FLUSH {
                peak = 0.0;
            }
        }
        self.peak = peak;
    }

    /// Current peak, linear, 0..1.
    pub fn peak(&self) -> f32 {
        self.peak
    }
}
