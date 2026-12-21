//! Tuner: pitch detection from 30 Hz to 1.3 kHz within one cent, and
//! nearest-note naming.
//!
//! The input is low-passed (flat to 1.45 kHz) and decimated to about 5.5 kHz
//! by a polyphase Kaiser FIR, then high-passed at 20 Hz. Every 128 decimated
//! samples (never more than once per 1024 input samples) the latest 1024
//! decimated samples (about 186 ms) are analysed:
//!
//! 1. level gate: a peak below -60 dBFS gives no reading;
//! 2. coarse period and clarity by MPM (McLeod: normalised square difference
//!    function, autocorrelation through an FFT) on a copy of the signal
//!    low-passed at 500 Hz, where the nearly harmonic low partials dominate
//!    the high ones that string stiffness detunes;
//! 3. fine frequency from the phase advance of the first three partials
//!    between two Blackman-Harris windowed frames 256 decimated samples apart
//!    (a phase-vocoder estimate, unbiased for a steady or decaying partial),
//!    `f_n / n` averaged with weights that favour the fundamental unless noise
//!    makes it less reliable than the stiffness offset of the harmonics;
//! 4. octave check: when the fundamental is weak, MPM can lock on the 2nd or
//!    3rd harmonic; the reading moves down to `f / m` when that period is as
//!    clear and the spectrum holds partials of `f / m` that are not partials
//!    of `f`, clear of the noise floor;
//! 5. polyphony filter: a single string always sounds its fundamental, even
//!    when it is 40 dB under the harmonics. A chord does not sound its common
//!    subharmonic: the notes of an open E major (E2 B2 E3 G#3 B3 E4) are
//!    nearly harmonics 2, 3, 4, 5, 6 and 8 of E1, so MPM finds the E1 period
//!    clear, or the octave check moves down to it from E2 on the strength of
//!    B2 (harmonic 3). The reading is dropped unless the spectrum holds a
//!    partial at the reading itself: a peak no more than 50 dB under the
//!    strongest bin, whose own phase-derived frequency is within a quarter
//!    of a bin of the reading (so that 50 or 60 Hz mains hum cannot stand in
//!    for it). The test chords (synthetic and recorded) then read nothing.
//!    Chosen over a share-of-energy rule on the partials at `f` and `2 f`:
//!    on the test signals the partial at `2 f` of the E1 reading (E2) holds
//!    up to 9 % of the energy, more than the partials at `f` and `2 f` of
//!    some single plucked strings (0.1 %), so no threshold separated them;
//! 6. clarity gate (below 0.9 gives no reading) and range gate (25-1500 Hz).
//!
//! `push` never allocates: every buffer and FFT plan is made in `new`.

use crate::util::{Biquad, BiquadKind};
use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};
use std::f32::consts::PI;
use std::sync::Arc;

