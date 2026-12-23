use boreal_dsp::oversample::*;
use boreal_dsp::testkit::*;
use boreal_dsp::util::{Biquad, BiquadKind};
use realfft::RealFftPlanner;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];
const FACTORS: [usize; 3] = [2, 4, 8];

fn make(factor: usize, sr: f32, max_block: usize) -> Oversampler {
    let mut os = Oversampler::new(factor);
    os.prepare(sr, max_block);
    os
}

/// Runs `os` over `input` in blocks of `block` samples with `f` applied at the
/// oversampled rate.
fn run(
    os: &mut Oversampler,
    input: &[f32],
    block: usize,
    mut f: impl FnMut(&mut [f32]),
) -> Vec<f32> {
    let mut out = input.to_vec();
    for chunk in out.chunks_mut(block.max(1)) {
        os.process(chunk, &mut f);
    }
    out
}

fn identity(_: &mut [f32]) {}

fn drive(x: &mut [f32]) {
    for v in x {
        *v = (8.0 * *v).tanh();
    }
}

fn blackman_harris(n: usize) -> Vec<f64> {
    let d = (n.max(2) - 1) as f64;
    (0..n)
        .map(|i| {
            let t = 2.0 * std::f64::consts::PI * i as f64 / d;
            0.35875 - 0.48829 * t.cos() + 0.14128 * (2.0 * t).cos() - 0.01168 * (3.0 * t).cos()
        })
        .collect()
}

/// Amplitude spectrum in dB re a full-scale sine (Blackman-Harris window):
/// element k is the component at k * sr / x.len() Hz.
fn spectrum_db(x: &[f32]) -> Vec<f32> {
    let n = x.len();
    let w = blackman_harris(n);
    let wsum: f64 = w.iter().sum();
    let mut buf: Vec<f64> = x.iter().zip(&w).map(|(&a, &b)| a as f64 * b).collect();
    let fft = RealFftPlanner::<f64>::new().plan_fft_forward(n);
    let mut spec = fft.make_output_vec();
    fft.process(&mut buf, &mut spec).expect("fft");
    spec.iter()
        .map(|c| (20.0 * (2.0 * c.norm() / wsum).max(1e-20).log10()) as f32)
        .collect()
}

/// Strongest component strictly below `below_hz`, as (dB re full scale, Hz).
fn worst_below(x: &[f32], sr: f32, below_hz: f32) -> (f32, f32) {
    let spec = spectrum_db(x);
    let bin_hz = sr / x.len() as f32;
    spec.iter()
        .enumerate()
        .take_while(|(k, _)| (*k as f32) * bin_hz < below_hz)
        .fold((-400.0f32, 0.0f32), |(m, at), (k, &v)| {
            if v > m {
                (v, k as f32 * bin_hz)
            } else {
                (m, at)
            }
        })
}

/// A sine generator to use inside `f`, at the oversampled rate `os_sr`.
fn add_sine(os_sr: f64, hz: f64) -> impl FnMut(&mut [f32]) {
    let mut k: u64 = 0;
    move |x: &mut [f32]| {
        for v in x {
            *v += (2.0 * std::f64::consts::PI * hz * k as f64 / os_sr).sin() as f32;
            k += 1;
        }
    }
}

#[test]
#[should_panic(expected = "factor")]
fn os_rejects_bad_factor() {
    let _ = Oversampler::new(3);
}

#[test]
fn os_passband_flat() {
    let sr = 48_000.0f32;
    let freqs: Vec<f32> = (0..=60)
        .map(|i| 20.0 * (18_000.0f32 / 20.0).powf(i as f32 / 60.0))
        .collect();
    for factor in FACTORS {
        let mut worst = 0.0f32;
        for &hz in &freqs {
            let mut os = make(factor, sr, 512);
            let x = sine(sr, hz, -6.0, 0.75);
            let y = run(&mut os, &x, 512, identity);
            let from = (0.25 * sr) as usize;
            let d = magnitude_db_at(&y[from..], sr, hz) - magnitude_db_at(&x[from..], sr, hz);
            assert!(d.abs() <= 0.1, "factor {factor}, {hz} Hz: {d} dB");
            worst = worst.max(d.abs());
        }
        println!("factor {factor}: worst passband deviation {worst:.2e} dB (20 Hz..18 kHz)");
    }
}

#[test]
fn os_rejects_images() {
    // Factor 4 at 48 kHz: a full-scale 30 kHz sine added at 192 kHz must leave
    // nothing above -80 dBFS below 20 kHz after decimation.
    let (sr, factor) = (48_000.0f32, 4usize);
    let settle = 12_000;
    let len = 48_000; // 1 s analysis window: 1 Hz bins, the 18 kHz alias is on a bin
    let mut os = make(factor, sr, 1024);
    let y = run(
        &mut os,
        &silence(settle + len),
        1024,
        add_sine((sr as usize * factor) as f64, 30_000.0),
    );
    let (db, hz) = worst_below(&y[settle..], sr, 20_000.0);
    println!("os_rejects_images: worst component below 20 kHz {db:.1} dBFS at {hz} Hz");
    assert!(db <= -80.0, "{db} dBFS at {hz} Hz");
}

