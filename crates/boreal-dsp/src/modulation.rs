//! The modulation pedals: chorus, phaser and flanger.
//!
//! They sit after the cabinet, in stereo: both sides share one LFO, a quarter
//! turn apart, which is what makes the sound wide. In front of the amp, which
//! is mono, only the left side is used. None of them adds latency.
//!
//! Each keeps the level about where it is: the dry and the wet sound are
//! added as powers, and the feedback is made up for (a feedback `g` around a
//! delay or an all-pass raises the power by `1 / (1 - g^2)`).

use crate::util::{OnePole, Smoother};
use std::f32::consts::{PI, TAU};

/// Ramp of the knobs...
const SMOOTH_MS: f32 = 20.0;
/// ...and of those that move a delay time: slower, or turning one is heard as
/// a jump of pitch.
const SWEEP_SMOOTH_MS: f32 = 120.0;
/// Phase of the right side's LFO, in turns.
const SPREAD: f32 = 0.25;
/// Fed to the filters and delays so that their states never decay into
/// denormals.
const ANTI_DENORMAL: f32 = 1e-20;

/// Contract shared by the stereo processors.
pub trait Stereo {
    /// Off the audio thread: allocates everything.
    fn prepare(&mut self, sample_rate: f32);
    /// Clears the sound (no allocation); the knobs jump to their targets.
    fn reset(&mut self);
    fn tick(&mut self, l: f32, r: f32) -> (f32, f32);
}

fn knob(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 10.0) / 10.0
    } else {
        0.5
    }
}

/// RATE: `lo` to `hi` Hz, the same ratio per step of the knob.
fn rate_hz(v: f32, (lo, hi): (f32, f32)) -> f32 {
    lo * (hi / lo).powf(knob(v))
}

/// MIX: gains of the dry and of the wet sound, whose powers add up to 1.
/// Both are equal at 5; 10 is the wet sound alone.
fn mix_gains(mix: f32) -> (f32, f32) {
    let (s, c) = (mix * PI / 2.0).sin_cos();
    (c, s)
}

/// The LFO's phase, in turns.
#[derive(Clone, Copy, Debug, Default)]
struct Phase(f32);

impl Phase {
    /// The sines of the left and of the right side, then one step.
    fn next(&mut self, hz: f32, sr: f32) -> (f32, f32) {
        let (l, r) = ((TAU * self.0).sin(), (TAU * (self.0 + SPREAD)).sin());
        self.0 += hz / sr;
        self.0 -= self.0.floor();
        (l, r)
    }
}

/// A delay line read between samples (cubic, 4 points).
#[derive(Clone, Debug, Default)]
pub struct Line {
    /// A power of two long.
    buf: Vec<f32>,
    pos: usize,
}

impl Line {
    /// Allocates for delays up to `max_samples`.
    pub fn prepare(&mut self, max_samples: f32) {
        self.buf = vec![0.0; (max_samples.ceil() as usize + 4).next_power_of_two()];
        self.pos = 0;
    }

    pub fn reset(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
    }

    pub fn write(&mut self, x: f32) {
        self.buf[self.pos] = x;
        self.pos = (self.pos + 1) & (self.buf.len() - 1);
    }

    /// The sound `delay` samples before the next one to be written; from 2.
    pub fn read(&self, delay: f32) -> f32 {
        let mask = self.buf.len() - 1;
        let delay = delay.clamp(2.0, (mask - 2) as f32);
        let whole = delay as usize;
        let f = delay - whole as f32;
        let at = |back: usize| self.buf[(self.pos + self.buf.len() - back) & mask];
        // From the newest to the oldest; the result lies between b and c.
        let (a, b, c, d) = (at(whole - 1), at(whole), at(whole + 1), at(whole + 2));
        let c1 = 0.5 * (c - a);
        let c2 = a - 2.5 * b + 2.0 * c - 0.5 * d;
        let c3 = 0.5 * (d - a) + 1.5 * (b - c);
        ((c3 * f + c2) * f + c1) * f + b
    }
}