/// Range offered for the reference A4.
pub const A4_RANGE_HZ: (f32, f32) = (432.0, 446.0);

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// Target rate of the decimated analysis signal.
const ANALYSIS_RATE_HZ: f32 = 5500.0;
/// Decimation filter: flat up to here, then down by `FIR_ATTEN_DB` at the
/// decimated Nyquist frequency.
const FIR_PASS_HZ: f32 = 1450.0;
const FIR_ATTEN_DB: f32 = 80.0;
/// Removes DC and slow drift from the decimated signal.
const HIGHPASS_HZ: f32 = 20.0;
/// The period detector sees the signal low-passed here, so that the clear,
/// nearly harmonic low partials dominate the high ones, which stiffness
/// detunes (and the fundamental gains over its octave).
const MPM_LOWPASS_HZ: f32 = 500.0;
/// Analysis frame, in decimated samples.
const FRAME: usize = 1024;
/// Distance between the two frames of the phase estimate.
const PHASE_HOP: usize = 256;
/// Decimated samples kept for the analysis.
const SPAN: usize = FRAME + PHASE_HOP;
/// History buffer capacity (the oldest samples are dropped when it fills).
const HISTORY: usize = 4 * FRAME;
/// Analysis hop, in decimated samples (raised so that an analysis never
/// happens more than once per 1024 input samples).
const ANALYSIS_HOP: usize = 128;
const MIN_INPUT_PER_ANALYSIS: usize = 1024;
/// Readings outside this range are dropped. The period search covers lags
/// from 2 samples (half the decimated rate) to `rate / MIN_HZ`, so that a tone
/// above the range is seen as such rather than as the missing fundamental of
/// a note an octave below.
const MIN_HZ: f32 = 25.0;
const MAX_HZ: f32 = 1500.0;
/// MPM: first key maximum within this fraction of the highest one.
const MPM_K: f32 = 0.9;
/// No reading below this clarity or this peak level.
pub const MIN_CLARITY: f32 = 0.9;
pub const MIN_LEVEL_DBFS: f32 = -60.0;
/// How far (in cents) `f_n / n` may sit from the fundamental because of
/// string stiffness, for n = 1, 2, 3 (inharmonicity B = 2e-4, twice that of
/// a typical wound string): weighs the harmonics against the fundamental.
const STIFFNESS_CENTS: [f32; 3] = [0.0, 0.5, 1.4];
const CENT: f64 = 5.778e-4; // 2^(1/1200) - 1
/// Smallest level of the partials of `f / m` (relative to those of `f`) that
/// moves the reading down to `f / m`; lower when the previous reading was
/// already `f / m`, so a note does not jump up an octave as it decays.
const SUBHARMONIC_MIN: f32 = 0.01; // -40 dB
const SUBHARMONIC_HELD: f32 = 0.001; // -60 dB
/// Partials count only this many noise standard deviations above zero (a
/// Rayleigh-distributed noise bin exceeds 6 sigma with probability 1.5e-8).
const NOISE_MARGIN: f32 = 6.0;
/// Bins this close to a partial of the coarse pitch are left out of the
/// noise estimate (the Blackman-Harris main lobe spans 4 bins each side).
const NOISE_CLEARANCE_BINS: f32 = 3.0;
/// The measured partial must be within this of the strongest spectral bin
/// (in `refine`, and for the fundamental in the polyphony filter).
const PARTIAL_MIN: f32 = 0.003_16; // -50 dB
/// Polyphony filter: largest distance between the fundamental's own
/// phase-derived frequency and the reading. On the test strings it stays
/// within 0.11 bin (the weakest fundamentals, 40 dB down, at 31 Hz).
const FUNDAMENTAL_TOLERANCE_BINS: f32 = 0.25;

/// One pitch measurement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub freq_hz: f32,
    /// MPM peak of the normalised square difference function (1 = perfectly periodic).
    pub clarity: f32,
}

/// Nearest equal-tempered note to a frequency.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteReading {
    pub midi: i32,
    pub name: &'static str,
    pub octave: i32,
    /// Deviation from the note, in cents (positive = sharp).
    pub cents: f32,
}

/// Nearest note to `freq_hz` with A4 tuned to `a4_hz`, brought into
/// `A4_RANGE_HZ` (440 Hz if it is not finite). `None` when `freq_hz` is not
/// a finite, positive frequency.
pub fn nearest_note(freq_hz: f32, a4_hz: f32) -> Option<NoteReading> {
    if !freq_hz.is_finite() || freq_hz <= 0.0 {
        return None;
    }
    let a4 = if a4_hz.is_finite() {
        a4_hz.clamp(A4_RANGE_HZ.0, A4_RANGE_HZ.1)
    } else {
        440.0
    };
    let semis = 69.0 + 12.0 * (freq_hz as f64 / a4 as f64).log2();
    let midi = semis.round();
    let cents = (100.0 * (semis - midi)) as f32;
    let midi = midi as i32;
    Some(NoteReading {
        midi,
        name: NOTE_NAMES[midi.rem_euclid(12) as usize],
        octave: midi.div_euclid(12) - 1,
        cents,
    })
}

