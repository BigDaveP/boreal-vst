//! Plays the guitar higher or lower, chords included, without changing its
//! speed.
//!
//! A read head goes through the last few hundredths of a second faster or
//! slower than they were written. Before it runs out of sound it jumps to a
//! place where the wave looks the same (the best correlation around it, found
//! between samples), and the two places cross-fade. A held note goes through
//! the jumps untouched.
//!
//! It gives the moved sound alone, up to 25 ms late going down and 35 going up;
//! a `mix` adds the guitar.

use crate::engine::{ANTI_DENORMAL, Ramp};
use boreal_dsp::util::{Biquad, BiquadKind};
use std::sync::OnceLock;

/// Points of the interpolation, and its places between two samples.
const TAPS: usize = 16;
const PLACES: usize = 128;
/// Nearest the head goes to now: half the interpolation.
const NEAR: f64 = (TAPS / 2 + 1) as f64;
/// The cross-fade, at the slowest.
const FADE_MS: f32 = 8.0;
/// Shortest and longest jump: one wave of the lowest string of a guitar in B,
/// and two of a guitar in E.
const JUMP_MS: [f32; 2] = [6.0, 25.0];
/// What is compared to choose a jump.
const LOOK_MS: f32 = 10.0;
/// The first search is made at about this rate.
const COARSE_HZ: f32 = 12_000.0;
/// Highest ratio: two octaves up.
const HIGHEST: f32 = 4.0;

type Kernel = [[f32; TAPS]; PLACES + 1];

/// Windowed sinc: `kernel[place][k]` weighs the sample `k - TAPS / 2 + 1`
/// after the one just before the point.
fn kernel() -> &'static Kernel {
    static KERNEL: OnceLock<Box<Kernel>> = OnceLock::new();
    KERNEL.get_or_init(|| {
        let mut all = Box::new([[0.0; TAPS]; PLACES + 1]);
        // Zeroth-order Bessel function, for a Kaiser window.
        let bessel = |x: f64| {
            let (mut sum, mut term) = (1.0, 1.0);
            for k in 1..32 {
                term *= (x / (2.0 * f64::from(k))).powi(2);
                sum += term;
            }
            sum
        };
        const BETA: f64 = 7.0;
        const CUT: f64 = 0.92;
        for (place, row) in all.iter_mut().enumerate() {
            let f = place as f64 / PLACES as f64;
            let mut sum = 0.0;
            let mut w = [0.0; TAPS];
            for (k, w) in w.iter_mut().enumerate() {
                let t = k as f64 - (TAPS / 2 - 1) as f64 - f;
                let u = t / (TAPS / 2) as f64;
                let window = bessel(BETA * (1.0 - u * u).max(0.0).sqrt()) / bessel(BETA);
                let x = std::f64::consts::PI * CUT * t;
                *w = window * if x.abs() < 1e-9 { 1.0 } else { x.sin() / x };
                sum += *w;
            }
            for (r, w) in row.iter_mut().zip(w) {
                *r = (w / sum) as f32;
            }
        }
        all
    })
}

/// The last samples, always in one piece: each is written twice.
#[derive(Clone, Debug, Default)]
struct Tape {
    buf: Vec<f32>,
    pos: usize,
}

impl Tape {
    fn prepare(&mut self, samples: usize) {
        self.buf = vec![0.0; 2 * samples];
        self.pos = 0;
    }

    fn len(&self) -> usize {
        self.buf.len() / 2
    }

    fn write(&mut self, x: f32) {
        let n = self.len();
        self.pos = if self.pos + 1 == n { 0 } else { self.pos + 1 };
        self.buf[self.pos] = x;
        self.buf[self.pos + n] = x;
    }

    /// `count` samples in the order they came; the last is `back` before now.
    fn slice(&self, back: usize, count: usize) -> &[f32] {
        let end = self.pos + self.len() + 1 - back.min(self.len() - count);
        &self.buf[end - count..end]
    }
}

#[derive(Clone, Debug, Default)]
pub struct Shifter {
    tape: Tape,
    /// The same at `COARSE_HZ`, for the search.
    rough: Tape,
    step: usize,
    sum: f32,
    count: usize,
    /// Keeps what would fold once moved up.
    guard: [Biquad; 2],
    ratio: Ramp,
    /// Samples between now and the head.
    at: f64,
    /// The place it leaves, how far the fade is, its step, and how much the
    /// two places look alike.
    old: f64,
    fade: f32,
    fade_step: f32,
    alike: f32,
    rate: f32,
}

fn dot(a: &[f32], b: &[f32], stride: usize) -> f32 {
    if stride == 1 {
        let ((a8, a), (b8, b)) = (a.as_chunks::<8>(), b.as_chunks::<8>());
        let rest: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
        let mut sum = [0.0f32; 8];
        for (a, b) in a8.iter().zip(b8) {
            for ((s, x), y) in sum.iter_mut().zip(a).zip(b) {
                *s += x * y;
            }
        }
        return rest + sum.iter().sum::<f32>();
    }
    let pairs = a.iter().step_by(stride).zip(b.iter().step_by(stride));
    pairs.map(|(x, y)| x * y).sum()
}

impl Shifter {
    pub fn prepare(&mut self, rate: f32) {
        self.rate = rate;
        self.step = ((rate / COARSE_HZ).round() as usize).max(1);
        let ms = FADE_MS + JUMP_MS[1] + LOOK_MS + 10.0;
        let samples = (ms * 0.001 * rate) as usize + 4 * TAPS;
        self.tape.prepare(samples);
        self.rough.prepare(samples / self.step + 8);
        // Computed here, not on the first sample.
        kernel();
        self.reset();
    }