// ------------------------------------------------------------------- chorus

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ChorusSettings {
    /// 0..10 each.
    pub rate: f32,
    pub depth: f32,
    pub mix: f32,
}

impl Default for ChorusSettings {
    fn default() -> Self {
        Self {
            rate: 4.0,
            depth: 5.0,
            mix: 5.0,
        }
    }
}

const CHORUS_HZ: (f32, f32) = (0.1, 6.0);
/// Middle of the sweep, and its largest swing each way, ms.
const CHORUS_MS: f32 = 7.5;
const CHORUS_SWING_MS: f32 = 3.5;
/// The pitch never moves by more than this (26 cents), however fast.
const CHORUS_DETUNE: f32 = 0.015;
/// Band of the wet sound: the lows stay dry, in the middle and in tune; the
/// highs are as dark as a bucket-brigade's.
const CHORUS_BAND_HZ: (f32, f32) = (130.0, 6_500.0);

/// Chorus: one voice per side, a delay that slowly breathes.
#[derive(Clone, Debug)]
pub struct Chorus {
    sr: f32,
    rate: Smoother,
    swing: Smoother,
    mix: Smoother,
    phase: Phase,
    lines: [Line; 2],
    low: [OnePole; 2],
    high: [OnePole; 2],
}

impl Chorus {
    pub fn new() -> Self {
        let mut c = Self {
            sr: 48_000.0,
            rate: Smoother::new(SMOOTH_MS),
            swing: Smoother::new(SWEEP_SMOOTH_MS),
            mix: Smoother::new(SMOOTH_MS),
            phase: Phase::default(),
            lines: Default::default(),
            low: Default::default(),
            high: Default::default(),
        };
        c.set(&ChorusSettings::default());
        c.prepare(48_000.0);
        c
    }

    pub fn set(&mut self, s: &ChorusSettings) {
        let hz = rate_hz(s.rate, CHORUS_HZ);
        // A swing of `d` seconds at `hz` bends the pitch by 2 pi hz d.
        let most = CHORUS_DETUNE / (TAU * hz) * 1_000.0;
        self.rate.set_target(hz);
        self.swing
            .set_target(knob(s.depth) * CHORUS_SWING_MS.min(most));
        self.mix.set_target(knob(s.mix));
    }
}

impl Default for Chorus {
    fn default() -> Self {
        Self::new()
    }
}

impl Stereo for Chorus {
    fn prepare(&mut self, sample_rate: f32) {
        self.sr = sample_rate;
        for sm in [&mut self.rate, &mut self.swing, &mut self.mix] {
            sm.prepare(sample_rate);
        }
        for k in 0..2 {
            self.lines[k].prepare((CHORUS_MS + CHORUS_SWING_MS) * 0.001 * sample_rate);
            self.low[k].set(CHORUS_BAND_HZ.0, sample_rate);
            self.high[k].set(CHORUS_BAND_HZ.1, sample_rate);
        }
        self.reset();
    }

    fn reset(&mut self) {
        self.phase = Phase::default();
        self.lines.iter_mut().for_each(Line::reset);
        for f in self.low.iter_mut().chain(&mut self.high) {
            f.reset();
        }
    }

    fn tick(&mut self, l: f32, r: f32) -> (f32, f32) {
        let (sl, sr) = self.phase.next(self.rate.next(), self.sr);
        let swing = self.swing.next();
        let (dry, wet) = mix_gains(self.mix.next());
        let mut side = |k: usize, x: f32, lfo: f32| {
            let line = &mut self.lines[k];
            let y = line.read((CHORUS_MS + swing * lfo) * 0.001 * self.sr);
            let low = self.low[k].lowpass(x + ANTI_DENORMAL);
            line.write(x - low);
            low + dry * (x - low) + wet * self.high[k].lowpass(y)
        };
        (side(0, l, sl), side(1, r, sr))
    }
}

