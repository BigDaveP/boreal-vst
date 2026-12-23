//! Minimum-phase polyphase IIR oversampler.
//!
//! A cascade of 2x stages. Each stage is a half-band filter made of two
//! parallel chains of first-order allpass sections (the polyphase IIR
//! half-band of Valimaki & Laakso, as popularised by the "hiir" library):
//!
//! ```text
//! H(z) = 1/2 * (A0(z^2) + z^-1 * A1(z^2)),   Ai(z^2) = prod (a + z^-2) / (1 + a z^-2)
//! ```
//!
//! The coefficients come from an elliptic half-band prototype and are
//! computed at construction. The response is power-complementary, so the
//! passband ripple is negligible (about 1e-10 dB) while the stopband reaches
//! at least [`ATTENUATION_DB`]. Being recursive with no look-ahead, the
//! filters have a low, near-constant group delay in the audio band (a few
//! samples), unlike linear-phase FIR half-bands.
//!
//! Transition bands are given as a fraction of the stage's *oversampled* rate
//! (hiir convention): with width `t`, the passband ends at `(0.25 - t/2)` and
//! the stopband starts at `(0.25 + t/2)` times that rate. The first stage
//! (base rate <-> 2x) uses [`TRANSITION`] = 0.05: at 48 kHz the passband
//! reaches 21.6 kHz and the stopband starts at 26.4 kHz.
//!
//! Later stages use relaxed transitions (fewer sections, less CPU and delay)
//! with no loss of protection. Every stage still has at least 100 dB of
//! stopband, and stage `k` is given the widest transition for which its
//! passband edge reaches the previous stage's stopband edge
//! (`fp_k >= fs_(k-1)`). Then, when decimating, whatever stage `k` lets
//! alias (it lands between `fp_k` and its output Nyquist) falls in the
//! stopband of stage `k - 1`, which removes it by at least 100 dB; and when
//! upsampling, stage `k` removes the images of everything stage `k - 1` let
//! through. With the 0.05 first stage this gives transitions of 0.225
//! (stage 2, 4 coefficients) and 0.1375 (stage 3, 5 coefficients) against
//! 8 coefficients for stage 1.

use std::f64::consts::PI;

/// Minimum stopband attenuation of every half-band stage, in dB.
pub const ATTENUATION_DB: f64 = 100.0;
/// Transition width of the first (sharpest) stage, as a fraction of its oversampled rate.
pub const TRANSITION: f64 = 0.05;

/// Tiny DC offset fed into every filter chain so that the recursive states
/// settle at a normal float instead of decaying into denormals on silence.
/// At -400 dBFS it is far below anything audible or measurable.
const ANTI_DENORMAL: f32 = 1e-20;

/// Elliptic parameters `(k, q)` of a half-band with transition width `t`.
fn transition_params(t: f64) -> (f64, f64) {
    let k = ((1.0 - 2.0 * t) * PI / 4.0).tan().powi(2);
    let kksqrt = (1.0 - k * k).powf(0.25);
    let e = 0.5 * (1.0 - kksqrt) / (1.0 + kksqrt);
    let e4 = e.powi(4);
    let q = e * (1.0 + e4 * (2.0 + e4 * (15.0 + 150.0 * e4)));
    (k, q)
}

/// Number of allpass coefficients needed for `attenuation_db` with nome `q`.
fn coef_count(attenuation_db: f64, q: f64) -> usize {
    let attn_p2 = 10f64.powf(-attenuation_db / 10.0);
    let a = attn_p2 / (1.0 - attn_p2);
    let mut order = ((a * a / 16.0).ln() / q.ln()).ceil() as usize;
    if order.is_multiple_of(2) {
        order += 1;
    }
    order.max(3) / 2
}

/// Sum of a theta-function series; stops once the terms vanish.
fn series(mut term: impl FnMut(i32) -> f64, start: i32) -> f64 {
    let mut sum = 0.0;
    let mut i = start;
    loop {
        let t = term(i);
        sum += t;
        if t.abs() <= 1e-100 || i > 1000 {
            return sum;
        }
        i += 1;
    }
}

