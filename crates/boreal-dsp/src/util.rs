//! Small DSP helpers: decibels, parameter smoothing, one-pole and biquad filters.

use std::f32::consts::PI;

pub fn db_to_gain(db: f32) -> f32 {
    10.0f32.powf(db / 20.0)
}

pub fn gain_to_db(g: f32) -> f32 {
    20.0 * g.log10()
}

/// Linear ramp of `time_ms` towards a target.
///
/// `next()` returns the current value and then advances one step. After
/// `set_target`, the ramp lasts exactly `round(time_ms * sr / 1000)` steps:
/// at 48 kHz / 20 ms, call index 959 (0-based) is still below the target and
/// call index 960 returns the target exactly.
#[derive(Clone, Copy, Debug)]
pub struct Smoother {
    time_ms: f32,
    sample_rate: f32,
    current: f32,
    target: f32,
    step: f32,
    remaining: u32,
}

impl Smoother {
    pub fn new(time_ms: f32) -> Self {
        Self {
            time_ms,
            sample_rate: 48_000.0,
            current: 0.0,
            target: 0.0,
            step: 0.0,
            remaining: 0,
        }
    }

    pub fn prepare(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        self.snap(self.target);
    }

    pub fn set_target(&mut self, v: f32) {
        if v == self.target {
            return;
        }
        self.target = v;
        let n = (self.time_ms * 0.001 * self.sample_rate).round().max(1.0) as u32;
        self.remaining = n;
        self.step = (v - self.current) / n as f32;
    }

    /// Jumps to `v` with no ramp.
    pub fn snap(&mut self, v: f32) {
        self.current = v;
        self.target = v;
        self.remaining = 0;
        self.step = 0.0;
    }

    /// Whether the ramp is over: `next()` keeps returning the target.
    pub fn settled(&self) -> bool {
        self.remaining == 0
    }

    #[allow(clippy::should_implement_trait)] // name fixed by the shared DSP interface
    pub fn next(&mut self) -> f32 {
        let out = self.current;
        if self.remaining > 0 {
            self.remaining -= 1;
            self.current = if self.remaining == 0 {
                self.target
            } else {
                self.current + self.step
            };
        }
        out
    }
}

/// Zero-delay-feedback (TPT) one-pole filter. The cutoff is prewarped with
/// `tan` and capped at 0.45 of the rate it runs at, so the -3 dB point is
/// exact at any rate.
#[derive(Clone, Copy, Debug, Default)]
pub struct OnePole {
    k: f32,
    s: f32,
}

impl OnePole {
    #[inline]
    fn coef(fc: f32, rate: f32) -> f32 {
        let g = (PI * fc.min(0.45 * rate) / rate).tan();
        g / (1.0 + g)
    }

    /// Sets a fixed cutoff for [`lowpass`](Self::lowpass) and [`highpass`](Self::highpass) (state is kept).
    pub fn set(&mut self, fc: f32, rate: f32) {
        self.k = Self::coef(fc, rate);
    }

    /// Low-pass output at the cutoff given to `set`.
    #[inline]
    pub fn lowpass(&mut self, x: f32) -> f32 {
        let v = (x - self.s) * self.k;
        let y = v + self.s;
        self.s = y + v;
        y
    }

    /// High-pass output (input minus low-pass) at the cutoff given to `set`.
    #[inline]
    pub fn highpass(&mut self, x: f32) -> f32 {
        x - self.lowpass(x)
    }

    /// Low-pass with a per-sample cutoff `fc` (computes `tan` every call).
    #[inline]
    pub fn tick(&mut self, x: f32, fc: f32, rate: f32) -> f32 {
        self.k = Self::coef(fc, rate);
        self.lowpass(x)
    }

    pub fn reset(&mut self) {
        self.s = 0.0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BiquadKind {
    LowPass,
    HighPass,
    BandPass,
    Peak,
    LowShelf,
    HighShelf,
    Notch,
}

/// RBJ cookbook biquad, transposed direct form II.
#[derive(Clone, Copy, Debug)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Default for Biquad {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }
}

impl Biquad {
    /// Sets the coefficients (state is kept). `gain_db` is used by Peak and the shelves.
    pub fn set(&mut self, kind: BiquadKind, sample_rate: f32, freq: f32, q: f32, gain_db: f32) {
        let w0 = 2.0 * PI * (freq / sample_rate).clamp(1e-5, 0.499);
        let (sw, cw) = w0.sin_cos();
        let q = q.max(1e-3);
        let alpha = sw / (2.0 * q);
        let a = 10.0f32.powf(gain_db / 40.0);
        let (b0, b1, b2, a0, a1, a2) = match kind {
            BiquadKind::LowPass => (
                (1.0 - cw) / 2.0,
                1.0 - cw,
                (1.0 - cw) / 2.0,
                1.0 + alpha,
                -2.0 * cw,
                1.0 - alpha,
            ),
            BiquadKind::HighPass => (
                (1.0 + cw) / 2.0,
                -(1.0 + cw),
                (1.0 + cw) / 2.0,
                1.0 + alpha,
                -2.0 * cw,
                1.0 - alpha,
            ),
            BiquadKind::BandPass => (alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cw, 1.0 - alpha),
            BiquadKind::Notch => (1.0, -2.0 * cw, 1.0, 1.0 + alpha, -2.0 * cw, 1.0 - alpha),
            BiquadKind::Peak => (
                1.0 + alpha * a,
                -2.0 * cw,
                1.0 - alpha * a,
                1.0 + alpha / a,
                -2.0 * cw,
                1.0 - alpha / a,
            ),
            BiquadKind::LowShelf => {
                let t = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) - (a - 1.0) * cw + t),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * cw),
                    a * ((a + 1.0) - (a - 1.0) * cw - t),
                    (a + 1.0) + (a - 1.0) * cw + t,
                    -2.0 * ((a - 1.0) + (a + 1.0) * cw),
                    (a + 1.0) + (a - 1.0) * cw - t,
                )
            }
            BiquadKind::HighShelf => {
                let t = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) + (a - 1.0) * cw + t),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * cw),
                    a * ((a + 1.0) + (a - 1.0) * cw - t),
                    (a + 1.0) - (a - 1.0) * cw + t,
                    2.0 * ((a - 1.0) - (a + 1.0) * cw),
                    (a + 1.0) - (a - 1.0) * cw - t,
                )
            }
        };
        let inv = 1.0 / a0;
        self.b0 = b0 * inv;
        self.b1 = b1 * inv;
        self.b2 = b2 * inv;
        self.a1 = a1 * inv;
        self.a2 = a2 * inv;
    }

    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    /// Magnitude response in dB at `freq`.
    pub fn response_db(&self, sample_rate: f32, freq: f32) -> f32 {
        let w = 2.0 * std::f64::consts::PI * (freq as f64 / sample_rate as f64);
        let (s1, c1) = w.sin_cos();
        let (s2, c2) = (2.0 * w).sin_cos();
        let (b0, b1, b2) = (self.b0 as f64, self.b1 as f64, self.b2 as f64);
        let (a1, a2) = (self.a1 as f64, self.a2 as f64);
        let nr = b0 + b1 * c1 + b2 * c2;
        let ni = -(b1 * s1 + b2 * s2);
        let dr = 1.0 + a1 * c1 + a2 * c2;
        let di = -(a1 * s1 + a2 * s2);
        let mag2 = (nr * nr + ni * ni) / (dr * dr + di * di);
        (10.0 * mag2.max(1e-30).log10()) as f32
    }
}