// ------------------------------------------------------------------- phaser

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PhaserSettings {
    /// 0..10 each.
    pub rate: f32,
    pub depth: f32,
    pub feedback: f32,
}

impl Default for PhaserSettings {
    fn default() -> Self {
        Self {
            rate: 3.0,
            depth: 6.0,
            feedback: 3.0,
        }
    }
}

const PHASER_HZ: (f32, f32) = (0.05, 5.0);
/// Middle of the sweep, and its largest swing each way, octaves.
const PHASER_MID_HZ: f32 = 650.0;
const PHASER_SWING_OCT: f32 = 2.0;
const PHASER_FEEDBACK: f32 = 0.75;
const PHASER_STAGES: usize = 4;
/// Of the dry and of the wet sound: 1/sqrt(2) for their powers to add up to 1,
/// plus the decibel that the notches take from a guitar.
const PHASER_LEVEL: f32 = 0.79;

/// Phaser: four all-pass stages swept together, two moving notches.
#[derive(Clone, Debug)]
pub struct Phaser {
    sr: f32,
    rate: Smoother,
    depth: Smoother,
    feedback: Smoother,
    phase: Phase,
    /// Per side: the state of each stage, and the last output.
    stages: [[f32; PHASER_STAGES]; 2],
    last: [f32; 2],
}

impl Phaser {
    pub fn new() -> Self {
        let mut p = Self {
            sr: 48_000.0,
            rate: Smoother::new(SMOOTH_MS),
            depth: Smoother::new(SWEEP_SMOOTH_MS),
            feedback: Smoother::new(SMOOTH_MS),
            phase: Phase::default(),
            stages: Default::default(),
            last: [0.0; 2],
        };
        p.set(&PhaserSettings::default());
        p.prepare(48_000.0);
        p
    }

    pub fn set(&mut self, s: &PhaserSettings) {
        self.rate.set_target(rate_hz(s.rate, PHASER_HZ));
        self.depth.set_target(knob(s.depth) * PHASER_SWING_OCT);
        self.feedback.set_target(knob(s.feedback) * PHASER_FEEDBACK);
    }
}

impl Default for Phaser {
    fn default() -> Self {
        Self::new()
    }
}

impl Stereo for Phaser {
    fn prepare(&mut self, sample_rate: f32) {
        self.sr = sample_rate;
        for sm in [&mut self.rate, &mut self.depth, &mut self.feedback] {
            sm.prepare(sample_rate);
        }
        self.reset();
    }

    fn reset(&mut self) {
        self.phase = Phase::default();
        self.stages = Default::default();
        self.last = [0.0; 2];
    }

    fn tick(&mut self, l: f32, r: f32) -> (f32, f32) {
        let (sl, sr) = self.phase.next(self.rate.next(), self.sr);
        let depth = self.depth.next();
        let feedback = self.feedback.next();
        let level = (1.0 - feedback * feedback).sqrt();
        let mut side = |k: usize, x: f32, lfo: f32| {
            let hz = PHASER_MID_HZ * (depth * lfo).exp2();
            let g = (PI * hz.min(0.45 * self.sr) / self.sr).tan();
            let c = g / (1.0 + g);
            let mut y = x + ANTI_DENORMAL + feedback * self.last[k];
            for s in &mut self.stages[k] {
                let v = (y - *s) * c;
                let low = v + *s;
                *s = low + v;
                y = 2.0 * low - y;
            }
            self.last[k] = y;
            PHASER_LEVEL * (x + level * y)
        };
        (side(0, l, sl), side(1, r, sr))
    }
}

// ------------------------------------------------------------------ flanger

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FlangerSettings {
    /// 0..10 each.
    pub rate: f32,
    pub depth: f32,
    pub regen: f32,
    pub mix: f32,
}

impl Default for FlangerSettings {
    fn default() -> Self {
        Self {
            rate: 3.0,
            depth: 6.0,
            regen: 5.0,
            mix: 5.0,
        }
    }
}