/// Polyphase FIR decimator (symmetric taps, so the history order is irrelevant).
struct Decimator {
    taps: Vec<f32>,
    /// Each sample is written twice, `len` apart, so the last `len` samples
    /// are always contiguous.
    hist: Vec<f32>,
    pos: usize,
    factor: usize,
    phase: usize,
}

impl Decimator {
    fn new(sample_rate: f32, factor: usize) -> Self {
        let out_rate = sample_rate / factor as f32;
        let taps = if factor == 1 {
            vec![1.0]
        } else {
            kaiser_lowpass(sample_rate, FIR_PASS_HZ, 0.5 * out_rate, FIR_ATTEN_DB)
        };
        let len = taps.len();
        Self {
            taps,
            hist: vec![0.0; 2 * len],
            pos: 0,
            factor,
            phase: 0,
        }
    }

    fn reset(&mut self) {
        self.hist.fill(0.0);
        self.pos = 0;
        self.phase = 0;
    }

    #[inline]
    fn push(&mut self, x: f32) -> Option<f32> {
        let len = self.taps.len();
        self.hist[self.pos] = x;
        self.hist[self.pos + len] = x;
        self.pos += 1;
        if self.pos == len {
            self.pos = 0;
        }
        self.phase += 1;
        if self.phase < self.factor {
            return None;
        }
        self.phase = 0;
        let h = &self.hist[self.pos..self.pos + len];
        Some(self.taps.iter().zip(h).map(|(a, b)| a * b).sum())
    }
}

fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    let q = x * x / 4.0;
    for k in 1..200 {
        term *= q / (k * k) as f64;
        sum += term;
        if term < sum * 1e-17 {
            break;
        }
    }
    sum
}

/// Linear-phase Kaiser-windowed sinc lowpass, odd length, unity DC gain.
fn kaiser_lowpass(sr: f32, pass_hz: f32, stop_hz: f32, atten_db: f32) -> Vec<f32> {
    let (sr, pass, stop, a) = (sr as f64, pass_hz as f64, stop_hz as f64, atten_db as f64);
    let dw = 2.0 * std::f64::consts::PI * (stop - pass).max(1.0) / sr;
    let mut n = ((a - 8.0) / (2.285 * dw)).ceil() as usize + 1;
    if n.is_multiple_of(2) {
        n += 1;
    }
    let beta = if a > 50.0 {
        0.1102 * (a - 8.7)
    } else {
        0.5842 * (a - 21.0).max(0.0).powf(0.4) + 0.07886 * (a - 21.0).max(0.0)
    };
    let fc = 0.5 * (pass + stop) / sr; // cycles per sample
    let c = (n - 1) as f64 / 2.0;
    let i0b = bessel_i0(beta);
    let mut taps: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 - c;
            let sinc = if t == 0.0 {
                2.0 * fc
            } else {
                (2.0 * std::f64::consts::PI * fc * t).sin() / (std::f64::consts::PI * t)
            };
            let r = t / c.max(1.0);
            sinc * bessel_i0(beta * (1.0 - r * r).max(0.0).sqrt()) / i0b
        })
        .collect();
    let sum: f64 = taps.iter().sum();
    taps.iter_mut().for_each(|v| *v /= sum);
    taps.into_iter().map(|v| v as f32).collect()
}

/// Real-time pitch detector. Feed it with `push`, read with `reading`.
pub struct Tuner {
    rate: f32,
    decimator: Decimator,
    hop: usize,
    highpass: Biquad,
    lowpass: [Biquad; 2],
    /// Decimated, high-passed signal (fine frequency, level).
    hist: Vec<f32>,
    /// The same, low-passed (MPM).
    hist_lp: Vec<f32>,
    hist_len: usize,
    since_analysis: usize,
    tau_max: usize,
    level_min: f32,
    // MPM (autocorrelation by FFT of size 2 * FRAME).
    acf_fwd: Arc<dyn RealToComplex<f32>>,
    acf_inv: Arc<dyn ComplexToReal<f32>>,
    acf_buf: Vec<f32>,
    acf_spec: Vec<Complex<f32>>,
    acf_fwd_scratch: Vec<Complex<f32>>,
    acf_inv_scratch: Vec<Complex<f32>>,
    frame: Vec<f32>,
    nsdf: Vec<f32>,
    keys: Vec<usize>,
    // Phase estimate (FFT of size FRAME).
    win: Vec<f32>,
    ph_fwd: Arc<dyn RealToComplex<f32>>,
    ph_buf: Vec<f32>,
    ph_scratch: Vec<Complex<f32>>,
    spec_new: Vec<Complex<f32>>,
    spec_old: Vec<Complex<f32>>,
    /// Scratch for the noise-floor percentile.
    mags: Vec<f32>,
    /// Bins 1..=pass_bins are in the decimation filter's passband.
    pass_bins: usize,
    /// Noise standard deviation per real/imaginary component of `spec_new`.
    sigma: f32,
    reading: Option<Reading>,
}

