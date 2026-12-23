//! Test signals and checks shared by the DSP tests (feature `testkit`).

use crate::Mono;
use crate::util::{Biquad, BiquadKind};
use realfft::RealFftPlanner;

pub(crate) fn dbfs_to_amp(dbfs: f32) -> f32 {
    10.0f32.powf(dbfs / 20.0)
}

pub fn sine(sr: f32, hz: f32, dbfs: f32, secs: f32) -> Vec<f32> {
    let amp = dbfs_to_amp(dbfs);
    let n = (sr * secs).round() as usize;
    (0..n)
        .map(|i| amp * (2.0 * std::f64::consts::PI * hz as f64 * i as f64 / sr as f64).sin() as f32)
        .collect()
}

/// Deterministic uniform noise (xorshift64*), peak at `dbfs`.
pub fn noise(seed: u64, dbfs: f32, n: usize) -> Vec<f32> {
    let amp = dbfs_to_amp(dbfs);
    let mut s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    (0..n)
        .map(|_| {
            s ^= s >> 12;
            s ^= s << 25;
            s ^= s >> 27;
            let r = s.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40; // 24 bits
            amp * (r as f32 / (1u32 << 23) as f32 - 1.0)
        })
        .collect()
}

pub fn impulse(n: usize) -> Vec<f32> {
    let mut v = vec![0.0; n];
    if n > 0 {
        v[0] = 1.0;
    }
    v
}

pub fn silence(n: usize) -> Vec<f32> {
    vec![0.0; n]
}

/// Runs `p` over `input` in blocks of `block` samples (the last one may be shorter).
pub fn process_in_blocks(p: &mut impl Mono, input: &[f32], block: usize) -> Vec<f32> {
    let mut out = input.to_vec();
    for chunk in out.chunks_mut(block.max(1)) {
        p.process(chunk);
    }
    out
}

/// Panics on NaN, infinity or a non-zero denormal.
pub fn assert_clean(x: &[f32]) {
    for (i, &v) in x.iter().enumerate() {
        assert!(v.is_finite(), "non-finite sample {v} at {i}");
        assert!(!v.is_subnormal(), "denormal sample {v:e} at {i}");
    }
}

pub fn rms_db(x: &[f32]) -> f32 {
    if x.is_empty() {
        return -300.0;
    }
    let ms = x.iter().map(|&v| (v as f64) * (v as f64)).sum::<f64>() / x.len() as f64;
    (10.0 * ms.max(1e-30).log10()) as f32
}

pub fn peak_db(x: &[f32]) -> f32 {
    let p = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    20.0 * p.max(1e-15).log10()
}

/// A plucked string: 30 harmonics at most, `peak` dBFS, starting from zero.
/// The level falls by `fall` dB per second, its highs faster.
pub fn pluck(sr: f32, hz: f32, peak: f32, fall: f32, secs: f32) -> Vec<f32> {
    use std::f64::consts::{PI, TAU};
    let n = (sr * secs).round() as usize;
    let mut x = vec![0.0f64; n];
    for k in (1..=30).take_while(|&k| k as f32 * hz < 8_000.0) {
        let k = f64::from(k);
        // Picked at 13 % of the string.
        let amp = (0.13 * PI * k).sin() / k;
        let step = TAU * k * f64::from(hz) / f64::from(sr);
        let decay = 10f64.powf(-f64::from(fall) * (1.0 + 0.2 * (k - 1.0)) / 20.0 / f64::from(sr));
        let mut a = amp;
        for (i, v) in x.iter_mut().enumerate() {
            *v += a * (step * i as f64).sin();
            a *= decay;
        }
    }
    let top = x.iter().fold(1e-12f64, |m, v| m.max(v.abs()));
    let g = f64::from(dbfs_to_amp(peak)) / top;
    x.iter().map(|v| (v * g) as f32).collect()
}

/// Fourth-order Butterworth filter (24 dB per octave).
fn butterworth4(x: &[f32], sr: f32, kind: BiquadKind, hz: f32) -> Vec<f32> {
    let mut stages = [0.541_196_1, 1.306_563].map(|q| {
        let mut b = Biquad::default();
        b.set(kind, sr, hz, q, 0.0);
        b
    });
    x.iter()
        .map(|&v| stages.iter_mut().fold(v, |v, b| b.tick(v)))
        .collect()
}

/// `x` above `hz`.
pub fn highs(x: &[f32], sr: f32, hz: f32) -> Vec<f32> {
    butterworth4(x, sr, BiquadKind::HighPass, hz)
}

/// `x` below `hz`.
pub fn lows(x: &[f32], sr: f32, hz: f32) -> Vec<f32> {
    butterworth4(x, sr, BiquadKind::LowPass, hz)
}

/// `x` between `lo` and `hi` Hz.
pub fn band(x: &[f32], sr: f32, lo: f32, hi: f32) -> Vec<f32> {
    butterworth4(&highs(x, sr, lo), sr, BiquadKind::LowPass, hi)
}

fn blackman_harris(n: usize) -> Vec<f32> {
    let d = (n.max(2) - 1) as f64;
    (0..n)
        .map(|i| {
            let t = 2.0 * std::f64::consts::PI * i as f64 / d;
            (0.35875 - 0.48829 * t.cos() + 0.14128 * (2.0 * t).cos() - 0.01168 * (3.0 * t).cos())
                as f32
        })
        .collect()
}

