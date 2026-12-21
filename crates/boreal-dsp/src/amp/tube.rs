//! Preamp triode stage.
//!
//! ```text
//! x --> coupling HP 20 Hz --> x drive --> (-) bias shift --> + bias --> tanh (ADAA) --> - tanh(bias), normalise --> y
//!                                              ^                    |
//!                                              +-- grid current <---+
//! ```
//!
//! The transfer curve is `tanh` around an operating point `bias`: the grid
//! side (positive input) reaches its limit `1 / (1 + tanh(bias))` well before
//! the cutoff side (negative input) reaches `-1 / (1 - tanh(bias))`, so the
//! positive peaks clip first and the stage makes even harmonics. The output
//! is normalised so that the small-signal gain is exactly the drive.
//!
//! When the curve input goes past [`GRID_ONSET`], grid current charges the
//! coupling capacitor and shifts the operating point down (fast attack, slow
//! release): a light "blocking" that follows the signal. The shift is capped
//! at [`MAX_SHIFT`] so it stays a colour rather than a gating effect.
//!
//! The curve is smooth (C-infinity) and its antiderivative `ln cosh` is
//! known in closed form, so the stage applies first-order antiderivative
//! anti-aliasing (ADAA), computed in `f64`. This costs half a sample of delay
//! and a sinc-shaped droop at the oversampled rate (-0.16 dB at 20 kHz when
//! running at 4x 48 kHz). The stage is meant to run at an oversampled rate:
//! give that rate to [`TubeStage::prepare`].

use crate::util::{OnePole, Smoother, db_to_gain};

/// Coupling capacitor high-pass, Hz.
const COUPLING_HZ: f32 = 20.0;
/// Drive smoothing, ms.
const SMOOTH_MS: f32 = 20.0;
/// Curve input above which the grid conducts.
pub const GRID_ONSET: f32 = 1.0;
/// Bias shift per unit of grid current.
const BLOCKING_DEPTH: f32 = 0.25;
/// Largest bias shift, in curve-input units.
pub const MAX_SHIFT: f32 = 1.0;
/// Grid-current charge and discharge time constants, ms.
const BLOCKING_ATTACK_MS: f32 = 1.0;
const BLOCKING_RELEASE_MS: f32 = 50.0;
/// Operating point range accepted by `new`.
const BIAS_RANGE: f32 = 1.5;
const ANTI_DENORMAL: f32 = 1e-20;

/// ln(cosh(x)), the antiderivative of tanh, without overflow.
#[inline]
fn ln_cosh(x: f64) -> f64 {
    let a = x.abs();
    if a > 20.0 {
        // ln(1 + e^-2a) < 5e-18, below half an ulp of `a`: same result.
        a - std::f64::consts::LN_2
    } else {
        // `ln` rather than `ln_1p`: only the absolute error matters here
        // (it is that of `a` itself, a few 1e-16), and `ln` is cheaper.
        a + (1.0 + (-2.0 * a).exp()).ln() - std::f64::consts::LN_2
    }
}

/// First-order ADAA tanh: the mean of tanh over the segment `x1..x`, given
/// `lc = ln_cosh(x)` and `lc1 = ln_cosh(x1)`.
#[inline]
fn tanh_adaa_cached(x: f64, x1: f64, lc: f64, lc1: f64) -> f64 {
    let dx = x - x1;
    if dx.abs() < 1e-6 {
        (0.5 * (x + x1)).tanh()
    } else {
        (lc - lc1) / dx
    }
}

/// First-order ADAA tanh: the mean of tanh over the segment `x1..x`.
#[cfg(test)]
fn tanh_adaa(x: f64, x1: f64) -> f64 {
    tanh_adaa_cached(x, x1, ln_cosh(x), ln_cosh(x1))
}

/// Coefficient of a one-pole smoother with time constant `ms` at `rate`.
fn one_pole_coef(ms: f32, rate: f32) -> f32 {
    1.0 - (-1.0 / (0.001 * ms * rate)).exp()
}

