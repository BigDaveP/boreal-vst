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
//! path (4x at 0, 400x = +40 dB at 10); with DRIVE 0 the stage is a gentle mid hump.

use crate::Mono;
use crate::oversample::Oversampler;
use crate::util::{Biquad, BiquadKind, Smoother, db_to_gain};

const SMOOTH_MS: f32 = 20.0;
const HP_HZ: f32 = 720.0;
const OVERSAMPLING: usize = 4;
/// Gain of the clipped path at DRIVE 0 (linear).
const BASE_GAIN: f32 = 4.0;
/// Extra gain at DRIVE 10, in dB.
const DRIVE_RANGE_DB: f32 = 40.0;
/// Output compensation so that DRIVE 0 / LEVEL 5 is unity at 1 kHz.
const UNITY_COMP_DB: f32 = -10.95;
/// Output gain change per LEVEL knob unit, in dB.
const LEVEL_DB_PER_UNIT: f32 = 3.0;
/// Feedback network of the clipping stage: fixed resistor, drive pot, cap.
const R_FIXED: f32 = 51_000.0;
const R_DRIVE_MAX: f32 = 500_000.0;
const C_FB: f32 = 51e-12;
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
    pre_lp: OnePole,
    adaa_x1: f32,
    lp: Biquad,
    last_tone: f32,
    os: Oversampler,
    /// Clipped-path buffer, `max_block` long.
    wet: Vec<f32>,
    /// Delay line for the clean path (`latency` long, empty when no delay).
    delay: Vec<f32>,
    delay_pos: usize,
}

/// ln(cosh(x)), the antiderivative of tanh, without overflow.
fn ln_cosh(x: f32) -> f32 {
    let a = x.abs();
    a + (-2.0 * a).exp().ln_1p() - std::f32::consts::LN_2
}

/// First-order antiderivative anti-aliased tanh: the average of tanh over
/// the segment `x1..x`. Adds half an oversampled sample of delay (0.125
/// base-rate samples at 4x) to the clipped path.
#[inline]
fn tanh_adaa(x: f32, x1: f32) -> f32 {
    let dx = x - x1;
    if dx.abs() < 1e-4 {
        (0.5 * (x + x1)).tanh()
    } else {
        (ln_cosh(x) - ln_cosh(x1)) / dx
    }
}

/// Cutoff of the clipping stage's gain roll-off: 1 / (2 pi (R_fixed + R_drive) C),
/// about 61 kHz at DRIVE 0 down to 5.7 kHz at DRIVE 10.
fn preclip_fc(drive: f32) -> f32 {
    let r = R_FIXED + R_DRIVE_MAX * drive / 10.0;
    1.0 / (2.0 * std::f32::consts::PI * r * C_FB)
}

/// Zero-delay-feedback (TPT) one-pole low-pass with a per-sample cutoff.
/// `fc` is prewarped with `tan` and capped at 0.45 of the rate it runs at.
#[derive(Clone, Copy, Debug, Default)]
struct OnePole {
    s: f32,
}

impl OnePole {
    #[inline]
    fn tick(&mut self, x: f32, fc: f32, rate: f32) -> f32 {
        let g = (std::f32::consts::PI * fc.min(0.45 * rate) / rate).tan();
        let k = g / (1.0 + g);
        let v = (x - self.s) * k;
        let y = v + self.s;
        self.s = y + v;
        y
    }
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
            pre_lp: OnePole::default(),
            adaa_x1: 0.0,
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
        self.pre_lp = OnePole::default();
        self.adaa_x1 = 0.0;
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
                // The pre-clip low-pass runs at the base rate.
                let v = self.hp.tick(*x + ANTI_DENORMAL) * g;
                *w = self.pre_lp.tick(v, preclip_fc(drive), self.sr);
            }
            // The clipper alone runs oversampled.
            let x1 = &mut self.adaa_x1;
            self.os.process(&mut self.wet[..n], |hi| {
                for v in hi.iter_mut() {
                    let x = *v;
                    *v = tanh_adaa(x, *x1);
                    *x1 = x;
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Steady-state amplitude ratio of the one-pole for a sine at `hz`.
    fn gain(rate: f32, fc: f32, hz: f32) -> f32 {
        let mut f = OnePole::default();
        let n = (rate * 0.2) as usize;
        let mut peak = 0.0f32;
        for i in 0..n {
            let x = (2.0 * std::f32::consts::PI * hz * i as f32 / rate).sin();
            let y = f.tick(x, fc, rate);
            if i > n / 2 {
                peak = peak.max(y.abs());
            }
        }
        peak
    }

    #[test]
    fn preclip_lowpass_minus_3db_at_formula_fc() {
        let half_power = std::f32::consts::FRAC_1_SQRT_2;
        for rate in [44_100.0f32, 48_000.0, 96_000.0, 192_000.0] {
            for drive in [0.0f32, 5.0, 10.0] {
                let fc = preclip_fc(drive);
                if fc >= 0.45 * rate {
                    continue;
                }
                // -3 dB point within +-3 %: above the half-power level
                // 3 % below fc, below it 3 % above.
                let lo = gain(rate, fc, fc * 0.97);
                let hi = gain(rate, fc, fc * 1.03);
                assert!(
                    lo > half_power && hi < half_power,
                    "rate {rate} drive {drive} fc {fc}: {lo} / {hi}"
                );
            }
        }
    }

    #[test]
    fn preclip_fc_range() {
        assert!((preclip_fc(10.0) - 5_660.0).abs() < 100.0);
        assert!((preclip_fc(0.0) - 61_200.0).abs() < 1_000.0);
    }
}