    pub fn reset(&mut self) {
        self.tape.buf.fill(0.0);
        self.rough.buf.fill(0.0);
        self.guard.iter_mut().for_each(Biquad::reset);
        (self.sum, self.count) = (0.0, 0);
        self.at = NEAR + f64::from(JUMP_MS[0] * 0.001 * self.rate);
        self.fade = 1.0;
    }

    pub fn update(&mut self, semitones: f32, moved: bool, jump: bool, n: usize) {
        let ratio = (semitones / 12.0).exp2().min(HIGHEST);
        self.ratio.to(ratio, n, jump);
        if moved {
            let hz = self.rate * (0.45 / ratio.max(1.0));
            // Butterworth, 24 dB per octave.
            for (b, q) in self.guard.iter_mut().zip([0.541, 1.307]) {
                b.set(BiquadKind::LowPass, self.rate, hz, q, 0.0);
            }
        }
    }

    #[inline]
    fn read(&self, back: f64) -> f32 {
        let whole = back.ceil();
        let place = ((whole - back) * PLACES as f64) as f32;
        let whole = whole as usize;
        let i = (place as usize).min(PLACES - 1);
        let f = place - i as f32;
        let (a, b) = (&kernel()[i], &kernel()[i + 1]);
        let x = self.tape.slice(whole - TAPS / 2, TAPS);
        let mut sum = [0.0f32; 8];
        for (k, x) in x.iter().enumerate() {
            sum[k & 7] += x * (a[k] + f * (b[k] - a[k]));
        }
        sum.iter().sum()
    }

    /// The best jump from the head, in samples, and how much the two places
    /// look alike (0 to 1). `later`: to an older sound.
    fn search(&self, later: bool, ratio: f64, fade: f64) -> (f64, f32) {
        let samples = |ms: f32| (ms * 0.001 * self.rate) as usize;
        let look = samples(LOOK_MS);
        let [least, most] = JUMP_MS.map(samples);
        // What is compared ends where the fade does, if it is there already.
        let end = (self.at - ratio * fade).max(if later { 0.0 } else { most as f64 }) as usize;

        let (s, tape) = (self.step, &self.rough);
        let (end_s, look_s) = (end / s, look / s);
        let here = tape.slice(end_s, look_s);
        let power = dot(here, here, 1);
        if power < 1e-9 {
            return (0.5 * (least + most) as f64, 0.0);
        }
        let place = |j: usize| if later { end_s + j } else { end_s - j };
        let mut best = (f32::MIN, least / s);
        // One step inside, so that the search around it stays in range.
        let (from, to) = (least.div_ceil(s) + 1, most / s - 1);
        for j in from..=to {
            let there = tape.slice(place(j), look_s);
            let like = dot(here, there, 1) / (power * dot(there, there, 1)).sqrt().max(1e-9);
            // Between equals, the longest: fewer jumps.
            let like = like + 0.02 * (j - from) as f32 / (to - from) as f32;
            if like > best.0 {
                best = (like, j);
            }
        }

        // Again around it, sample by sample.
        let tape = &self.tape;
        let place = |j: usize| if later { end + j } else { end - j };
        let here = tape.slice(end, look);
        let power = dot(here, here, 2);
        let like = |j: usize| {
            let there = tape.slice(place(j), look);
            dot(here, there, 2) / (power * dot(there, there, 2)).sqrt().max(1e-9)
        };
        let mid = best.1 * s;
        let (from, to) = (mid - s, mid + s);
        let mut top = (f32::MIN, from);
        for j in from..=to {
            let l = like(j);
            if l > top.0 {
                top = (l, j);
            }
        }
        // Between samples: the top of the parabola through three of them.
        let (l, j) = top;
        let mut jump = j as f64;
        if j > from && j < to {
            let (a, b) = (like(j - 1), like(j + 1));
            let bend = a - 2.0 * l + b;
            if bend < 0.0 {
                jump += f64::from((0.5 * (a - b) / bend).clamp(-0.5, 0.5));
            }
        }
        (jump, l.clamp(0.0, 1.0))
    }

    pub fn process(&mut self, x: &mut [f32]) {
        let least_fade = FADE_MS * 0.001 * self.rate;
        let most = f64::from(JUMP_MS[1] * 0.001 * self.rate);
        for v in x {
            let [low, high] = &mut self.guard;
            let s = high.tick(low.tick(*v + ANTI_DENORMAL));
            self.tape.write(s);
            self.sum += s;
            self.count += 1;
            if self.count == self.step {
                self.rough.write(self.sum / self.step as f32);
                (self.sum, self.count) = (0.0, 0);
            }

            let ratio = f64::from(self.ratio.next());
            if self.fade >= 1.0 {
                let fade = f64::from(least_fade) / (ratio - 1.0).max(1.0);
                let later = ratio > 1.0;
                let due = if later {
                    self.at <= NEAR + (ratio - 1.0) * fade + 1.0
                } else {
                    ratio < 1.0 && self.at >= NEAR + most + 1.0
                };
                if due {
                    let (jump, alike) = self.search(later, ratio, fade);
                    self.old = self.at;
                    self.at += if later { jump } else { -jump };
                    self.alike = alike;
                    self.fade = 0.0;
                    self.fade_step = 1.0 / fade as f32;
                }
            }
            let mut y = self.read(self.at);
            if self.fade < 1.0 {
                let t = self.fade;
                let b = t * t * (3.0 - 2.0 * t);
                let a = 1.0 - b;
                // Two places that differ add up as powers, two alike as levels.
                let even = (a * a + b * b + 2.0 * a * b * self.alike).sqrt();
                y = (a * self.read(self.old) + b * y) / even;
                self.fade += self.fade_step;
                self.old = (self.old + 1.0 - ratio).max(NEAR);
            }
            self.at = (self.at + 1.0 - ratio).max(NEAR);
            *v = y;
        }
    }
}