impl Tuner {
    pub fn new(sample_rate: f32) -> Self {
        let sample_rate = sample_rate.max(1000.0);
        let factor = ((sample_rate / ANALYSIS_RATE_HZ).floor() as usize).max(1);
        let rate = sample_rate / factor as f32;
        let hop = ANALYSIS_HOP.max(MIN_INPUT_PER_ANALYSIS.div_ceil(factor));
        let mut planner = RealFftPlanner::<f32>::new();
        let acf_fwd = planner.plan_fft_forward(2 * FRAME);
        let acf_inv = planner.plan_fft_inverse(2 * FRAME);
        let ph_fwd = planner.plan_fft_forward(FRAME);
        let d = (FRAME - 1) as f32;
        let win = (0..FRAME)
            .map(|i| {
                let t = 2.0 * PI * i as f32 / d;
                0.35875 - 0.48829 * t.cos() + 0.14128 * (2.0 * t).cos() - 0.01168 * (3.0 * t).cos()
            })
            .collect();
        let tau_max = ((rate / MIN_HZ).ceil() as usize).min(FRAME / 2 - 2);
        let mut highpass = Biquad::default();
        highpass.set(
            BiquadKind::HighPass,
            rate,
            HIGHPASS_HZ,
            std::f32::consts::FRAC_1_SQRT_2,
            0.0,
        );
        // 4th-order Butterworth.
        let mut lowpass = [Biquad::default(); 2];
        lowpass[0].set(BiquadKind::LowPass, rate, MPM_LOWPASS_HZ, 0.541_196_1, 0.0);
        lowpass[1].set(BiquadKind::LowPass, rate, MPM_LOWPASS_HZ, 1.306_563, 0.0);
        Self {
            rate,
            decimator: Decimator::new(sample_rate, factor),
            hop,
            highpass,
            lowpass,
            hist: vec![0.0; HISTORY],
            hist_lp: vec![0.0; HISTORY],
            hist_len: 0,
            since_analysis: 0,
            tau_max,
            level_min: 10f32.powf(MIN_LEVEL_DBFS / 20.0),
            acf_buf: acf_fwd.make_input_vec(),
            acf_spec: acf_fwd.make_output_vec(),
            acf_fwd_scratch: acf_fwd.make_scratch_vec(),
            acf_inv_scratch: acf_inv.make_scratch_vec(),
            acf_fwd,
            acf_inv,
            frame: vec![0.0; FRAME],
            nsdf: vec![0.0; FRAME / 2 + 1],
            keys: Vec::with_capacity(FRAME / 2 + 1),
            win,
            ph_buf: ph_fwd.make_input_vec(),
            ph_scratch: ph_fwd.make_scratch_vec(),
            spec_new: ph_fwd.make_output_vec(),
            spec_old: ph_fwd.make_output_vec(),
            ph_fwd,
            mags: vec![0.0; FRAME / 2],
            pass_bins: ((FIR_PASS_HZ / (rate / FRAME as f32)) as usize).clamp(8, FRAME / 2 - 1),
            sigma: 0.0,
            reading: None,
        }
    }

    /// Clears all history; the reading becomes `None`.
    pub fn reset(&mut self) {
        self.decimator.reset();
        self.hist.fill(0.0);
        self.hist_lp.fill(0.0);
        self.hist_len = 0;
        self.highpass.reset();
        self.lowpass.iter_mut().for_each(Biquad::reset);
        self.since_analysis = 0;
        self.reading = None;
    }

