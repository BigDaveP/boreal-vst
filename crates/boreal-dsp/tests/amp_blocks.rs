use boreal_dsp::amp::*;
use boreal_dsp::oversample::Oversampler;
use boreal_dsp::testkit::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];
/// The tube stage runs inside FORGE's 4x oversampler.
const OS: f32 = 4.0;

fn run(x: &[f32], mut f: impl FnMut(f32) -> f32) -> Vec<f32> {
    x.iter().map(|&v| f(v)).collect()
}

/// Steady-state gain in dB of `f` for a sine at `hz`, analysed after `skip` seconds.
fn sine_gain(sr: f32, hz: f32, dbfs: f32, secs: f32, skip: f32, f: impl FnMut(f32) -> f32) -> f32 {
    let x = sine(sr, hz, dbfs, secs);
    let y = run(&x, f);
    let from = (skip * sr) as usize;
    magnitude_db_at(&y[from..], sr, hz) - magnitude_db_at(&x[from..], sr, hz)
}

fn clean_signals(sr: f32) -> Vec<Vec<f32>> {
    let n = (0.3 * sr) as usize;
    vec![
        noise(3, -6.0, n),
        silence(n),
        impulse(n),
        sine(sr, 1000.0, 0.0, 0.3),
    ]
}

// ---------------------------------------------------------------- tube

fn tube(sr_os: f32, bias: f32, drive_db: f32) -> TubeStage {
    let mut t = TubeStage::new(bias, drive_db);
    t.prepare(sr_os);
    t
}

#[test]
fn tube_is_asymmetric() {
    for sr in RATES {
        let sr = sr * OS;
        let mut t = tube(sr, 0.5, 20.0);
        let x = sine(sr, 220.0, -12.0, 0.5);
        let y = run(&x, |v| t.tick(v));
        let y = &y[(0.2 * sr) as usize..];
        let h1 = magnitude_db_at(y, sr, 220.0);
        let h2 = magnitude_db_at(y, sr, 440.0);
        assert!(h2 > h1 - 30.0, "sr {sr}: H1 {h1} dB, H2 {h2} dB");
    }
}

#[test]
fn tube_small_signal_gain_and_coupling() {
    // Small-signal gain equals the drive; the coupling high-pass is -3 dB at 20 Hz.
    for sr in RATES {
        let sr = sr * OS;
        let mut t = tube(sr, 0.5, 20.0);
        let g1k = sine_gain(sr, 1000.0, -80.0, 0.5, 0.25, |v| t.tick(v));
        assert!((g1k - 20.0).abs() < 0.3, "sr {sr}: 1 kHz {g1k} dB");
        let mut t = tube(sr, 0.5, 20.0);
        let g20 = sine_gain(sr, 20.0, -80.0, 2.0, 1.0, |v| t.tick(v));
        assert!((g20 - 17.0).abs() < 0.3, "sr {sr}: 20 Hz {g20} dB");
    }
}

#[test]
fn tube_positive_side_clips_first() {
    // Grid conduction: the positive half saturates at a lower level than the negative half.
    let sr = 192_000.0;
    let mut t = tube(sr, 0.5, 30.0);
    let x = sine(sr, 220.0, -6.0, 0.3);
    let y = run(&x, |v| t.tick(v));
    let y = &y[(0.1 * sr) as usize..];
    let pos = y.iter().fold(0.0f32, |m, &v| m.max(v));
    let neg = y.iter().fold(0.0f32, |m, &v| m.max(-v));
    assert!(neg > 1.5 * pos, "+{pos} / -{neg}");
}

#[test]
fn tube_blocking_follows_signal() {
    let sr = 192_000.0;
    let mut t = tube(sr, 0.5, 20.0);
    assert_eq!(t.bias_shift(), 0.0);
    for v in sine(sr, 220.0, -6.0, 0.1) {
        t.tick(v);
    }
    let charged = t.bias_shift();
    assert!(charged > 0.05, "shift after a loud burst: {charged}");
    for _ in 0..(0.5 * sr) as usize {
        t.tick(0.0);
    }
    let after = t.bias_shift();
    assert!(
        after < 0.01 * charged,
        "shift 500 ms later: {after} (was {charged})"
    );
}

#[test]
fn tube_drive_change_no_click() {
    for sr in RATES {
        let sr = sr * OS;
        let mut t = tube(sr, 0.5, 0.0);
        let x = sine(sr, 220.0, -40.0, 0.6);
        let change = (0.2 * sr) as usize + 7;
        let mut y = run(&x[..change], |v| t.tick(v));
        t.set_drive_db(20.0);
        y.extend(run(&x[change..], |v| t.tick(v)));
        assert_no_click(&y, change, sr);
    }
}

