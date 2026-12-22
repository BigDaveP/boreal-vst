//! Push-pull power stage with global negative feedback and supply sag.
//!
//! ```text
//!            sag                         sag
//!             v                           v
//! x --> master --> (+) --> x G --> Vsat tanh(./Vsat) --+--> y
//!                   ^ -                                |
//!                   +-- beta <-- Presence <-- Resonance <-+
//!                               (high shelf    (peak cut
//!                                cut, 3 kHz)    100 Hz)
//! ```
//!
//! The push-pull pair is a symmetric soft clipper (`tanh`), so it adds odd
//! harmonics only. Global negative feedback (loop gain [`LOOP_GAIN`], about
//! 14 dB) takes the output back to the input through two filters: PRESENCE
//! cuts the highs of the feedback signal (high shelf around 3 kHz, down to
//! -20 dB), RESONANCE cuts its lows (peak around 100 Hz, down to -15 dB).
//! Less feedback means more closed-loop gain, so PRESENCE lifts the highs
//! and RESONANCE the lows, by up to about 8 and 9 dB.
//!
//! The loop has no delay: each sample solves `y = Vsat tanh(G (u - beta
//! (c0 y + s)) / Vsat)` (where `c0 y + s` is the feedback filters' next
//! output) by Newton's method, started from the linear extrapolation of the
//! last two outputs. Small-signal gain with the feedback flat is
//! the master gain: MASTER 10 is +12 dB, MASTER 0 is silent (audio taper).
//!
//! Sag: an envelope follower (attack 5 ms, release 150 ms) on the current
//! drawn, `|y| / Vsat` with `Vsat` the sagged supply, lowers both the input
//! gain and the saturation voltage together. Like a class AB stage, the
//! supply holds while the average current stays under [`SAG_KNEE`] (40 % of
//! full swing); past it the sag sets in softly (quadratically) and reaches
//! -3 dB at 90 % (hard clipping).
//!
//! The clipper aliases and the loop rules out antiderivative anti-aliasing:
//! whether to run it oversampled is the amp model's choice. Give `prepare`
//! the rate `tick` runs at; all filters are designed for that rate (in
//! `f64`, so they stay accurate at high oversampled rates).

use crate::util::Smoother;

/// Forward gain of the power stage.
const FORWARD_GAIN: f64 = 8.0;
/// Small-signal loop gain with flat feedback (beta = LOOP_GAIN / G).
pub const LOOP_GAIN: f64 = 4.0;
/// Nominal saturation voltage (output units).
const VSAT: f64 = 1.0;
/// Small-signal gain at MASTER 10 with flat feedback, dB.
const MASTER_MAX_DB: f32 = 12.0;
const PRESENCE_RANGE_DB: f64 = 20.0;
const RESONANCE_Q: f64 = 1.0;
const RESONANCE_RANGE_DB: f64 = 15.0;
const SAG_ATTACK_MS: f64 = 5.0;
const SAG_RELEASE_MS: f64 = 150.0;
/// Average current (fraction of the available swing) below which FORGE's
/// supply holds, and at which the sag is full.
pub const SAG_KNEE: f64 = 0.4;
const SAG_FULL: f64 = 0.9;
const SMOOTH_MS: f32 = 20.0;
const NEWTON_MAX: usize = 64;
/// Newton stops once its step is below this.
const NEWTON_TOL: f64 = 1e-6;
const ANTI_DENORMAL: f64 = 1e-20;
/// Input level (output units, before the loop) under which a cold-biased
/// pair loses gain.
const CROSSOVER_LEVEL: f64 = 0.04;

/// What makes one amp's power stage different from another's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PowerVoice {
    /// Small-signal loop gain with flat feedback: how much PRESENCE and
    /// RESONANCE have to give back, and how abruptly the stage clips.
    pub loop_gain: f64,
    pub presence_hz: f64,
    pub resonance_hz: f64,
    /// Deepest sag, dB, and the average current where it sets in (below 0.9).
    pub sag_db: f64,
    pub sag_knee: f64,
    /// Cold bias: share of the gain lost around zero, 0 (none) to 1.
    pub crossover: f64,
}

impl PowerVoice {
    /// The one described at the top of this file.
    pub const FORGE: Self = Self {
        loop_gain: LOOP_GAIN,
        presence_hz: 3_000.0,
        resonance_hz: 100.0,
        sag_db: 3.0,
        sag_knee: SAG_KNEE,
        crossover: 0.0,
    };
}