/// Allpass coefficients of the half-band, ascending. Even indices belong to
/// path A0, odd ones to path A1.
pub fn halfband_coefs(attenuation_db: f64, transition: f64) -> Vec<f64> {
    let (k, q) = transition_params(transition);
    let n = coef_count(attenuation_db, q);
    let order = (2 * n + 1) as f64;
    (1..=n)
        .map(|c| {
            let c = c as f64;
            let sign = |i: i32| if i % 2 == 0 { 1.0 } else { -1.0 };
            let num = series(
                |i| {
                    let i_f = i as f64;
                    q.powf(i_f * (i_f + 1.0)) * ((2.0 * i_f + 1.0) * c * PI / order).sin() * sign(i)
                },
                0,
            ) * q.powf(0.25);
            let den = series(
                |i| {
                    let i_f = i as f64;
                    q.powf(i_f * i_f) * (2.0 * i_f * c * PI / order).cos() * sign(i)
                },
                1,
            ) + 0.5;
            let ww = num / den;
            let wwsq = ww * ww;
            let x = ((1.0 - wwsq * k) * (1.0 - wwsq / k)).sqrt() / (1.0 + wwsq);
            (1.0 - x) / (1.0 + x)
        })
        .collect()
}

/// Transition width of each stage of a `stages`-stage cascade (see the module doc).
fn stage_transitions(stages: usize) -> Vec<f64> {
    let mut out = Vec::with_capacity(stages);
    // Stopband edge of the previous stage, in units of the base rate.
    let mut prev_stop = 0.0;
    for k in 1..=stages {
        let rate = (1usize << k) as f64;
        let t = if k == 1 {
            TRANSITION
        } else {
            2.0 * (0.25 - prev_stop / rate)
        };
        prev_stop = (0.25 + t / 2.0) * rate;
        out.push(t);
    }
    out
}

/// Chain of first-order allpass sections `(a + v) / (1 + a v)`, `v` one
/// sample at the stage's low rate. `mem[j]` is the previous input of section
/// `j`; `mem[last]` is the previous output of the chain.
#[derive(Clone, Debug)]
struct AllpassChain {
    coefs: Vec<f32>,
    mem: Vec<f32>,
}

impl AllpassChain {
    fn new(coefs: Vec<f32>) -> Self {
        let mem = vec![0.0; coefs.len() + 1];
        Self { coefs, mem }
    }

    #[inline]
    fn tick(&mut self, input: f32) -> f32 {
        let mut x = input + ANTI_DENORMAL;
        for (j, &a) in self.coefs.iter().enumerate() {
            let y = a * (x - self.mem[j + 1]) + self.mem[j];
            self.mem[j] = x;
            x = y;
        }
        let last = self.coefs.len();
        self.mem[last] = x;
        x
    }

    fn reset(&mut self) {
        self.mem.fill(0.0);
    }

    fn copy_state(&mut self, other: &Self) {
        self.mem.copy_from_slice(&other.mem);
    }

    /// Group delay in high-rate samples at `w` (radians per high-rate sample).
    fn group_delay(&self, w: f64) -> f64 {
        let c2 = (2.0 * w).cos();
        self.coefs
            .iter()
            .map(|&a| {
                let a = a as f64;
                2.0 * (1.0 - a * a) / (1.0 + 2.0 * a * c2 + a * a)
            })
            .sum()
    }
}

/// Polyphase half-band filter: path A0 (even coefficients) and A1 (odd ones).
#[derive(Clone, Debug)]
struct HalfBand {
    a0: AllpassChain,
    a1: AllpassChain,
}

impl HalfBand {
    fn new(coefs: &[f64]) -> Self {
        let pick = |parity: usize| {
            coefs
                .iter()
                .skip(parity)
                .step_by(2)
                .map(|&c| c as f32)
                .collect::<Vec<_>>()
        };
        Self {
            a0: AllpassChain::new(pick(0)),
            a1: AllpassChain::new(pick(1)),
        }
    }

    fn reset(&mut self) {
        self.a0.reset();
        self.a1.reset();
    }

    fn copy_state(&mut self, other: &Self) {
        self.a0.copy_state(&other.a0);
        self.a1.copy_state(&other.a1);
    }

