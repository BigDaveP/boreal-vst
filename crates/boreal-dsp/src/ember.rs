//! EMBER: overdrive/boost in the spirit of a classic mid-hump overdrive.
//!
//! Signal flow (mono):
//!
//! ```text
//!             +--------------------------- delay(latency) ----------------+
//! x ----------+                                                           (+)--> tone LP --> level
//!             +--> HP 720 Hz --> x G(drive) --> [4x: tanh] ---------------+
//! ```
//!
//! The clean path is delayed by the oversampler's latency so both paths stay
//! time-aligned. Only the clipper runs at the oversampled rate; the filters
//! and gains run at the base rate. DRIVE sets the gain `G` of the clipped
//! path (4x at 0, 63x at 10); with DRIVE 0 the stage is a gentle mid hump.

use crate::Mono;
use crate::oversample::Oversampler;
use crate::util::{Biquad, BiquadKind, Smoother, db_to_gain};

const SMOOTH_MS: f32 = 20.0;
const HP_HZ: f32 = 720.0;
const OVERSAMPLING: usize = 4;
/// Gain of the clipped path at DRIVE 0 (linear).
const BASE_GAIN: f32 = 4.0;
/// Extra gain at DRIVE 10, in dB.
const DRIVE_RANGE_DB: f32 = 24.0;
/// Output compensation so that DRIVE 0 / LEVEL 5 is unity at 1 kHz.
const UNITY_COMP_DB: f32 = -10.95;
/// Output gain change per LEVEL knob unit, in dB.
const LEVEL_DB_PER_UNIT: f32 = 3.0;
/// Fed to the recursive filters so their states never decay into denormals.
const ANTI_DENORMAL: f32 = 1e-20;

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct EmberSettings {
    /// 0..10
    pub drive: f32,
    /// 0..10: low-pass from 1 kHz to 6 kHz.
    pub tone: f32,
    /// 0..10: 5 is unity at DRIVE 0.
    pub level: f32,
}

impl Default for EmberSettings {
    fn default() -> Self {
        Self {
            drive: 5.0,
            tone: 5.0,
            level: 5.0,
        }
    }
}

pub struct Ember {
    sr: f32,
    settings: EmberSettings,
    drive: Smoother,
    tone: Smoother,
    level: Smoother,
    hp: Biquad,
    lp: Biquad,
    last_tone: f32,
    os: Oversampler,
    /// Clipped-path buffer, `max_block` long.
    wet: Vec<f32>,
    /// Delay line for the clean path (`latency` long, empty when no delay).
    delay: Vec<f32>,
    delay_pos: usize,
}

fn tone_hz(tone: f32) -> f32 {
    1000.0 * 6.0f32.powf(tone.clamp(0.0, 10.0) / 10.0)
}

impl Ember {
    pub fn new() -> Self {
        let mut e = Self {
            sr: 48_000.0,
            settings: EmberSettings::default(),
            drive: Smoother::new(SMOOTH_MS),
            tone: Smoother::new(SMOOTH_MS),
            level: Smoother::new(SMOOTH_MS),
            hp: Biquad::default(),
            lp: Biquad::default(),
            last_tone: f32::NAN,
            os: Oversampler::new(OVERSAMPLING),
            wet: Vec::new(),
            delay: Vec::new(),
            delay_pos: 0,
        };
        e.prepare(48_000.0, 0);
        e
    }

    pub fn set(&mut self, s: &EmberSettings) {
        self.settings = *s;
        self.drive.set_target(s.drive.clamp(0.0, 10.0));
        self.tone.set_target(s.tone.clamp(0.0, 10.0));
        self.level.set_target(s.level.clamp(0.0, 10.0));
    }

    fn set_lp(&mut self, tone: f32) {
        if tone != self.last_tone {
            self.lp
                .set(BiquadKind::LowPass, self.sr, tone_hz(tone), 0.707, 0.0);
            self.last_tone = tone;
        }
    }
}

impl Default for Ember {
    fn default() -> Self {
        Self::new()
    }
}

impl Mono for Ember {
    fn prepare(&mut self, sample_rate: f32, max_block: usize) {
        self.sr = sample_rate;
        self.os.prepare(sample_rate, max_block);
        self.wet = vec![0.0; max_block];
        self.delay = vec![0.0; self.os.latency()];
        for sm in [&mut self.drive, &mut self.tone, &mut self.level] {
            sm.prepare(sample_rate);
        }
        let s = self.settings;
        self.drive.snap(s.drive.clamp(0.0, 10.0));
        self.tone.snap(s.tone.clamp(0.0, 10.0));
        self.level.snap(s.level.clamp(0.0, 10.0));
        self.hp
            .set(BiquadKind::HighPass, sample_rate, HP_HZ, 0.707, 0.0);
        self.last_tone = f32::NAN;
        self.set_lp(s.tone.clamp(0.0, 10.0));
        self.reset();
    }

    fn reset(&mut self) {
        self.hp.reset();
        self.lp.reset();
        self.os.reset();
        self.delay.fill(0.0);
        self.delay_pos = 0;
    }

    fn process(&mut self, buf: &mut [f32]) {
        let max_block = self.wet.len();
        if max_block == 0 {
            return; // not prepared
        }
        for chunk in buf.chunks_mut(max_block) {
            let n = chunk.len();
            // Base-rate pre-stage: highpass and drive gain.
            for (x, w) in chunk.iter().zip(self.wet[..n].iter_mut()) {
                let drive = self.drive.next();
                let g = BASE_GAIN * db_to_gain(drive * DRIVE_RANGE_DB / 10.0);
                *w = self.hp.tick(*x + ANTI_DENORMAL) * g;
            }
            // The clipper alone runs oversampled.
            self.os.process(&mut self.wet[..n], |hi| {
                for v in hi.iter_mut() {
                    *v = v.tanh();
                }
            });
            // Mix with the latency-matched clean path, tone, level.
            for (i, x) in chunk.iter_mut().enumerate() {
                let w = self.wet[i];
                let dry = if self.delay.is_empty() {
                    *x
                } else {
                    std::mem::replace(&mut self.delay[self.delay_pos], *x)
                };
                if !self.delay.is_empty() {
                    self.delay_pos += 1;
                    if self.delay_pos == self.delay.len() {
                        self.delay_pos = 0;
                    }
                }
                let tone = self.tone.next();
                self.set_lp(tone);
                let level = self.level.next();
                let gain = db_to_gain(UNITY_COMP_DB + (level - 5.0) * LEVEL_DB_PER_UNIT);
                let y = self.lp.tick(dry + w + ANTI_DENORMAL) * gain;
                *x = if y.abs() < 1e-18 { 0.0 } else { y };
            }
        }
    }

    fn latency(&self) -> usize {
        self.os.latency()
    }
}