/// Audio-taper master: (100^(k/10) - 1) / 99 of the maximum gain.
pub(super) fn master_gain(master: f32) -> f32 {
    let k = master.clamp(0.0, 10.0) / 10.0;
    (100f32.powf(k) - 1.0) / 99.0 * 10f32.powf(MASTER_MAX_DB / 20.0)
}

/// RBJ biquad in `f64`, transposed direct form II (also used by FORGE's EQ).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Biquad64 {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}

impl Default for Biquad64 {
    fn default() -> Self {
        Self {
            b: [1.0, 0.0, 0.0],
            a: [0.0, 0.0],
            z: [0.0; 2],
        }
    }
}

impl Biquad64 {
    fn set_coefs(&mut self, b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) {
        self.b = [b0 / a0, b1 / a0, b2 / a0];
        self.a = [a1 / a0, a2 / a0];
    }

    fn high_shelf(&mut self, sr: f64, hz: f64, gain_db: f64) {
        let a = 10f64.powf(gain_db / 40.0);
        let w0 = 2.0 * std::f64::consts::PI * (hz / sr).min(0.49);
        let (sw, cw) = w0.sin_cos();
        let alpha = sw / 2.0 * std::f64::consts::SQRT_2; // shelf slope 1 (Q = 0.707)
        let t = 2.0 * a.sqrt() * alpha;
        self.set_coefs(
            a * ((a + 1.0) + (a - 1.0) * cw + t),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cw),
            a * ((a + 1.0) + (a - 1.0) * cw - t),
            (a + 1.0) - (a - 1.0) * cw + t,
            2.0 * ((a - 1.0) - (a + 1.0) * cw),
            (a + 1.0) - (a - 1.0) * cw - t,
        );
    }

    pub(crate) fn peak(&mut self, sr: f64, hz: f64, q: f64, gain_db: f64) {
        let a = 10f64.powf(gain_db / 40.0);
        let w0 = 2.0 * std::f64::consts::PI * (hz / sr).min(0.49);
        let (sw, cw) = w0.sin_cos();
        let alpha = sw / (2.0 * q);
        self.set_coefs(
            1.0 + alpha * a,
            -2.0 * cw,
            1.0 - alpha * a,
            1.0 + alpha / a,
            -2.0 * cw,
            1.0 - alpha / a,
        );
    }

    /// The next output is `b0 * x + z1`.
    #[inline]
    fn affine(&self) -> (f64, f64) {
        (self.b[0], self.z[0])
    }

    #[inline]
    pub(crate) fn tick(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }

    pub(crate) fn reset(&mut self) {
        self.z = [0.0; 2];
    }
}

/// `tanh` from one `exp`: `1 - 2 / (e^2x + 1)`, odd by construction.
/// Absolute error below 1e-15 (cancellation near 0 costs relative, not
/// absolute, accuracy), about twice as fast as `f64::tanh`.
#[inline]
fn fast_tanh(x: f64) -> f64 {
    let a = x.abs().min(40.0);
    let t = 1.0 - 2.0 / ((2.0 * a).exp() + 1.0);
    t.copysign(x)
}

/// Solves `w = tanh(a - b w)` for `w` (b >= 0). `g(w) = w - tanh(a - b w)` is
/// increasing with `g(-1) <= 0 <= g(1)`, so the root is unique and lies in
/// [-1, 1]. Safeguarded Newton from `guess` (as in "rtsafe"): it keeps the
/// root bracketed and bisects whenever a Newton step would leave the bracket
/// or fails to at least halve the step before it, so it cannot cycle (plain
/// Newton does, between the bracket's ends, once `b` exceeds about 2.5). It
/// returns once a Newton step is below [`NEWTON_TOL`], after taking that
/// step (residual of order step^2). Also tells whether it converged within
/// [`NEWTON_MAX`] iterations.
#[inline]
fn solve_loop(a: f64, b: f64, guess: f64) -> (f64, bool) {
    let (mut lo, mut hi) = (-1.0f64, 1.0f64);
    let mut w = guess.clamp(lo, hi);
    // The step before the last one; Newton must beat half of it.
    let mut prev_step = hi - lo;
    for _ in 0..NEWTON_MAX {
        let th = fast_tanh(a - b * w);
        let g = w - th;
        if g.abs() < 1e-12 {
            return (w, true);
        }
        if g < 0.0 {
            lo = w;
        } else {
            hi = w;
        }
        let dg = 1.0 + b * (1.0 - th * th);
        let step = g / dg;
        let next = w - step;
        if next > lo && next < hi && step.abs() <= 0.5 * prev_step {
            if step.abs() < NEWTON_TOL {
                return (next, true);
            }
            prev_step = step.abs();
            w = next;
        } else {
            let mid = 0.5 * (lo + hi);
            prev_step = (w - mid).abs();
            w = mid;
        }
    }
    (w, false)
}

