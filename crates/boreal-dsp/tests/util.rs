use boreal_dsp::Mono;
use boreal_dsp::testkit::*;
use boreal_dsp::util::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

#[test]
fn db_roundtrip() {
    assert!((db_to_gain(-6.0) - 0.501).abs() < 0.001);
    let mut x = -60.0f32;
    while x <= 12.0 {
        assert!((gain_to_db(db_to_gain(x)) - x).abs() < 1e-4, "x = {x}");
        x += 0.5;
    }
}

#[test]
fn smoother_reaches_target_in_time() {
    let mut s = Smoother::new(20.0);
    s.prepare(48_000.0);
    s.snap(0.0);
    s.set_target(1.0);
    let out: Vec<f32> = (0..1000).map(|_| s.next()).collect();
    assert!(out[959] < 1.0, "sample 959 = {}", out[959]);
    assert_eq!(out[960], 1.0);
    assert!(out.windows(2).all(|w| w[1] >= w[0]));
    assert_eq!(out[999], 1.0);
}

#[test]
fn smoother_snap_jumps() {
    let mut s = Smoother::new(20.0);
    s.prepare(48_000.0);
    s.snap(0.7);
    assert_eq!(s.next(), 0.7);
    assert_eq!(s.next(), 0.7);
}

#[test]
fn biquad_peak_gain() {
    let sr = 48_000.0;
    let mut b = Biquad::default();
    b.set(BiquadKind::Peak, sr, 1000.0, 1.0, 6.0);
    assert!((b.response_db(sr, 1000.0) - 6.0).abs() < 0.05);
    let input = sine(sr, 1000.0, -20.0, 1.0);
    let out: Vec<f32> = input.iter().map(|&x| b.tick(x)).collect();
    let g =
        magnitude_db_at(&out[24_000..], sr, 1000.0) - magnitude_db_at(&input[24_000..], sr, 1000.0);
    assert!((g - 6.0).abs() < 0.1, "measured {g}");
}

#[test]
fn biquad_kinds_are_sane() {
    let sr = 48_000.0;
    let mut b = Biquad::default();
    b.set(BiquadKind::LowPass, sr, 1000.0, 0.707, 0.0);
    assert!(b.response_db(sr, 100.0).abs() < 0.1);
    assert!((b.response_db(sr, 1000.0) + 3.0).abs() < 0.1);
    assert!(b.response_db(sr, 10_000.0) < -30.0);
    b.set(BiquadKind::HighPass, sr, 1000.0, 0.707, 0.0);
    assert!(b.response_db(sr, 10_000.0).abs() < 0.1);
    assert!(b.response_db(sr, 100.0) < -30.0);
    b.set(BiquadKind::Notch, sr, 1000.0, 2.0, 0.0);
    assert!(b.response_db(sr, 1000.0) < -60.0);
    b.set(BiquadKind::LowShelf, sr, 200.0, 0.707, 6.0);
    assert!((b.response_db(sr, 20.0) - 6.0).abs() < 0.2);
    b.set(BiquadKind::HighShelf, sr, 4000.0, 0.707, -6.0);
    assert!((b.response_db(sr, 20_000.0) + 6.0).abs() < 0.5);
    b.set(BiquadKind::BandPass, sr, 1000.0, 2.0, 0.0);
    assert!(b.response_db(sr, 1000.0).abs() < 0.1);
    b.reset();
    assert_eq!(b.tick(0.0), 0.0);
}

#[test]
fn aliasing_detector_sees_fold() {
    let sr = 48_000.0;
    let a = sine(sr, 1000.0, -6.0, 1.0);
    let b = sine(sr, 1337.0, -56.0, 1.0);
    let x: Vec<f32> = a.iter().zip(&b).map(|(p, q)| p + q).collect();
    let al = aliasing_db(&x, sr, 1000.0);
    assert!((al + 50.0).abs() < 1.0, "aliasing {al}");
}

#[test]
fn aliasing_ignores_harmonics() {
    let sr = 48_000.0;
    let a = sine(sr, 1000.0, -6.0, 1.0);
    let h = sine(sr, 3000.0, -20.0, 1.0);
    let x: Vec<f32> = a.iter().zip(&h).map(|(p, q)| p + q).collect();
    assert!(aliasing_db(&x, sr, 1000.0) < -80.0);
}

fn gain_change(ramp: usize) -> (Vec<f32>, usize) {
    let sr = 48_000.0;
    let s = sine(sr, 1000.0, 0.0, 1.0);
    let at = 20_000;
    let x = s
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let g = if i < at {
                0.5
            } else if ramp == 0 || i >= at + ramp {
                1.0
            } else {
                0.5 + 0.5 * (i - at) as f32 / ramp as f32
            };
            v * g
        })
        .collect();
    (x, at)
}

#[test]
#[should_panic]
fn click_detector() {
    let (x, at) = gain_change(0);
    assert_no_click(&x, at, 48_000.0);
}

#[test]
fn click_detector_accepts_ramp() {
    let (x, at) = gain_change(960);
    assert_no_click(&x, at, 48_000.0);
}