#[test]
fn tube_aliasing_single_stage_4x() {
    // One stage at 40 dB of drive inside a 4x oversampler, 48 kHz.
    let sr = 48_000.0;
    let hz = aliasing_probe_hz(sr, 3000.0, 1.0);
    let mut os = Oversampler::new(4);
    os.prepare(sr, 64);
    let mut t = tube(sr * 4.0, 0.5, 40.0);
    let mut y = sine(sr, hz, -12.0, 2.0);
    for chunk in y.chunks_mut(64) {
        os.process(chunk, |hi| {
            for v in hi {
                *v = t.tick(*v);
            }
        });
    }
    let a = aliasing_db(&y[sr as usize..], sr, hz);
    assert!(a < -60.0, "aliasing {a} dB at {hz} Hz");
}

#[test]
fn tube_clean() {
    for sr in RATES {
        let sr_os = sr * OS;
        for x in clean_signals(sr_os) {
            for (bias, drive) in [(0.5, 20.0), (1.0, 60.0)] {
                let mut t = tube(sr_os, bias, drive);
                assert_clean(&run(&x, |v| t.tick(v)));
            }
        }
    }
}

#[test]
fn tube_no_alloc() {
    let mut t = tube(192_000.0, 0.5, 20.0);
    let x = noise(9, -12.0, 4096);
    let mut acc = 0.0f32;
    run_no_alloc(|| {
        t.set_drive_db(30.0);
        for &v in &x {
            acc += t.tick(v);
        }
    });
    assert!(acc.is_finite());
}

// ---------------------------------------------------------------- tone stack

fn stack(sr: f32, bass: f32, mid: f32, treble: f32) -> ToneStack {
    let mut s = ToneStack::new(ToneStackValues::AMERICAN);
    s.set(bass, mid, treble);
    s.prepare(sr);
    s
}

/// Lowest response in 300..800 Hz, on a 1/24-octave grid.
fn mid_dip(s: &ToneStack, sr: f32) -> f32 {
    let mut hz = 300.0f32;
    let mut lo = f32::INFINITY;
    while hz <= 800.0 {
        lo = lo.min(s.response_db(sr, hz));
        hz *= 2f32.powf(1.0 / 24.0);
    }
    lo.min(s.response_db(sr, 800.0))
}

#[test]
fn tonestack_interacts() {
    for sr in RATES {
        let s5 = stack(sr, 5.0, 5.0, 5.0);
        let r100 = s5.response_db(sr, 100.0);
        let dip = mid_dip(&s5, sr);
        assert!(
            dip <= r100 - 6.0,
            "sr {sr}: 100 Hz {r100} dB, mid dip {dip} dB"
        );

        let s_mid10 = stack(sr, 5.0, 10.0, 5.0);
        let d = (s_mid10.response_db(sr, 100.0) - r100).abs();
        assert!(d > 1.0, "sr {sr}: MID 5 -> 10 moves 100 Hz by {d} dB");

        let s0 = stack(sr, 0.0, 0.0, 0.0);
        let mut hz = 20.0f32;
        while hz <= 20_000.0 {
            let r = s0.response_db(sr, hz);
            assert!(r <= -30.0, "sr {sr}: all at 0, {hz} Hz reads {r} dB");
            hz *= 2f32.powf(1.0 / 12.0);
        }
    }
}

#[test]
fn tonestack_sine_matches_response() {
    for sr in RATES {
        for (b, m, t) in [(5.0, 5.0, 5.0), (10.0, 0.0, 3.0), (2.0, 8.0, 10.0)] {
            for hz in [100.0, 500.0, 3000.0] {
                let mut s = stack(sr, b, m, t);
                let want = s.response_db(sr, hz);
                let got = sine_gain(sr, hz, -20.0, 0.6, 0.3, |v| s.tick(v));
                assert!(
                    (got - want).abs() < 0.1,
                    "sr {sr} knobs {b}/{m}/{t} {hz} Hz: sine {got} dB, analytic {want} dB"
                );
            }
        }
    }
}

#[test]
fn tonestack_knobs_act_where_expected() {
    let sr = 48_000.0;
    let r = |b, m, t, hz| stack(sr, b, m, t).response_db(sr, hz);
    assert!(
        r(10.0, 5.0, 5.0, 80.0) > r(0.0, 5.0, 5.0, 80.0) + 6.0,
        "bass"
    );
    assert!(
        r(5.0, 10.0, 5.0, 500.0) > r(5.0, 0.0, 5.0, 500.0) + 6.0,
        "mid"
    );
    assert!(
        r(5.0, 5.0, 10.0, 5000.0) > r(5.0, 5.0, 0.0, 5000.0) + 6.0,
        "treble"
    );
    // Passive: never above unity.
    let mut hz = 20.0f32;
    while hz <= 20_000.0 {
        assert!(r(10.0, 10.0, 10.0, hz) <= 0.01, "{hz} Hz above 0 dB");
        hz *= 1.1;
    }
}