/// Amplitude of the component at `hz` in dB (a full-scale sine reads 0 dB),
/// from a single Blackman-Harris windowed DFT bin.
pub fn magnitude_db_at(x: &[f32], sr: f32, hz: f32) -> f32 {
    let w = blackman_harris(x.len());
    let (mut re, mut im, mut wsum) = (0.0f64, 0.0f64, 0.0f64);
    let om = 2.0 * std::f64::consts::PI * hz as f64 / sr as f64;
    for (i, (&v, &wi)) in x.iter().zip(&w).enumerate() {
        let (s, c) = (om * i as f64).sin_cos();
        re += (v * wi) as f64 * c;
        im -= (v * wi) as f64 * s;
        wsum += wi as f64;
    }
    let amp = 2.0 * (re * re + im * im).sqrt() / wsum;
    (20.0 * amp.max(1e-15).log10()) as f32
}

/// Strongest spectral component below 20 kHz that is not within ±6 bins of a
/// multiple of `f0` (DC, the 0th multiple, included), relative to the
/// fundamental, in dB. ±6 bins covers the Blackman-Harris main lobe (±4 bins)
/// plus its first sidelobes, so an off-bin sine reads below -80 dB.
pub fn aliasing_db(x: &[f32], sr: f32, f0: f32) -> f32 {
    let n = x.len();
    let w = blackman_harris(n);
    let mut buf: Vec<f32> = x.iter().zip(&w).map(|(a, b)| a * b).collect();
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(n);
    let mut spec = fft.make_output_vec();
    fft.process(&mut buf, &mut spec).expect("fft");
    let mag: Vec<f32> = spec.iter().map(|c| c.norm()).collect();
    let bin_hz = sr as f64 / n as f64;
    let f0_bins = f0 as f64 / bin_hz;
    let f0_bin = f0_bins.round() as usize;
    let fund = mag[f0_bin.saturating_sub(6)..=(f0_bin + 6).min(mag.len() - 1)]
        .iter()
        .fold(0.0f32, |m, &v| m.max(v));
    let top = ((20_000.0 / bin_hz) as usize).min(mag.len() - 1);
    let mut worst = 0.0f32;
    for (k, &m) in mag.iter().enumerate().take(top + 1) {
        let h = (k as f64 / f0_bins).round();
        if (k as f64 - h * f0_bins).abs() > 6.0 {
            worst = worst.max(m);
        }
    }
    20.0 * (worst.max(1e-15) / fund.max(1e-15)).log10()
}

/// The frequency to use in aliasing tests: near `near_hz`, exactly on an FFT
/// bin for `secs` seconds at `sr` (as `aliasing_db` analyses it), and chosen
/// so that the folded images of k·f0 (k <= 200, k·f0 above Nyquist) land at
/// least 12 bins from every in-band harmonic and from DC. Picking e.g. 3 kHz
/// at 48 kHz would hide folds, because they fall exactly on harmonics.
/// Searches within ±50 Hz; if no frequency reaches 12 bins, returns the best one.
pub fn aliasing_probe_hz(sr: f32, near_hz: f32, secs: f32) -> f32 {
    let n = (sr * secs).round() as i64;
    let bin_hz = sr as f64 / n as f64;
    let centre = (near_hz as f64 / bin_hz).round() as i64;
    let span = (50.0 / bin_hz).floor() as i64;
    let score = |m: i64| -> i64 {
        let mut worst = i64::MAX;
        for k in 1..=200i64 {
            if 2 * k * m <= n {
                continue; // in band
            }
            let mut r = (k * m) % n;
            if r > n / 2 {
                r = n - r;
            }
            let rem = r % m;
            worst = worst.min(rem.min(m - rem));
        }
        worst
    };
    let (mut best, mut best_score) = (centre, -1);
    for d in 0..=span {
        for m in [centre + d, centre - d] {
            if m < 1 {
                continue;
            }
            let sc = score(m);
            if sc >= 12 {
                return (m as f64 * bin_hz) as f32;
            }
            if sc > best_score {
                (best, best_score) = (m, sc);
            }
        }
    }
    (best as f64 * bin_hz) as f32
}

/// Fails if the largest sample-to-sample step in the 20 ms after `change_at`
/// exceeds 1.1x the larger of the two steady regimes: the 20 ms before, and
/// the 20 ms starting 200 ms after.
pub fn assert_no_click(x: &[f32], change_at: usize, sr: f32) {
    let w = (0.020 * sr).round() as usize;
    let after_start = change_at + (0.200 * sr).round() as usize;
    assert!(
        change_at > w && x.len() >= after_start + w,
        "signal too short for assert_no_click"
    );
    let max_step = |from: usize, to: usize| {
        (from..to)
            .map(|n| (x[n] - x[n - 1]).abs())
            .fold(0.0f32, f32::max)
    };
    let before = max_step(change_at - w, change_at);
    let after = max_step(after_start, after_start + w);
    let during = max_step(change_at, change_at + w);
    let limit = 1.1 * before.max(after);
    assert!(
        during <= limit,
        "click: step {during} > {limit} (before {before}, after {after})"
    );
}

/// Runs `f` and panics if it allocates or frees memory. The calling test
/// binary must install `assert_no_alloc::AllocDisabler` as its global allocator.
/// Violations are counted (warn mode) rather than aborting, so a failure is a
/// catchable panic, in debug and release alike.
pub fn run_no_alloc(f: impl FnOnce()) {
    let before = assert_no_alloc::violation_count();
    assert_no_alloc::assert_no_alloc(f);
    let after = assert_no_alloc::violation_count();
    assert!(
        after == before,
        "allocation detected in run_no_alloc ({} call(s))",
        after - before
    );
}