#[test]
fn signals_and_measures() {
    let s = sine(48_000.0, 1000.0, -6.0, 0.5);
    assert_eq!(s.len(), 24_000);
    assert!((peak_db(&s) + 6.0).abs() < 0.01);
    assert!((rms_db(&s) + 9.01).abs() < 0.02);
    assert_eq!(noise(1, -20.0, 100), noise(1, -20.0, 100));
    assert_ne!(noise(1, -20.0, 100), noise(2, -20.0, 100));
    assert!(peak_db(&noise(7, -20.0, 10_000)) <= -19.99);
    let i = impulse(8);
    assert_eq!(i[0], 1.0);
    assert!(i[1..].iter().all(|&v| v == 0.0));
    assert!(silence(4).iter().all(|&v| v == 0.0));
}

#[test]
fn assert_clean_accepts_normal_and_zero() {
    assert_clean(&[0.0, 1.0, -1.0, 1e-30, f32::MIN_POSITIVE]);
}

#[test]
#[should_panic]
fn assert_clean_rejects_nan() {
    assert_clean(&[0.0, f32::NAN]);
}

#[test]
#[should_panic]
fn assert_clean_rejects_inf() {
    assert_clean(&[f32::INFINITY]);
}

#[test]
#[should_panic]
fn assert_clean_rejects_denormal() {
    assert_clean(&[1e-40]);
}

struct Gain(f32);
impl Mono for Gain {
    fn prepare(&mut self, _: f32, _: usize) {}
    fn reset(&mut self) {}
    fn process(&mut self, buf: &mut [f32]) {
        for v in buf {
            *v *= self.0;
        }
    }
}

#[test]
fn process_in_blocks_handles_odd_sizes() {
    let x = noise(3, -20.0, 1000);
    let mut g = Gain(2.0);
    let y = process_in_blocks(&mut g, &x, 17);
    assert_eq!(y.len(), x.len());
    assert!(x.iter().zip(&y).all(|(a, b)| *b == a * 2.0));
    assert_eq!(g.latency(), 0);
}

#[test]
fn run_no_alloc_passes_clean_code() {
    let mut a = [1.0f32; 8];
    run_no_alloc(|| a.iter_mut().for_each(|v| *v *= 2.0));
    assert_eq!(a[0], 2.0);
}

#[test]
#[should_panic(expected = "allocat")]
fn run_no_alloc_catches_allocation() {
    run_no_alloc(|| {
        let v = vec![1u8; 64];
        std::hint::black_box(&v);
    });
}

#[test]
fn aliasing_clean_off_bin_sines() {
    for (f0, secs) in [
        (1000.5f32, 1.0f32),
        (82.41, 1.0),
        (329.63, 1.0),
        (1000.0, 65536.0 / 48000.0),
    ] {
        let x = sine(48_000.0, f0, -6.0, secs);
        let al = aliasing_db(&x, 48_000.0, f0);
        assert!(al < -80.0, "f0 {f0}: {al}");
    }
}

#[test]
fn aliasing_ignores_dc() {
    let x: Vec<f32> = sine(48_000.0, 1000.0, -6.0, 1.0)
        .iter()
        .map(|v| v + 0.1)
        .collect();
    assert!(aliasing_db(&x, 48_000.0, 1000.0) < -80.0);
}

#[test]
fn aliasing_probe_makes_folds_visible() {
    let sr = 48_000.0;
    let f = aliasing_probe_hz(sr, 3000.0, 1.0);
    assert!((f - 3000.0).abs() <= 50.0, "probe {f}");
    let clip: Vec<f32> = sine(sr, f, 0.0, 1.0)
        .iter()
        .map(|v| v.clamp(-0.3, 0.3))
        .collect();
    let al = aliasing_db(&clip, sr, f);
    assert!(al > -60.0, "aliasing {al}");
    // 3 kHz itself hides the folds.
    let clip3: Vec<f32> = sine(sr, 3000.0, 0.0, 1.0)
        .iter()
        .map(|v| v.clamp(-0.3, 0.3))
        .collect();
    assert!(aliasing_db(&clip3, sr, 3000.0) < -60.0);
}

#[test]
fn smoother_repeated_same_target_does_not_restart() {
    let mut s = Smoother::new(20.0);
    s.prepare(48_000.0);
    s.snap(0.0);
    let mut out = Vec::new();
    for _ in 0..70 {
        s.set_target(1.0);
        for _ in 0..16 {
            out.push(s.next());
        }
    }
    assert!(out[959] < 1.0);
    assert_eq!(out[960], 1.0);
}

#[test]
fn smoother_retarget_ramps_from_current() {
    let mut s = Smoother::new(20.0);
    s.prepare(48_000.0);
    s.snap(0.0);
    s.set_target(1.0);
    for _ in 0..480 {
        s.next();
    }
    let mid = s.next();
    assert!((mid - 0.5).abs() < 0.01);
    s.set_target(0.0);
    let out: Vec<f32> = (0..1000).map(|_| s.next()).collect();
    assert!((out[0] - (mid + 1.0 / 960.0)).abs() < 1e-3);
    assert!(out[958] > 0.0);
    assert_eq!(out[960], 0.0);
}