#[derive(Clone, Debug)]
pub struct TubeStage {
    bias: f32,
    tanh_bias: f64,
    /// 1 / tanh'(bias): makes the small-signal gain equal to the drive.
    norm: f64,
    drive: Smoother,
    hp: OnePole,
    /// Previous curve input, for ADAA, and its `ln_cosh`.
    z1: f64,
    lc1: f64,
    shift: f32,
    attack: f32,
    release: f32,
}

impl TubeStage {
    /// `bias`: operating point on the tanh curve, in curve-input units
    /// (clamped to ±1.5; 0 is symmetric, 0.5 is a typical preamp stage).
    /// `drive_db`: small-signal gain of the stage.
    pub fn new(bias: f32, drive_db: f32) -> Self {
        let bias = bias.clamp(-BIAS_RANGE, BIAS_RANGE);
        let tanh_bias = (bias as f64).tanh();
        let mut drive = Smoother::new(SMOOTH_MS);
        drive.snap(db_to_gain(drive_db));
        let mut t = Self {
            bias,
            tanh_bias,
            norm: 1.0 / (1.0 - tanh_bias * tanh_bias),
            drive,
            hp: OnePole::default(),
            z1: 0.0,
            lc1: 0.0,
            shift: 0.0,
            attack: 0.0,
            release: 0.0,
        };
        t.prepare(192_000.0);
        t
    }

    /// Off the audio thread. `sr_oversampled` is the rate `tick` runs at.
    /// Clears the state and snaps the drive to its target.
    pub fn prepare(&mut self, sr_oversampled: f32) {
        self.drive.prepare(sr_oversampled);
        self.hp.set(COUPLING_HZ, sr_oversampled);
        self.attack = one_pole_coef(BLOCKING_ATTACK_MS, sr_oversampled);
        self.release = one_pole_coef(BLOCKING_RELEASE_MS, sr_oversampled);
        self.reset();
    }

    pub fn reset(&mut self) {
        self.hp.reset();
        self.z1 = self.bias as f64;
        self.lc1 = ln_cosh(self.z1);
        self.shift = 0.0;
    }

    /// Ramps the drive (small-signal gain, dB) over 20 ms.
    pub fn set_drive_db(&mut self, d: f32) {
        self.drive.set_target(db_to_gain(d));
    }

    /// Current shift of the operating point caused by grid current (>= 0).
    pub fn bias_shift(&self) -> f32 {
        self.shift
    }

    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        let g = self.drive.next();
        let v = self.hp.highpass(x + ANTI_DENORMAL) * g - self.shift;
        let z = (v + self.bias) as f64;
        let lc = ln_cosh(z);
        let y = (tanh_adaa_cached(z, self.z1, lc, self.lc1) - self.tanh_bias) * self.norm;
        self.z1 = z;
        self.lc1 = lc;

        // Grid current (smooth, ~linear above onset) charges the coupling cap.
        let d = z as f32 - GRID_ONSET;
        let target = if d > 0.0 {
            (BLOCKING_DEPTH * d * d / (d + 1.0)).min(MAX_SHIFT)
        } else {
            0.0
        };
        if target > self.shift {
            self.shift += (target - self.shift) * self.attack;
        } else {
            self.shift -= self.shift * self.release;
            if self.shift < 1e-12 {
                self.shift = 0.0;
            }
        }

        let y = y as f32;
        if y.abs() < 1e-18 { 0.0 } else { y }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaa_matches_tanh_mean() {
        // Mean of tanh over [a, b] by fine numerical integration.
        for (a, b) in [
            (-3.0f64, 2.0),
            (0.1, 0.1000001),
            (5.0, 40.0),
            (-200.0, 199.0),
        ] {
            let n = 200_000;
            let mean = (0..n)
                .map(|i| (a + (b - a) * (i as f64 + 0.5) / n as f64).tanh())
                .sum::<f64>()
                / n as f64;
            assert!((tanh_adaa(b, a) - mean).abs() < 1e-6, "{a}..{b}");
        }
    }

    #[test]
    fn limits_are_asymmetric() {
        let t = TubeStage::new(0.5, 0.0);
        let pos = (1.0 - t.tanh_bias) * t.norm;
        let neg = (1.0 + t.tanh_bias) * t.norm;
        assert!((pos - 1.0 / (1.0 + t.tanh_bias)).abs() < 1e-12);
        assert!(neg > 2.5 * pos);
    }
}