const FLANGER_HZ: (f32, f32) = (0.03, 4.0);
/// Shortest delay of the sweep, ms, and how far it goes up, octaves.
const FLANGER_MS: f32 = 0.6;
const FLANGER_SWEEP_OCT: f32 = 3.6;
/// The pitch of the wet sound never moves by more than about this.
const FLANGER_DETUNE: f32 = 0.03;
const FLANGER_REGEN: f32 = 0.85;
/// The feedback loses its highs above this: it sings rather than rings.
const FLANGER_LOOP_HZ: f32 = 9_000.0;

/// Flanger: a short delay swept over itself, fed back.
#[derive(Clone, Debug)]
pub struct Flanger {
    sr: f32,
    rate: Smoother,
    sweep: Smoother,
    regen: Smoother,
    mix: Smoother,
    phase: Phase,
    lines: [Line; 2],
    darken: [OnePole; 2],
}

impl Flanger {
    pub fn new() -> Self {
        let mut f = Self {
            sr: 48_000.0,
            rate: Smoother::new(SMOOTH_MS),
            sweep: Smoother::new(SWEEP_SMOOTH_MS),
            regen: Smoother::new(SMOOTH_MS),
            mix: Smoother::new(SMOOTH_MS),
            phase: Phase::default(),
            lines: Default::default(),
            darken: Default::default(),
        };
        f.set(&FlangerSettings::default());
        f.prepare(48_000.0);
        f
    }

    pub fn set(&mut self, s: &FlangerSettings) {
        let hz = rate_hz(s.rate, FLANGER_HZ);
        let swing_ms = FLANGER_DETUNE / (TAU * hz) * 1_000.0;
        let most = ((FLANGER_MS + 2.0 * swing_ms) / FLANGER_MS).log2();
        self.rate.set_target(hz);
        self.sweep
            .set_target(knob(s.depth) * FLANGER_SWEEP_OCT.min(most));
        self.regen.set_target(knob(s.regen) * FLANGER_REGEN);
        self.mix.set_target(knob(s.mix));
    }
}

impl Default for Flanger {
    fn default() -> Self {
        Self::new()
    }
}

impl Stereo for Flanger {
    fn prepare(&mut self, sample_rate: f32) {
        self.sr = sample_rate;
        for sm in [
            &mut self.rate,
            &mut self.sweep,
            &mut self.regen,
            &mut self.mix,
        ] {
            sm.prepare(sample_rate);
        }
        for k in 0..2 {
            let longest = FLANGER_MS * FLANGER_SWEEP_OCT.exp2();
            self.lines[k].prepare(longest * 0.001 * sample_rate);
            self.darken[k].set(FLANGER_LOOP_HZ, sample_rate);
        }
        self.reset();
    }

    fn reset(&mut self) {
        self.phase = Phase::default();
        self.lines.iter_mut().for_each(Line::reset);
        self.darken.iter_mut().for_each(OnePole::reset);
    }