#[test]
fn os_rejects_images_all_factors() {
    // Extra check of the cascade design (later stages use relaxed transition
    // bands): any tone generated at the oversampled rate above 0.55 * sr must
    // come back below 20 kHz at least 100 dB down, for every factor.
    let sr = 48_000.0f32;
    let settle = 6_000;
    let len = 24_000;
    for factor in FACTORS {
        let os_sr = sr as f64 * factor as f64;
        let lo = 0.55 * sr as f64;
        let hi = os_sr / 2.0 - 500.0;
        let mut worst = (-400.0f32, 0.0f64, 0.0f32);
        for i in 0..=40 {
            let probe = lo + (hi - lo) * i as f64 / 40.0;
            let mut os = make(factor, sr, 1024);
            let y = run(
                &mut os,
                &silence(settle + len),
                1024,
                add_sine(os_sr, probe),
            );
            let (db, hz) = worst_below(&y[settle..], sr, 20_000.0);
            if db > worst.0 {
                worst = (db, probe, hz);
            }
        }
        println!(
            "factor {factor}: worst alias {:.1} dBFS (probe {:.0} Hz -> {:.0} Hz)",
            worst.0, worst.1, worst.2
        );
        assert!(worst.0 <= -100.0, "factor {factor}: {worst:?}");
    }
}

#[test]
fn os_upsampled_images() {
    // The signal handed to `f` carries no image of the input: everything but
    // the tone itself is at least 100 dB down over the whole oversampled band.
    let sr = 48_000.0f32;
    for factor in FACTORS {
        for hz in [1_000.0f32, 18_000.0] {
            let os_sr = sr * factor as f32;
            let n_in = 30_000;
            let mut seen: Vec<f32> = Vec::with_capacity(n_in * factor);
            let mut os = make(factor, sr, 1000);
            run(&mut os, &sine(sr, hz, 0.0, n_in as f32 / sr), 1000, |x| {
                seen.extend_from_slice(x)
            });
            let tail = &seen[seen.len() - 24_000 * factor..]; // 2 Hz bins
            let spec = spectrum_db(tail);
            let bin_hz = os_sr / tail.len() as f32;
            let tone_bin = (hz / bin_hz).round() as usize;
            assert!(
                spec[tone_bin] > -0.1,
                "factor {factor}, {hz} Hz: tone at {}",
                spec[tone_bin]
            );
            let (db, at) = spec
                .iter()
                .enumerate()
                .filter(|(k, _)| k.abs_diff(tone_bin) > 6)
                .fold(
                    (-400.0f32, 0usize),
                    |(m, a), (k, &v)| if v > m { (v, k) } else { (m, a) },
                );
            println!(
                "factor {factor}, tone {hz} Hz: worst image {db:.1} dB at {:.0} Hz",
                at as f32 * bin_hz
            );
            assert!(
                db <= -100.0,
                "factor {factor}, {hz} Hz: {db} dB at {} Hz",
                at as f32 * bin_hz
            );
        }
    }
}

/// Click low-passed at 1 kHz (4th-order Butterworth), at index `at`.
fn lowpassed_click(sr: f32, n: usize, at: usize) -> Vec<f32> {
    let mut x = vec![0.0f32; n];
    x[at] = 1.0;
    let mut b1 = Biquad::default();
    let mut b2 = Biquad::default();
    b1.set(BiquadKind::LowPass, sr, 1_000.0, 0.541_196, 0.0);
    b2.set(BiquadKind::LowPass, sr, 1_000.0, 1.306_563, 0.0);
    for v in &mut x {
        *v = b2.tick(b1.tick(*v));
    }
    x
}

/// Lag (0..=max_lag) maximising the cross-correlation of `x` and `y`.
fn xcorr_lag(x: &[f32], y: &[f32], max_lag: usize) -> usize {
    (0..=max_lag)
        .map(|lag| {
            let r: f64 = x[..x.len() - lag]
                .iter()
                .zip(&y[lag..])
                .map(|(&a, &b)| a as f64 * b as f64)
                .sum();
            (lag, r)
        })
        .fold(
            (0, f64::MIN),
            |(bl, br), (l, r)| if r > br { (l, r) } else { (bl, br) },
        )
        .0
}