#[derive(Clone, Debug)]
pub struct PowerAmp {
    voice: PowerVoice,
    sr: f64,
    /// Presence, resonance (0..10) and master (linear gain).
    target: [f32; 3],
    presence: Smoother,
    resonance: Smoother,
    master: Smoother,
    current_pr: [f32; 2],
    fb_presence: Biquad64,
    fb_resonance: Biquad64,
    env: f64,
    attack: f64,
    release: f64,
    /// Last two normalised outputs; their linear extrapolation is Newton's
    /// starting point.
    w1: f64,
    w2: f64,
    /// Samples whose loop solve did not converge (diagnostic; never reset).
    solver_failures: u64,
}

impl PowerAmp {
    /// FORGE's power stage. Presence 5, resonance 5, master 5.
    pub fn new() -> Self {
        Self::with_voice(PowerVoice::FORGE)
    }

    pub fn with_voice(voice: PowerVoice) -> Self {
        let mut p = Self {
            voice,
            sr: 48_000.0,
            target: [5.0, 5.0, master_gain(5.0)],
            presence: Smoother::new(SMOOTH_MS),
            resonance: Smoother::new(SMOOTH_MS),
            master: Smoother::new(SMOOTH_MS),
            current_pr: [f32::NAN; 2],
            fb_presence: Biquad64::default(),
            fb_resonance: Biquad64::default(),
            env: 0.0,
            attack: 0.0,
            release: 0.0,
            w1: 0.0,
            w2: 0.0,
            solver_failures: 0,
        };
        p.prepare(48_000.0);
        p
    }

    /// Off the audio thread. `sr` is the rate `tick` runs at. Snaps the
    /// knobs to their targets and clears the state.
    pub fn prepare(&mut self, sr: f32) {
        self.sr = sr as f64;
        for s in [&mut self.presence, &mut self.resonance, &mut self.master] {
            s.prepare(sr);
        }
        self.presence.snap(self.target[0]);
        self.resonance.snap(self.target[1]);
        self.master.snap(self.target[2]);
        self.current_pr = [f32::NAN; 2];
        self.update_feedback(self.target[0], self.target[1]);
        let coef = |ms: f64| 1.0 - (-1.0 / (0.001 * ms * self.sr)).exp();
        self.attack = coef(SAG_ATTACK_MS);
        self.release = coef(SAG_RELEASE_MS);
        self.reset();
    }

    pub fn reset(&mut self) {
        self.fb_presence.reset();
        self.fb_resonance.reset();
        self.env = 0.0;
        self.w1 = 0.0;
        self.w2 = 0.0;
    }

    /// Number of samples, since construction, whose feedback-loop solve
    /// did not converge (a diagnostic for tests; should stay 0).
    pub fn solver_failures(&self) -> u64 {
        self.solver_failures
    }

    /// Knobs 0..10; ramps over 20 ms.
    pub fn set(&mut self, presence: f32, resonance: f32, master: f32) {
        self.target = [
            presence.clamp(0.0, 10.0),
            resonance.clamp(0.0, 10.0),
            master_gain(master),
        ];
        self.presence.set_target(self.target[0]);
        self.resonance.set_target(self.target[1]);
        self.master.set_target(self.target[2]);
    }

    fn update_feedback(&mut self, presence: f32, resonance: f32) {
        if [presence, resonance] == self.current_pr {
            return;
        }
        self.current_pr = [presence, resonance];
        let p = -PRESENCE_RANGE_DB * presence as f64 / 10.0;
        let r = -RESONANCE_RANGE_DB * resonance as f64 / 10.0;
        self.fb_presence
            .high_shelf(self.sr, self.voice.presence_hz, p);
        self.fb_resonance
            .peak(self.sr, self.voice.resonance_hz, RESONANCE_Q, r);
    }

    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        let presence = self.presence.next();
        let resonance = self.resonance.next();
        self.update_feedback(presence, resonance);
        let master = self.master.next() as f64;

        let PowerVoice {
            loop_gain,
            sag_db,
            sag_knee,
            crossover,
            ..
        } = self.voice;

