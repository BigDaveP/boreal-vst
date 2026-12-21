//! Test signals and checks shared by the DSP tests (feature `testkit`).

use crate::Mono;
use realfft::RealFftPlanner;

fn dbfs_to_amp(dbfs: f32) -> f32 {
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

/// Strongest spectral component below 20 kHz that is not within ±3 bins of a
/// multiple of `f0`, relative to the fundamental, in dB.
pub fn aliasing_db(x: &[f32], sr: f32, f0: f32) -> f32 {
    let n = x.len();
    let w = blackman_harris(n);
    let mut buf: Vec<f32> = x.iter().zip(&w).map(|(a, b)| a * b).collect();
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(n);
    let mut spec = fft.make_output_vec();
    fft.process(&mut buf, &mut spec).expect("fft");
    let mag: Vec<f32> = spec.iter().map(|c| c.norm()).collect();
    let bin_hz = sr / n as f32;
    let f0_bin = (f0 / bin_hz).round() as usize;
    let fund = mag[f0_bin.saturating_sub(3)..=(f0_bin + 3).min(mag.len() - 1)]
        .iter()
        .fold(0.0f32, |m, &v| m.max(v));
    let top = ((20_000.0 / bin_hz) as usize).min(mag.len() - 1);
    let mut worst = 0.0f32;
    for (k, &m) in mag.iter().enumerate().take(top + 1) {
        let h = (k as f32 * bin_hz / f0).round().max(1.0);
        let dist = (k as f32 * bin_hz - h * f0).abs() / bin_hz;
        if dist > 3.0 {
            worst = worst.max(m);
        }
    }
    20.0 * (worst.max(1e-15) / fund.max(1e-15)).log10()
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