    /// Group delay of `H` in high-rate samples at `w` (radians per high-rate
    /// sample), valid in the passband where both paths are in phase.
    fn group_delay(&self, w: f64) -> f64 {
        0.5 * (self.a0.group_delay(w) + 1.0 + self.a1.group_delay(w))
    }

    /// 2x interpolation (gain 2 on the zero-stuffed signal):
    /// `out[2n] = A0(x)[n]`, `out[2n + 1] = A1(x)[n]`.
    #[inline]
    fn upsample(&mut self, input: &[f32], out: &mut [f32]) {
        for (&x, pair) in input.iter().zip(out.as_chunks_mut::<2>().0) {
            pair[0] = self.a0.tick(x);
            pair[1] = self.a1.tick(x);
        }
    }

    /// One decimated sample from the pair `(x[2n], x[2n + 1])`: `(h * x)[2n + 1]`.
    #[inline]
    fn decimate_pair(&mut self, even: f32, odd: f32) -> f32 {
        0.5 * (self.a0.tick(odd) + self.a1.tick(even))
    }

    /// 2x decimation: `out[n] = (h * input)[2n + 1]`.
    #[inline]
    fn downsample(&mut self, input: &[f32], out: &mut [f32]) {
        for (pair, y) in input.as_chunks::<2>().0.iter().zip(out.iter_mut()) {
            *y = self.decimate_pair(pair[0], pair[1]);
        }
    }

    /// 2x decimation in place into `buf[..buf.len() / 2]`.
    #[inline]
    fn downsample_in_place(&mut self, buf: &mut [f32]) {
        for n in 0..buf.len() / 2 {
            buf[n] = self.decimate_pair(buf[2 * n], buf[2 * n + 1]);
        }
    }
}

#[derive(Clone, Debug)]
struct Stage {
    up: HalfBand,
    down: HalfBand,
}

/// Oversamples a block, runs a closure at the high rate, and decimates back.
#[derive(Clone, Debug)]
pub struct Oversampler {
    factor: usize,
    stages: Vec<Stage>,
    max_block: usize,
    /// Two buffers of `factor * max_block` samples: the block handed to the
    /// closure, and the other side of the ping-pong between stages.
    block: Vec<f32>,
    scratch: Vec<f32>,
    latency: usize,
    group_delay: f64,
}

impl Oversampler {
    /// `factor` must be 2, 4 or 8. Computes the filter coefficients.
    pub fn new(factor: usize) -> Self {
        assert!(
            matches!(factor, 2 | 4 | 8),
            "oversampling factor must be 2, 4 or 8, got {factor}"
        );
        let n_stages = factor.trailing_zeros() as usize;
        let stages = stage_transitions(n_stages)
            .into_iter()
            .map(|t| {
                let coefs = halfband_coefs(ATTENUATION_DB, t);
                Stage {
                    up: HalfBand::new(&coefs),
                    down: HalfBand::new(&coefs),
                }
            })
            .collect();
        Self {
            factor,
            stages,
            max_block: 0,
            block: Vec::new(),
            scratch: Vec::new(),
            latency: 0,
            group_delay: 0.0,
        }
    }

    pub fn factor(&self) -> usize {
        self.factor
    }

    /// Off the audio thread: allocates the oversampled buffers, clears the
    /// filters and computes the latency for `sample_rate`.
    pub fn prepare(&mut self, sample_rate: f32, max_block: usize) {
        self.max_block = max_block;
        let len = self.factor * max_block;
        self.block = vec![0.0; len];
        self.scratch = vec![0.0; len];
        self.reset();
        self.group_delay = self.group_delay_samples(sample_rate as f64, 1_000.0);
        self.latency = self.group_delay.round() as usize;
    }

    /// Clears the filter states (no allocation).
    pub fn reset(&mut self) {
        for s in &mut self.stages {
            s.up.reset();
            s.down.reset();
        }
    }

    /// Takes the filter states of `other`, which has the same factor (no
    /// allocation).
    pub fn copy_state(&mut self, other: &Self) {
        for (s, o) in self.stages.iter_mut().zip(&other.stages) {
            s.up.copy_state(&o.up);
            s.down.copy_state(&o.down);
        }
    }