#[test]
fn tonestack_knob_change_no_click() {
    for sr in RATES {
        let mut s = stack(sr, 5.0, 5.0, 5.0);
        let x = sine(sr, 220.0, -12.0, 0.6);
        let change = (0.2 * sr) as usize + 7;
        let mut y = run(&x[..change], |v| s.tick(v));
        s.set(10.0, 0.0, 10.0);
        y.extend(run(&x[change..], |v| s.tick(v)));
        assert_no_click(&y, change, sr);
    }
}

#[test]
fn tonestack_clean() {
    for sr in RATES {
        for x in clean_signals(sr) {
            for (b, m, t) in [(5.0, 5.0, 5.0), (10.0, 10.0, 10.0), (0.0, 0.0, 0.0)] {
                let mut s = stack(sr, b, m, t);
                assert_clean(&run(&x, |v| s.tick(v)));
            }
        }
    }
}

#[test]
fn tonestack_no_alloc() {
    let mut s = stack(48_000.0, 5.0, 5.0, 5.0);
    let x = noise(9, -12.0, 4096);
    let mut acc = 0.0f32;
    run_no_alloc(|| {
        s.set(7.0, 2.0, 9.0);
        for &v in &x {
            acc += s.tick(v);
        }
    });
    assert!(acc.is_finite());
}

// ---------------------------------------------------------------- power amp

fn power(sr: f32, presence: f32, resonance: f32, master: f32) -> PowerAmp {
    let mut p = PowerAmp::new();
    p.set(presence, resonance, master);
    p.prepare(sr);
    p
}

#[test]
fn power_presence_resonance() {
    // Small signals so that clipping does not skew the measurement.
    for sr in RATES {
        let g = |presence, resonance, hz| {
            let mut p = power(sr, presence, resonance, 5.0);
            sine_gain(sr, hz, -50.0, 0.6, 0.3, |v| p.tick(v))
        };
        let (p0, p10) = (g(0.0, 5.0, 4000.0), g(10.0, 5.0, 4000.0));
        assert!(p10 >= p0 + 6.0, "sr {sr}: presence 4 kHz {p0} -> {p10} dB");
        let (r0, r10) = (g(5.0, 0.0, 100.0), g(5.0, 10.0, 100.0));
        assert!(
            r10 >= r0 + 6.0,
            "sr {sr}: resonance 100 Hz {r0} -> {r10} dB"
        );
    }
}

#[test]
fn power_sag_compresses() {
    for sr in RATES {
        let mut p = power(sr, 5.0, 5.0, 10.0);
        let jump = (0.5 * sr) as usize;
        let mut x = sine(sr, 110.0, -20.0, 1.0);
        let loud = sine(sr, 110.0, -6.0, 1.0);
        x[jump..].copy_from_slice(&loud[jump..]);
        let y = run(&x, |v| p.tick(v));
        // 300 ms is 33 periods of 110 Hz: both windows see the same phase.
        let w = (0.005 * sr) as usize;
        let late = jump + (0.3 * sr) as usize;
        let gain = |at: usize| rms_db(&y[at..at + w]) - rms_db(&x[at..at + w]);
        let (g0, g300) = (gain(jump), gain(late));
        assert!(
            g300 <= g0 - 1.0,
            "sr {sr}: first 5 ms {g0} dB, after 300 ms {g300} dB"
        );
    }
}

#[test]
fn power_push_pull_is_symmetric() {
    // Push-pull cancels even harmonics: H2 well below H3 when clipping.
    let sr = 48_000.0;
    let mut p = power(sr, 5.0, 5.0, 10.0);
    let x = sine(sr, 220.0, -6.0, 1.0);
    let y = run(&x, |v| p.tick(v));
    let y = &y[(0.5 * sr) as usize..];
    let h2 = magnitude_db_at(y, sr, 440.0);
    let h3 = magnitude_db_at(y, sr, 660.0);
    assert!(h3 > h2 + 40.0, "H2 {h2} dB, H3 {h3} dB");
}

#[test]
fn power_hot_input_is_bounded() {
    for sr in RATES {
        let mut p = power(sr, 10.0, 10.0, 10.0);
        let x = sine(sr, 110.0, 12.0, 0.5);
        let y = run(&x, |v| p.tick(v));
        assert_clean(&y);
        let pk = peak_db(&y);
        assert!(pk <= 0.0, "sr {sr}: peak {pk} dBFS");
    }
}