    fn tick(&mut self, l: f32, r: f32) -> (f32, f32) {
        let (sl, sr) = self.phase.next(self.rate.next(), self.sr);
        let sweep = self.sweep.next();
        let regen = self.regen.next();
        let (dry, wet) = mix_gains(self.mix.next());
        let wet = wet * (1.0 - regen * regen).sqrt();
        let mut side = |k: usize, x: f32, lfo: f32| {
            let ms = FLANGER_MS * (sweep * (0.5 + 0.5 * lfo)).exp2();
            let line = &mut self.lines[k];
            let y = line.read(ms * 0.001 * self.sr);
            line.write(x + ANTI_DENORMAL + regen * self.darken[k].lowpass(y));
            dry * x + wet * y
        };
        (side(0, l, sl), side(1, r, sr))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{assert_clean, lows, noise, rms_db, sine};

    fn play(p: &mut impl Stereo, sr: f32, x: &[f32]) -> (Vec<f32>, Vec<f32>) {
        p.prepare(sr);
        x.iter().map(|&x| p.tick(x, x)).unzip()
    }

    #[test]
    fn line_reads_between_samples() {
        let sr = 48_000.0;
        let x = sine(sr, 1_000.0, -6.0, 0.05);
        let mut line = Line::default();
        line.prepare(400.0);
        for (k, &v) in x.iter().enumerate() {
            if k > 400 {
                for d in [2.0f32, 17.25, 100.5, 399.9] {
                    let want = 0.501_19 * (TAU * 1_000.0 * (k as f32 - d) / sr).sin();
                    assert!((line.read(d) - want).abs() < 2e-3, "delay {d}");
                }
            }
            line.write(v);
        }
    }

    /// Corners of the knobs, at every rate: finite, and near the level that
    /// came in.
    #[test]
    fn levels_hold() {
        for sr in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            // In the band of a guitar: the phaser adds up above it.
            let x = lows(&noise(11, -20.0, (4.0 * sr) as usize), sr, 3_000.0);
            let skip = (0.5 * sr) as usize;
            for v in [0.0, 5.0, 10.0] {
                let mut c = Chorus::new();
                c.set(&ChorusSettings {
                    rate: v,
                    depth: v,
                    mix: 4.0,
                });
                let mut p = Phaser::new();
                p.set(&PhaserSettings {
                    rate: v,
                    depth: v,
                    feedback: v,
                });
                let mut f = Flanger::new();
                f.set(&FlangerSettings {
                    rate: v,
                    depth: v,
                    regen: v,
                    mix: 5.0,
                });
                for (name, (l, r)) in [
                    ("chorus", play(&mut c, sr, &x)),
                    ("phaser", play(&mut p, sr, &x)),
                    ("flanger", play(&mut f, sr, &x)),
                ] {
                    for y in [&l, &r] {
                        assert_clean(y);
                        let d = rms_db(&y[skip..]) - rms_db(&x[skip..]);
                        assert!(d.abs() < 3.0, "{name} {v} at {sr}: {d} dB");
                    }
                }
            }
        }
    }

    /// The chorus never bends a note by more than its limit, however fast.
    #[test]
    fn chorus_stays_in_tune() {
        let sr = 48_000.0;
        let x = sine(sr, 1_000.0, -6.0, 2.0);
        for rate in [0.0, 4.0, 10.0] {
            let mut c = Chorus::new();
            c.set(&ChorusSettings {
                rate,
                depth: 10.0,
                mix: 10.0,
            });
            let (l, _) = play(&mut c, sr, &x);
            let up: Vec<f32> = l[9_600..]
                .windows(2)
                .enumerate()
                .filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0)
                .map(|(k, w)| k as f32 + w[0] / (w[0] - w[1]))
                .collect();
            // Over ten periods, for the precision of f32.
            for w in up.windows(11) {
                let hz = 10.0 * sr / (w[10] - w[0]);
                assert!((hz / 1_000.0 - 1.0).abs() < 0.017, "{hz} Hz at RATE {rate}");
            }
        }
    }

    /// The two sides move apart; a mono input still gives the same tone.
    #[test]
    fn sides_differ() {
        let x = noise(12, -20.0, 96_000);
        let (l, r) = play(&mut Chorus::new(), 48_000.0, &x);
        let side: Vec<f32> = l.iter().zip(&r).map(|(l, r)| l - r).collect();
        assert!(rms_db(&side) - rms_db(&l) > -20.0);
        assert!((rms_db(&l) - rms_db(&r)).abs() < 0.5);
    }

    #[test]
    fn silence_stays_silent() {
        let x = vec![0.0; 48_000];
        let mut f = Flanger::new();
        f.set(&FlangerSettings {
            regen: 10.0,
            ..Default::default()
        });
        for (l, _) in [
            play(&mut Chorus::new(), 48_000.0, &x),
            play(&mut Phaser::new(), 48_000.0, &x),
            play(&mut f, 48_000.0, &x),
        ] {
            assert!(l.iter().all(|y| y.abs() < 1e-15));
        }
    }
}