#[test]
fn os_latency_budget() {
    // The brief's case is 44.1 kHz; the other rates are checked the same way.
    for sr in RATES {
        for factor in FACTORS {
            let mut os = make(factor, sr, 256);
            let lat = os.latency();
            let ms = lat as f32 * 1000.0 / sr;
            assert!(
                ms <= 0.5,
                "sr {sr}, factor {factor}: {lat} samples = {ms} ms"
            );

            let n = (0.25 * sr) as usize;
            let x = lowpassed_click(sr, n, n / 4);
            let y = run(&mut os, &x, 256, identity);
            let measured = xcorr_lag(&x, &y, 64);
            println!("sr {sr}, factor {factor}: latency() {lat}, measured {measured}");
            assert!(
                measured.abs_diff(lat) <= 1,
                "sr {sr}, factor {factor}: latency() {lat}, cross-correlation {measured}"
            );

            // Constant for a given sample rate: independent of block size and state.
            os.prepare(sr, 16);
            assert_eq!(os.latency(), lat);
            os.prepare(sr, 2048);
            run(&mut os, &noise(3, 0.0, 5000), 2048, drive);
            assert_eq!(os.latency(), lat);
            os.reset();
            assert_eq!(os.latency(), lat);
        }
    }
}

#[test]
fn os_no_alloc() {
    for factor in FACTORS {
        let mut os = make(factor, 48_000.0, 2048);
        let mut buf = noise(1, -6.0, 2048);
        run_no_alloc(|| {
            os.process(&mut buf, drive);
            os.process(&mut buf[..17], identity);
            os.process(&mut buf[..1], drive);
            os.process(&mut buf[..0], drive);
            os.reset();
            os.process(&mut buf, identity);
        });
    }
}

#[test]
fn os_block_invariance() {
    for sr in RATES {
        for factor in FACTORS {
            let x = noise(9, -3.0, (0.25 * sr) as usize);
            for (name, f) in [("identity", identity as fn(&mut [f32])), ("drive", drive)] {
                let a = run(&mut make(factor, sr, 2048), &x, 16, f);
                let b = run(&mut make(factor, sr, 2048), &x, 2048, f);
                let worst = a
                    .iter()
                    .zip(&b)
                    .map(|(p, q)| (p - q).abs())
                    .fold(0.0f32, f32::max);
                assert!(worst <= 1e-6, "sr {sr}, factor {factor}, {name}: {worst}");
            }
        }
    }
}

#[test]
fn os_oversized_and_odd_blocks() {
    // Blocks larger than max_block are processed in max_block chunks: same output.
    let sr = 48_000.0;
    for factor in FACTORS {
        let x = noise(4, -3.0, 9_000);
        let reference = run(&mut make(factor, sr, 64), &x, 64, drive);
        for (max_block, block) in [(64, 1000), (64, 4500), (64, 9_000), (100, 17), (100, 1)] {
            let y = run(&mut make(factor, sr, max_block), &x, block, drive);
            let worst = y
                .iter()
                .zip(&reference)
                .map(|(p, q)| (p - q).abs())
                .fold(0.0f32, f32::max);
            assert!(
                worst <= 1e-6,
                "factor {factor}, max {max_block}, block {block}: {worst}"
            );
        }
    }
}

#[test]
fn os_calls_f_on_factor_times_len() {
    let mut os = make(4, 48_000.0, 512);
    for n in [0usize, 1, 17, 512] {
        let mut total = 0;
        let mut buf = vec![0.25f32; n];
        os.process(&mut buf, |x| total += x.len());
        assert_eq!(total, 4 * n, "block {n}");
    }
}

#[test]
fn os_unprepared_is_passthrough() {
    let mut os = Oversampler::new(4);
    let mut buf = vec![0.5f32; 64];
    os.process(&mut buf, drive);
    assert!(buf.iter().all(|&v| v == 0.5));
}

#[test]
fn os_reset_matches_fresh() {
    let sr = 48_000.0;
    for factor in FACTORS {
        let x = noise(5, -3.0, 4096);
        let fresh = run(&mut make(factor, sr, 512), &x, 512, drive);
        let mut os = make(factor, sr, 512);
        run(&mut os, &noise(6, 0.0, 3000), 512, drive);
        os.reset();
        let again = run(&mut os, &x, 512, drive);
        assert_eq!(fresh, again, "factor {factor}");
    }
}

#[test]
fn os_clean() {
    for sr in RATES {
        let n = sr as usize; // 1 s
        let signals = [
            noise(2, 0.0, n),
            silence(n),
            impulse(n),
            sine(sr, 1_000.0, 0.0, 1.0),
        ];
        for factor in FACTORS {
            for x in &signals {
                for f in [identity as fn(&mut [f32]), drive] {
                    let mut os = make(factor, sr, 2048);
                    let y = run(&mut os, x, 2048, |b| {
                        assert_clean(b); // what the non-linear stage sees
                        f(b);
                    });
                    assert_clean(&y);
                }
            }
        }
    }
}

#[test]
fn os_halfband_design() {
    // Stage 1 (transition 0.05) and the relaxed later stages of the cascade.
    for (t, n) in [(TRANSITION, 8), (0.225, 4), (0.1375, 5)] {
        let c = halfband_coefs(ATTENUATION_DB, t);
        assert_eq!(c.len(), n, "transition {t}: {c:?}");
        assert!(c.windows(2).all(|w| w[0] < w[1]), "not ascending: {c:?}");
        assert!(c.iter().all(|&a| a > 0.0 && a < 1.0), "unstable: {c:?}");
    }
}
