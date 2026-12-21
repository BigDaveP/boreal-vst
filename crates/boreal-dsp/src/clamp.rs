//! CLAMP: noise gate. Peak detector with hysteresis, 0.2 ms attack, 10 ms hold,
//! then a release of `decay_ms` (time to fall 60 dB). No lookahead: zero latency.

use crate::Mono;
use crate::util::{Smoother, db_to_gain};

const ATTACK_MS: f32 = 0.2;
const HOLD_MS: f32 = 10.0;
/// Detector: the peak is held this long, then falls with `DETECTOR_TAU_MS`.
/// The hold bridges the half-cycles of a low note so the envelope does not ripple.
const DETECTOR_HOLD_MS: f32 = 8.0;
const DETECTOR_TAU_MS: f32 = 2.0;
/// The gate closes this far below the opening threshold.
const HYSTERESIS_DB: f32 = 6.0;
const SMOOTH_MS: f32 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ClampSettings {
    /// Opening threshold, -90..-20 dB.
    pub thresh_db: f32,
    /// Release time (60 dB fall), 5..500 ms.
    pub decay_ms: f32,
}

impl Default for ClampSettings {
    fn default() -> Self {
        Self {
            thresh_db: -60.0,
            decay_ms: 60.0,
        }
    }
}

pub struct Clamp {
    sr: f32,
    settings: ClampSettings,
    thresh: Smoother,
    release: Smoother,
    attack_coef: f32,
    detector_decay: f32,
    hold_samples: u32,
    detector_hold_samples: u32,
    env: f32,
    detector_hold: u32,
    hold: u32,
    open: bool,
    gain: f32,
}

impl Clamp {
    pub fn new() -> Self {
        let mut c = Self {
            sr: 48_000.0,
            settings: ClampSettings::default(),
            thresh: Smoother::new(SMOOTH_MS),
            release: Smoother::new(SMOOTH_MS),
            attack_coef: 0.0,
            detector_decay: 0.0,
            hold_samples: 0,
            detector_hold_samples: 0,
            env: 0.0,
            detector_hold: 0,
            hold: 0,
            open: false,
            gain: 0.0,
        };
        c.prepare(48_000.0, 0);
        c
    }

    pub fn set(&mut self, s: &ClampSettings) {
        self.settings = *s;
        self.thresh.set_target(db_to_gain(s.thresh_db));
        self.release.set_target(self.release_coef(s.decay_ms));
    }

    /// Whether the gate is currently open. For tests and the future GUI LED.
    pub fn is_open(&self) -> bool {
        self.open
    }

    fn release_coef(&self, decay_ms: f32) -> f32 {
        let n = (decay_ms.max(0.1) * 0.001 * self.sr).max(1.0);
        10f32.powf(-3.0 / n) // 60 dB over n samples
    }

    fn samples(&self, ms: f32) -> u32 {
        (ms * 0.001 * self.sr).round().max(1.0) as u32
    }
}

impl Default for Clamp {
    fn default() -> Self {
        Self::new()
    }
}

impl Mono for Clamp {
    fn prepare(&mut self, sample_rate: f32, _max_block: usize) {
        self.sr = sample_rate;
        self.attack_coef = 1.0 - (-1.0 / (ATTACK_MS * 0.001 * sample_rate)).exp();
        self.detector_decay = (-1.0 / (DETECTOR_TAU_MS * 0.001 * sample_rate)).exp();
        self.hold_samples = self.samples(HOLD_MS);
        self.detector_hold_samples = self.samples(DETECTOR_HOLD_MS);
        self.thresh.prepare(sample_rate);
        self.release.prepare(sample_rate);
        let s = self.settings;
        self.thresh.snap(db_to_gain(s.thresh_db));
        self.release.snap(self.release_coef(s.decay_ms));
        self.reset();
    }

    fn reset(&mut self) {
        self.env = 0.0;
        self.detector_hold = 0;
        self.hold = 0;
        self.open = false;
        self.gain = 0.0;
    }

    fn process(&mut self, buf: &mut [f32]) {
        let close_ratio = db_to_gain(-HYSTERESIS_DB);
        for x in buf.iter_mut() {
            let thr_open = self.thresh.next();
            let release = self.release.next();
            let a = x.abs();

            // Peak detector with hold.
            if a >= self.env {
                self.env = a;
                self.detector_hold = self.detector_hold_samples;
            } else if self.detector_hold > 0 {
                self.detector_hold -= 1;
            } else {
                self.env *= self.detector_decay;
                if self.env < 1e-12 {
                    self.env = 0.0;
                }
            }

            // Gate state with hysteresis and hold.
            if self.env > thr_open {
                self.open = true;
                self.hold = self.hold_samples;
            } else if self.open {
                if self.env >= thr_open * close_ratio {
                    self.hold = self.hold_samples;
                } else if self.hold > 0 {
                    self.hold -= 1;
                } else {
                    self.open = false;
                }
            }

            // Gain: fast attack, release by 60 dB over `decay_ms`.
            if self.open {
                self.gain += (1.0 - self.gain) * self.attack_coef;
            } else {
                self.gain *= release;
                if self.gain < 1e-7 {
                    self.gain = 0.0;
                }
            }
            *x *= self.gain;
        }
    }
}