        // Sag scales input gain and saturation voltage together.
        let over = ((self.env - sag_knee) / (SAG_FULL - sag_knee)).clamp(0.0, 1.0);
        let depth = over * over;
        let sag = if depth > 0.0 {
            (-sag_db * std::f64::consts::LN_10 / 20.0 * depth).exp()
        } else {
            1.0
        };
        let vsat = VSAT * sag;
        let beta = loop_gain / FORWARD_GAIN;
        // Input scaled so that the flat-feedback small-signal gain is `master`.
        let mut u = (x as f64 * master * (1.0 + loop_gain) / FORWARD_GAIN + ANTI_DENORMAL) * sag;
        if crossover > 0.0 {
            u -= crossover * CROSSOVER_LEVEL * fast_tanh(u / CROSSOVER_LEVEL);
        }

        // Feedback filters' next output, as an affine function of y.
        let (r0, rs) = self.fb_resonance.affine();
        let (p0, ps) = self.fb_presence.affine();
        let c0 = p0 * r0;
        let s = p0 * rs + ps;
        // y = vsat * w,  w = tanh(a - b w).
        let a = FORWARD_GAIN * (u - beta * s) / vsat;
        let b = FORWARD_GAIN * beta * c0;
        let (w, converged) = solve_loop(a, b, 2.0 * self.w1 - self.w2);
        if !converged {
            self.solver_failures = self.solver_failures.saturating_add(1);
        }
        self.w2 = self.w1;
        self.w1 = w;
        let y = vsat * w;
        self.fb_presence.tick(self.fb_resonance.tick(y));

        // Current drawn, relative to what the sagging supply can give.
        let current = w.abs();
        let k = if current > self.env {
            self.attack
        } else {
            self.release
        };
        self.env += (current - self.env) * k;

        let y = y as f32;
        if y.abs() < 1e-18 { 0.0 } else { y }
    }
}

impl Default for PowerAmp {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_tanh_matches_tanh() {
        let mut x = -45.0f64;
        while x < 45.0 {
            assert!((fast_tanh(x) - x.tanh()).abs() < 1e-15, "{x}");
            x += 0.000_37;
        }
        assert_eq!(fast_tanh(0.0), 0.0);
    }

    #[test]
    fn loop_solution_is_exact() {
        for a in [-50.0, -3.0, -0.2, 0.0, 0.01, 1.0, 7.0, 300.0] {
            for b in [0.0, 0.5, 4.0, 40.0] {
                for guess in [-1.0, 0.0, 0.9] {
                    let (w, converged) = solve_loop(a, b, guess);
                    let r = w - (a - b * w).tanh();
                    assert!(converged, "a {a} b {b} guess {guess}: no convergence");
                    assert!(r.abs() < 1e-9, "a {a} b {b} guess {guess}: residual {r}");
                }
            }
        }
    }

    #[test]
    fn loop_solution_is_exact_random_sweep() {
        // b = LOOP_GAIN * c0 reaches 4.0 (PRESENCE and RESONANCE at 0,
        // flat feedback); the sweep goes to twice that. Guesses include
        // the bracket's ends and the extrapolations the amp can produce.
        let mut s = 0x2545_F491_4F6C_DD1Du64;
        let mut rnd = || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 11) as f64 / (1u64 << 53) as f64
        };
        let mut fails = 0;
        let n = 1_000_000;
        for i in 0..n {
            let a = (rnd() - 0.5) * if i % 4 == 0 { 200.0 } else { 20.0 };
            let b = rnd() * 2.0 * LOOP_GAIN;
            let guess = match i % 5 {
                0 => -1.0,
                1 => 1.0,
                _ => (rnd() - 0.5) * 6.0,
            };
            let (w, converged) = solve_loop(a, b, guess);
            let r = w - (a - b * w).tanh();
            if !converged || r.abs() >= 1e-9 {
                if fails < 5 {
                    eprintln!("a {a} b {b} guess {guess}: w {w}, residual {r}");
                }
                fails += 1;
            }
        }
        assert_eq!(fails, 0, "{fails} of {n} solves did not converge");
    }
    #[test]
    fn master_taper() {
        assert_eq!(master_gain(0.0), 0.0);
        assert!((master_gain(10.0) - 3.981).abs() < 1e-3);
        assert!((master_gain(5.0) / master_gain(10.0) - 9.0 / 99.0).abs() < 1e-6);
    }
}