    /// Most recent analysis result; `None` when the signal is too quiet or not
    /// periodic enough (clarity below 0.9).
    pub fn reading(&self) -> Option<Reading> {
        self.reading
    }

    /// Audio thread: feeds input samples. Never allocates.
    pub fn push(&mut self, x: &[f32]) {
        for &v in x {
            let v = if v.is_finite() { v } else { 0.0 };
            let Some(d) = self.decimator.push(v) else {
                continue;
            };
            if self.hist_len == HISTORY {
                self.hist.copy_within(HISTORY - SPAN.., 0);
                self.hist_lp.copy_within(HISTORY - SPAN.., 0);
                self.hist_len = SPAN;
            }
            let d = self.highpass.tick(d);
            let lp = self.lowpass[0].tick(d);
            let lp = self.lowpass[1].tick(lp);
            self.hist[self.hist_len] = d;
            self.hist_lp[self.hist_len] = lp;
            self.hist_len += 1;
            self.since_analysis += 1;
            if self.since_analysis >= self.hop && self.hist_len >= SPAN {
                self.since_analysis = 0;
                self.reading = self.analyse();
            }
        }
    }

    fn analyse(&mut self) -> Option<Reading> {
        let end = self.hist_len;
        let peak = self.hist[end - FRAME..end]
            .iter()
            .fold(0.0f32, |m, v| m.max(v.abs()));
        if peak < self.level_min {
            return None;
        }
        // Newest low-passed frame, mean removed, for MPM.
        let src = &self.hist_lp[end - FRAME..end];
        let mean = src.iter().sum::<f32>() / FRAME as f32;
        for (d, &s) in self.frame.iter_mut().zip(src) {
            *d = s - mean;
        }
        let (tau, clarity, highest) = self.mpm()?;
        if highest < MIN_CLARITY {
            return None; // No period is clear enough, whatever the octave.
        }
        self.spectrum(0, true)?;
        self.spectrum(PHASE_HOP, false)?;
        self.sigma = self.noise_sigma(self.rate / tau);
        let fine = self.refine(self.rate / tau)?;
        let (fine, clarity) = self.octave_down(fine, tau, clarity)?;
        if !self.has_fundamental(fine) {
            return None; // A chord's common subharmonic, not a string.
        }
        if clarity < MIN_CLARITY || !(MIN_HZ..=MAX_HZ).contains(&fine) {
            return None;
        }
        Some(Reading {
            freq_hz: fine,
            clarity: clarity.min(1.0),
        })
    }