    /// Group delay of the whole up/down chain (identity in between), in
    /// samples at the base rate `sr`, at `hz`.
    ///
    /// Stage `k` (k = 1 nearest the base rate) runs its filters at
    /// `2^k * sr`. Up then down filtering delays by `2 * gd` high-rate
    /// samples, minus the one high-rate sample gained by decimating on odd
    /// phases (`(h * x)[2n + 1]`), i.e. `gd - 0.5` low-rate samples, which
    /// is `(gd - 0.5) / 2^(k-1)` base-rate samples.
    fn group_delay_samples(&self, sr: f64, hz: f64) -> f64 {
        self.stages
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let high_rate = sr * (2usize << i) as f64;
                let gd = s.up.group_delay(2.0 * PI * hz / high_rate);
                (gd - 0.5) / (1usize << i) as f64
            })
            .sum()
    }

    /// Audio thread: upsamples `buf`, calls `f` on the oversampled block
    /// (`buf.len() * factor` samples), then decimates back into `buf`.
    ///
    /// `buf.len()` should be at most `max_block`; a longer block is processed
    /// in `max_block` chunks (`f` is then called once per chunk), with the
    /// same result. An empty block does nothing. Before `prepare`, `buf` is
    /// left untouched and `f` is not called.
    pub fn process(&mut self, buf: &mut [f32], mut f: impl FnMut(&mut [f32])) {
        if self.max_block == 0 {
            return; // not prepared
        }
        for chunk in buf.chunks_mut(self.max_block) {
            self.process_chunk(chunk, &mut f);
        }
    }

    fn process_chunk(&mut self, buf: &mut [f32], f: &mut impl FnMut(&mut [f32])) {
        let mut hi = std::mem::take(&mut self.block);
        let len = buf.len() * self.factor;
        self.upsample(buf, &mut hi[..len]);
        f(&mut hi[..len]);
        self.downsample(&mut hi[..len], buf);
        self.block = hi;
    }

    /// The first half of [`process`](Self::process) alone, for a processor
    /// whose oversampled part has several inputs: one oversampler for each.
    /// `input` is at most `max_block` long, and `hi` `factor` times as long.
    pub fn upsample(&mut self, input: &[f32], hi: &mut [f32]) {
        debug_assert_eq!(hi.len(), input.len() * self.factor);
        // Ping-pong between `hi` and the scratch, so as to end in `hi`.
        let mut len = input.len();
        let mut in_hi = self.stages.len() % 2 == 1;
        let first = if in_hi {
            &mut *hi
        } else {
            &mut self.scratch[..]
        };
        self.stages[0].up.upsample(input, &mut first[..2 * len]);
        len *= 2;
        for stage in &mut self.stages[1..] {
            let (src, dst) = if in_hi {
                (&*hi, &mut self.scratch[..])
            } else {
                (&self.scratch[..], &mut *hi)
            };
            stage.up.upsample(&src[..len], &mut dst[..2 * len]);
            len *= 2;
            in_hi = !in_hi;
        }
    }

    /// The second half of [`process`](Self::process) alone, for each output of
    /// the oversampled part. Uses `hi` as its scratch.
    pub fn downsample(&mut self, hi: &mut [f32], out: &mut [f32]) {
        debug_assert_eq!(hi.len(), out.len() * self.factor);
        let mut len = hi.len();
        // In place, last stage first, then stage 1 into `out`.
        for stage in self.stages[1..].iter_mut().rev() {
            stage.down.downsample_in_place(&mut hi[..len]);
            len /= 2;
        }
        self.stages[0].down.downsample(&hi[..len], out);
    }

    /// Added latency in base-rate samples: the group delay at 1 kHz, rounded.
    /// Depends only on the sample rate given to `prepare`.
    pub fn latency(&self) -> usize {
        self.latency
    }

    /// The group delay at 1 kHz in base-rate samples, unrounded, for a
    /// processor that adds its own fixed delay before rounding.
    pub fn group_delay(&self) -> f64 {
        self.group_delay
    }
}