#[test]
fn power_knob_change_no_click() {
    for sr in RATES {
        let mut p = power(sr, 0.0, 0.0, 5.0);
        let x = sine(sr, 220.0, -30.0, 0.6);
        let change = (0.2 * sr) as usize + 7;
        let mut y = run(&x[..change], |v| p.tick(v));
        p.set(10.0, 10.0, 8.0);
        y.extend(run(&x[change..], |v| p.tick(v)));
        assert_no_click(&y, change, sr);
    }
}

#[test]
fn power_clean() {
    for sr in RATES {
        for x in clean_signals(sr) {
            for (pr, re, ma) in [(5.0, 5.0, 5.0), (10.0, 10.0, 10.0)] {
                let mut p = power(sr, pr, re, ma);
                assert_clean(&run(&x, |v| p.tick(v)));
            }
        }
    }
}

#[test]
fn power_no_alloc() {
    let mut p = power(48_000.0, 5.0, 5.0, 5.0);
    let x = noise(9, -12.0, 4096);
    let mut acc = 0.0f32;
    run_no_alloc(|| {
        p.set(8.0, 3.0, 9.0);
        for &v in &x {
            acc += p.tick(v);
        }
    });
    assert!(acc.is_finite());
}

// ------------------------------------------- blocks shared by the new amps

fn one_stage(s: Stage, sr: f32) -> Cascade {
    let mut c = Cascade::new(&[s]);
    c.prepare(sr);
    c
}

const FLAT: Stage = Stage {
    shelf_hz: 0.0,
    shelf_db: 0.0,
    drive_db: 0.0,
    bias: 0.0,
    lp_hz: 0.0,
};

#[test]
fn shelf_keeps_lows_at_its_floor() {
    let sr = 192_000.0;
    let s = Stage {
        shelf_hz: 2_000.0,
        shelf_db: -18.0,
        ..FLAT
    };
    let gain = |s: Stage, hz: f32| {
        let mut c = one_stage(s, sr);
        sine_gain(sr, hz, -60.0, 1.0, 0.5, |v| {
            let mut b = [v];
            c.process(&mut b, |_| {});
            b[0]
        })
    };
    // Relative to the same stage without the shelf (its coupling cap acts
    // on the lows too).
    let low = gain(s, 40.0) - gain(FLAT, 40.0);
    let high = gain(s, 20_000.0) - gain(FLAT, 20_000.0);
    assert!((low + 18.0).abs() < 0.5, "40 Hz: {low} dB");
    assert!(high.abs() < 0.5, "20 kHz: {high} dB");
}

#[test]
fn cold_stage_clips_one_side_first() {
    let sr = 192_000.0;
    let peaks = |bias: f32| {
        let mut c = one_stage(
            Stage {
                drive_db: 12.0,
                bias,
                ..FLAT
            },
            sr,
        );
        let mut y = sine(sr, 220.0, 0.0, 0.5);
        c.process(&mut y, |_| {});
        let y = &y[(0.25 * sr) as usize..];
        (
            y.iter().fold(0.0f32, |m, v| m.max(*v)),
            y.iter().fold(0.0f32, |m, v| m.max(-*v)),
        )
    };
    let (warm_up, warm_down) = peaks(0.5);
    let (cold_up, cold_down) = peaks(-0.9);
    assert!(warm_up < 0.8 * warm_down, "{warm_up} {warm_down}");
    assert!(cold_down < 0.5 * cold_up, "{cold_up} {cold_down}");
}

#[test]
fn crossover_only_touches_quiet_signals() {
    let sr = 384_000.0;
    let gain = |crossover: f64, dbfs: f32| {
        let mut p = PowerAmp::with_voice(PowerVoice {
            crossover,
            ..PowerVoice::FORGE
        });
        p.prepare(sr);
        sine_gain(sr, 1_000.0, dbfs, 0.3, 0.1, |v| p.tick(v))
    };
    let quiet = gain(0.2, -60.0) - gain(0.0, -60.0);
    let loud = gain(0.2, 0.0) - gain(0.0, 0.0);
    // 1 - 0.2 is -1.9 dB.
    assert!((quiet + 1.94).abs() < 0.1, "quiet: {quiet} dB");
    assert!(loud > -1.0, "loud: {loud} dB");
}

#[test]
fn rampart_stack_matches_the_spec() {
    let sr = 192_000.0;
    // Three-amps spec, §4.4: every knob at 5.
    for (hz, want) in [
        (80.0, -5.0),
        (200.0, -6.0),
        (400.0, -8.7),
        (650.0, -9.4),
        (1_000.0, -8.2),
        (2_500.0, -5.2),
        (6_000.0, -4.4),
    ] {
        let mut t = ToneStack::new(ToneStackValues::RAMPART);
        t.prepare(sr);
        let g = sine_gain(sr, hz, -20.0, 0.5, 0.25, |v| t.tick(v));
        assert!((g - want).abs() < 0.5, "{hz} Hz: {g} dB, spec {want}");
    }
}