    /// MPM takes the shortest period whose clarity is close to the best. When
    /// the fundamental is weak and the 2nd (or 3rd) harmonic dominates, that is
    /// an octave (or a twelfth) too high. Moves to the period `m` times longer
    /// when it is as clear and the spectrum holds partials of `f / m` that are
    /// not partials of `f`, clear of the noise floor and no more than 40 dB
    /// (60 dB if the previous reading was `f / m`) below the stronger of the
    /// partials at `f` and `2 f`. `f` is the fine estimate, so the partials are
    /// looked for within one bin.
    fn octave_down(&self, mut f: f32, mut tau: f32, mut clarity: f32) -> Option<(f32, f32)> {
        let bin_hz = self.rate / FRAME as f32;
        'again: for _ in 0..2 {
            let reference = self
                .magnitude_near(f / bin_hz)
                .max(self.magnitude_near(2.0 * f / bin_hz));
            for m in 2..=3usize {
                let target = m as f32 * tau;
                if target > self.tau_max as f32 {
                    break;
                }
                let Some((t2, v2)) = self.key_near(target) else {
                    continue;
                };
                if v2 < MIN_CLARITY || v2 < MPM_K * clarity {
                    continue;
                }
                let g = f / m as f32;
                let sub = (1..2 * m)
                    .filter(|k| k % m != 0)
                    .map(|k| self.magnitude_near(k as f32 * g / bin_hz))
                    .fold(0.0f32, f32::max);
                // Easier to keep the octave of the previous reading.
                let held = self
                    .reading
                    .is_some_and(|r| (r.freq_hz / g - 1.0).abs() < 0.03);
                let min = if held {
                    SUBHARMONIC_HELD
                } else {
                    SUBHARMONIC_MIN
                };
                if sub > NOISE_MARGIN * self.sigma && sub >= min * reference {
                    tau = t2;
                    clarity = v2;
                    f = self.refine(g)?;
                    continue 'again;
                }
            }
            break;
        }
        Some((f, clarity))
    }

    /// Interpolated key maximum of the NSDF closest to lag `target` (within 2 %, at least 2 samples).
    fn key_near(&self, target: f32) -> Option<(f32, f32)> {
        let tol = (0.02 * target).max(2.0);
        self.keys
            .iter()
            .map(|&t| self.interpolated(t))
            .filter(|(t, _)| (t - target).abs() <= tol)
            .min_by(|a, b| (a.0 - target).abs().total_cmp(&(b.0 - target).abs()))
    }

    /// Largest spectral peak (local maximum of `spec_new`) within one bin of
    /// `bin`; 0 if there is none (e.g. only the skirt of a neighbouring partial).
    fn magnitude_near(&self, bin: f32) -> f32 {
        let k0 = (bin.round() as usize).clamp(2, FRAME / 2 - 3);
        let mag = |k: usize| self.spec_new[k].norm_sqr();
        (k0 - 1..=k0 + 1)
            .filter(|&k| mag(k) > mag(k - 1) && mag(k) >= mag(k + 1))
            .map(|k| mag(k).sqrt())
            .fold(0.0f32, f32::max)
    }

    /// McLeod pitch method on `self.frame`: (period in samples, its clarity,
    /// highest clarity among the key maxima).
    fn mpm(&mut self) -> Option<(f32, f32, f32)> {
        self.acf_buf[..FRAME].copy_from_slice(&self.frame);
        self.acf_buf[FRAME..].fill(0.0);
        self.acf_fwd
            .process_with_scratch(
                &mut self.acf_buf,
                &mut self.acf_spec,
                &mut self.acf_fwd_scratch,
            )
            .ok()?;
        for c in self.acf_spec.iter_mut() {
            *c = Complex::new(c.norm_sqr(), 0.0);
        }
        self.acf_inv
            .process_with_scratch(
                &mut self.acf_spec,
                &mut self.acf_buf,
                &mut self.acf_inv_scratch,
            )
            .ok()?;
        // acf_buf[t] = 2 FRAME * r(t). NSDF(t) = 2 r(t) / m(t).
        let scale = 1.0 / (2 * FRAME) as f32;
        let sq = |v: f32| (v as f64) * (v as f64);
        let mut m: f64 = 2.0 * self.frame.iter().map(|&v| sq(v)).sum::<f64>();
        if m <= 1e-30 {
            return None;
        }
        let floor = m * 1e-9;
        self.nsdf[0] = 1.0;
        for t in 1..=self.tau_max + 1 {
            m -= sq(self.frame[t - 1]) + sq(self.frame[FRAME - t]);
            self.nsdf[t] = if m > floor {
                (2.0 * (self.acf_buf[t] * scale) as f64 / m) as f32
            } else {
                0.0
            };
        }
        // Key maxima: highest point of each positive lobe after the first
        // negative-going zero crossing.
        self.keys.clear();
        let mut started = false;
        let mut lobe: Option<usize> = None;
        for t in 1..=self.tau_max {
            let v = self.nsdf[t];
            if !started {
                started = v < 0.0;
                continue;
            }
            if v > 0.0 {
                match lobe {
                    Some(b) if self.nsdf[b] >= v => {}
                    _ => lobe = Some(t),
                }
            } else if let Some(b) = lobe.take() {
                self.keys.push(b);
            }
        }
        if let Some(b) = lobe
            && b < self.tau_max
        {
            self.keys.push(b);
        }
        let highest = self
            .keys
            .iter()
            .map(|&t| self.interpolated(t).1)
            .fold(0.0f32, f32::max);
        if highest <= 0.0 {
            return None;
        }
        self.keys.iter().find_map(|&t| {
            let (tau, value) = self.interpolated(t);
            (value >= MPM_K * highest).then_some((tau, value, highest))
        })
    }

    /// Peak of the NSDF around the local maximum `t`: (lag, value). Fits a
    /// cosine `A cos(w (x - x0))` through the three samples, which is exact for
    /// a sinusoid and stays accurate for the narrow lobes of short periods
    /// (a parabola underestimates their height); falls back to a parabola.
    fn interpolated(&self, t: usize) -> (f32, f32) {
        let (a, b, c) = (self.nsdf[t - 1], self.nsdf[t], self.nsdf[t + 1]);
        if b > 0.0 {
            let cos_w = (a + c) / (2.0 * b);
            if (-0.95..0.95).contains(&cos_w) {
                let sin_w = (1.0 - cos_w * cos_w).sqrt();
                let wu = ((c - a) / (2.0 * b * sin_w)).atan();
                let w = cos_w.acos();
                let shift = (wu / w).clamp(-0.5, 0.5);
                return (t as f32 + shift, b / wu.cos());
            }
        }
        let den = a - 2.0 * b + c;
        if den < 0.0 {
            let s = (0.5 * (a - c) / den).clamp(-0.5, 0.5);
            (t as f32 + s, b - 0.25 * (a - c) * s)
        } else {
            (t as f32, b)
        }
    }

    /// Windowed spectrum of the decimated frame ending `back` samples ago.
    fn spectrum(&mut self, back: usize, newest: bool) -> Option<()> {
        let end = self.hist_len - back;
        let src = &self.hist[end - FRAME..end];
        for ((d, &s), &w) in self.ph_buf.iter_mut().zip(src).zip(&self.win) {
            *d = s * w;
        }
        let out = if newest {
            &mut self.spec_new
        } else {
            &mut self.spec_old
        };
        self.ph_fwd
            .process_with_scratch(&mut self.ph_buf, out, &mut self.ph_scratch)
            .ok()
    }

    /// Noise standard deviation (per real/imaginary component) of `spec_new`,
    /// from the passband bins at least `NOISE_CLEARANCE_BINS` from every
    /// multiple of `coarse`: their 10th percentile is 0.459 sigma for
    /// Rayleigh-distributed noise. When the partials are too dense to leave
    /// 8 such bins (below about 40 Hz), all passband bins are used: the
    /// troughs between partials then hold some of their leakage, so the noise
    /// is overstated and the 2nd and 3rd partials weigh a little more.
    fn noise_sigma(&mut self, coarse: f32) -> f32 {
        let spacing = coarse / (self.rate / FRAME as f32);
        let mut n = 0;
        for k in 1..=self.pass_bins {
            let r = k as f32 / spacing;
            if (r - r.round()).abs() * spacing >= NOISE_CLEARANCE_BINS {
                self.mags[n] = self.spec_new[k].norm();
                n += 1;
            }
        }
        if n < 8 {
            // Partials too dense: every passband bin, troughs included.
            n = self.pass_bins;
            for (m, c) in self.mags[..n].iter_mut().zip(&self.spec_new[1..]) {
                *m = c.norm();
            }
        }
        *self.mags[..n]
            .select_nth_unstable_by(n / 10, f32::total_cmp)
            .1
            / 0.459
    }

    /// Largest magnitude of `spec_new` within `reach` bins of `bin`.
    fn peak_bin(&self, bin: f32, reach: usize) -> usize {
        let k0 = (bin.round() as usize).clamp(2, FRAME / 2 - 2);
        let mut best = k0;
        for k in k0.saturating_sub(reach).max(2)..=(k0 + reach).min(FRAME / 2 - 2) {
            if self.spec_new[k].norm_sqr() > self.spec_new[best].norm_sqr() {
                best = k;
            }
        }
        best
    }

    /// Frequency (Hz) of the partial whose peak is bin `k`, from its phase
    /// advance between the two frames.
    fn bin_frequency(&self, k: usize) -> f32 {
        let advance = self.spec_new[k].arg() - self.spec_old[k].arg();
        let expected = 2.0 * PI * ((k * PHASE_HOP) % FRAME) as f32 / FRAME as f32;
        let dev = (advance - expected + PI).rem_euclid(2.0 * PI) - PI;
        let bins = k as f32 + dev * FRAME as f32 / (2.0 * PI * PHASE_HOP as f32);
        bins * self.rate / FRAME as f32
    }

    /// Polyphony filter: whether the spectrum holds the fundamental of a
    /// reading at `f`. Its peak (the strongest bin within one bin of `f`)
    /// must be a local maximum no more than 50 dB below the strongest bin,
    /// whose phase-derived frequency is within a quarter of a bin of `f`.
    /// The frequency test keeps mains hum (50 or 60 Hz, often 50 dB under the
    /// notes of a DI) from passing for the missing fundamental of a chord.
    fn has_fundamental(&self, f: f32) -> bool {
        let bin_hz = self.rate / FRAME as f32;
        let k = self.peak_bin(f / bin_hz, 1);
        let mag = |k: usize| self.spec_new[k].norm();
        let strongest = (1..FRAME / 2).map(mag).fold(0.0f32, f32::max);
        let m = mag(k);
        m >= mag(k - 1)
            && m >= mag(k + 1)
            && m >= PARTIAL_MIN * strongest
            && (self.bin_frequency(k) - f).abs() <= FUNDAMENTAL_TOLERANCE_BINS * bin_hz
    }

    /// Fine frequency of the fundamental near `coarse`. Each of the first
    /// three partials gives `f_n / n` from its phase advance over `PHASE_HOP`;
    /// they are averaged with inverse-variance weights, where the variance is
    /// the phase noise (from the noise estimate) plus, for `n > 1`, the offset
    /// string stiffness may put between `f_n / n` and the fundamental. On a
    /// clean signal the fundamental decides; when it is buried in noise, the
    /// 2nd and 3rd partials take over.
    fn refine(&self, coarse: f32) -> Option<f32> {
        let bin_hz = self.rate / FRAME as f32;
        let last_bin = FRAME / 2 - 2;
        // Search reach: a quarter of the harmonic spacing, at least one bin.
        let reach = ((0.25 * coarse / bin_hz) as usize).max(1);
        let mag = |k: usize| self.spec_new[k].norm();
        let strongest = (1..FRAME / 2).map(mag).fold(0.0f32, f32::max);
        let sigma = self.sigma;
        let (mut sum, mut weights) = (0.0f64, 0.0f64);
        for (n, stiffness_cents) in (1..=3usize).zip(STIFFNESS_CENTS) {
            let b = coarse * n as f32 / bin_hz;
            if b.round() as usize > last_bin {
                break;
            }
            let k = self.peak_bin(b, reach);
            let m = mag(k);
            // A real partial: a local maximum, clear of the noise floor, and
            // no more than 50 dB below the strongest bin (not the skirt of a
            // component outside the search range).
            if m < mag(k - 1)
                || m < mag(k + 1)
                || m <= NOISE_MARGIN * sigma
                || m < PARTIAL_MIN * strongest
            {
                continue;
            }
            let est = self.bin_frequency(k) / n as f32;
            if (est / coarse - 1.0).abs() > 0.1 {
                continue;
            }
            // Relative standard deviations.
            let phase_sd = std::f64::consts::SQRT_2 * (sigma / m) as f64;
            let noise_sd = phase_sd * self.rate as f64
                / (2.0 * std::f64::consts::PI * PHASE_HOP as f64 * (n as f32 * coarse) as f64);
            let stiffness_sd = stiffness_cents as f64 * CENT;
            let w = 1.0 / (noise_sd * noise_sd + stiffness_sd * stiffness_sd + 1e-18);
            sum += w * est as f64;
            weights += w;
        }
        (weights > 0.0).then(|| (sum / weights) as f32)
    }
}
