use boreal_dsp::Mono;
use boreal_dsp::cab::*;
use boreal_dsp::testkit::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];

fn make(sr: f32, s: CabSettings) -> Cab {
    let mut c = Cab::new();
    c.set(&s);
    c.prepare(sr, 2048); // snaps the smoothers to the settings
    c
}

fn settings(on: bool, level_db: f32) -> CabSettings {
    CabSettings {
        on,
        level_db,
        ..CabSettings::default()
    }
}

/// Steady-state gain of `c` at `hz` (dB), skipping the first 0.25 s (the IR
/// is cut to 170 ms, so the convolution has fully settled by then).
fn gain_at(sr: f32, c: &mut Cab, hz: f32) -> f32 {
    let x = sine(sr, hz, -12.0, 1.0);
    let y = process_in_blocks(c, &x, 64);
    assert_clean(&y);
    let from = (0.25 * sr) as usize;
    magnitude_db_at(&y[from..], sr, hz) - magnitude_db_at(&x[from..], sr, hz)
}

#[test]
fn cab_default_settings() {
    assert_eq!(CabSettings::default(), settings(true, 0.0));
}

#[test]
fn cab_default_ir_shape() {
    for sr in RATES {
        let mut c = make(sr, CabSettings::default());
        let g1k = gain_at(sr, &mut c, 1000.0);
        c.reset();
        let g8k = gain_at(sr, &mut c, 8000.0);
        assert!(g8k <= g1k - 20.0, "sr {sr}: 8 kHz {g8k} dB, 1 kHz {g1k} dB");
    }
}

#[test]
fn cab_rates() {
    let mut c = Cab::new();
    c.set(&CabSettings::default());
    let mut g = Vec::new();
    for sr in [44_100.0, 96_000.0, 48_000.0] {
        c.prepare(sr, 2048);
        g.push((sr, gain_at(sr, &mut c, 1000.0)));
    }
    let (lo, hi) = g
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), &(_, v)| (l.min(v), h.max(v)));
    assert!(hi - lo <= 0.5, "1 kHz response across rates: {g:?}");
}

#[test]
fn cab_level_and_bypass() {
    for sr in RATES {
        // LEVEL -6 dB.
        let g0 = gain_at(sr, &mut make(sr, settings(true, 0.0)), 1000.0);
        let g6 = gain_at(sr, &mut make(sr, settings(true, -6.0)), 1000.0);
        assert!(
            ((g6 - g0) - -6.0).abs() <= 0.1,
            "sr {sr}: level -6 gives {} dB",
            g6 - g0
        );

        // Off: output = input, whatever the level.
        let x = noise(4, -12.0, (0.2 * sr) as usize);
        let y = process_in_blocks(&mut make(sr, settings(false, -6.0)), &x, 64);
        assert_eq!(y, x, "sr {sr}: bypass is not transparent");

        // Toggling `on` while playing: 5 ms crossfade, no click, both ways.
        for (from, to) in [(true, false), (false, true)] {
            let x = sine(sr, 1000.0, -12.0, 0.8);
            let mut c = make(sr, settings(from, 0.0));
            let at = (0.3 * sr) as usize;
            let mut y = x.clone();
            c.process(&mut y[..at]);
            c.set(&settings(to, 0.0));
            c.process(&mut y[at..]);
            assert_clean(&y);
            assert_no_click(&y, at, sr);
            // After the fade, bypass is exact.
            if !to {
                let after = at + (0.010 * sr) as usize;
                assert_eq!(y[after..], x[after..], "sr {sr}: not dry after fade");
            }
        }
    }
}

#[test]
fn cab_click_check_negative_control() {
    // Switching from wet to dry with no fade must be caught by assert_no_click.
    let sr = 48_000.0;
    let x = sine(sr, 1000.0, -12.0, 0.8);
    let at = (0.3 * sr) as usize;
    let mut y = x.clone();
    let mut c = make(sr, settings(true, 0.0));
    c.process(&mut y);
    y[at..].copy_from_slice(&x[at..]);
    let r = std::panic::catch_unwind(|| assert_no_click(&y, at, sr));
    assert!(r.is_err(), "hard switch not caught");
}

#[test]
fn cab_clean() {
    for sr in RATES {
        let n = (0.3 * sr) as usize;
        let signals = [
            noise(3, -6.0, n),
            silence(n),
            impulse(n),
            sine(sr, 1000.0, 0.0, 0.3),
        ];
        for s in [CabSettings::default(), settings(true, 12.0)] {
            for x in &signals {
                let mut c = make(sr, s);
                assert_clean(&process_in_blocks(&mut c, x, 64));
            }
        }
    }
}

#[test]
fn cab_block_invariance() {
    for sr in RATES {
        let x = noise(5, -12.0, 16_384);
        let run = |block: usize| {
            let mut c = make(sr, settings(true, -3.0));
            let mut y = x.clone();
            let split = 5_000;
            for chunk in y[..split].chunks_mut(block) {
                c.process(chunk);
            }
            // Parameter changes mid-stream, at the same sample for both runs.
            c.set(&settings(false, 6.0));
            for chunk in y[split..].chunks_mut(block) {
                c.process(chunk);
            }
            y
        };
        let (a, b) = (run(16), run(2048));
        let worst = a
            .iter()
            .zip(&b)
            .map(|(p, q)| (p - q).abs())
            .fold(0.0, f32::max);
        assert!(worst < 1e-6, "sr {sr}: {worst}");
    }
}

#[test]
fn cab_oversized_blocks() {
    // Blocks of 0, 1, 17 and larger than max_block give the same output as 64.
    let sr = 48_000.0;
    let x = noise(6, -12.0, 12_000);
    let reference = process_in_blocks(&mut make(sr, CabSettings::default()), &x, 64);
    let mut c = Cab::new();
    c.prepare(sr, 64);
    let mut y = x.clone();
    let (mut i, mut k) = (0, 0);
    let sizes = [0usize, 1, 17, 5000];
    while i < y.len() {
        let n = sizes[k % sizes.len()].min(y.len() - i);
        c.process(&mut y[i..i + n]);
        i += n;
        k += 1;
    }
    let worst = y
        .iter()
        .zip(&reference)
        .map(|(p, q)| (p - q).abs())
        .fold(0.0, f32::max);
    assert!(worst < 1e-6, "{worst}");
}

#[test]
fn cab_user_ir() {
    // A one-tap user IR (prepared to unit energy at 48 kHz) is a plain gain of 1.
    let sr = 48_000.0;
    let mut c = make(sr, CabSettings::default());
    c.load_user_ir(vec![0.5]);
    let x = noise(8, -12.0, 4096);
    let y = process_in_blocks(&mut c, &x, 64);
    let worst = y
        .iter()
        .zip(&x)
        .map(|(p, q)| (p - q).abs())
        .fold(0.0, f32::max);
    assert!(worst < 1e-6, "{worst}");
    // A silent or empty IR is ignored: the cab keeps the current one.
    c.load_user_ir(vec![]);
    c.load_user_ir(vec![0.0; 100]);
    c.reset();
    let y = process_in_blocks(&mut c, &x, 64);
    assert!((rms_db(&y) - rms_db(&x)).abs() < 1e-3);
}

#[test]
fn cab_no_alloc() {
    let mut c = make(48_000.0, CabSettings::default());
    let mut buf = noise(9, -12.0, 4096);
    run_no_alloc(|| {
        c.set(&settings(false, -6.0));
        c.process(&mut buf[..2048]);
        c.set(&settings(true, 3.0));
        c.process(&mut buf[..17]);
        c.process(&mut buf); // larger than max_block
        c.reset();
    });
}

/// The top left speaker, `radius` cones from its centre, at `distance_cm`.
fn mic_at(radius: f32, distance_cm: f32) -> CabSettings {
    CabSettings {
        mic: MicSettings {
            x: (mic::SPEAKERS_CM[0][0] + radius * mic::CONE_CM) / mic::FRONT_CM[0],
            y: mic::SPEAKERS_CM[0][1] / mic::FRONT_CM[1],
            distance_cm,
        },
        ..CabSettings::default()
    }
}

/// The recorded place adds nothing to the convolution, to the bit.
#[test]
fn mic_at_the_recorded_place_is_the_recording() {
    for sr in RATES {
        let x = noise(9, -12.0, (0.3 * sr) as usize);
        let y = process_in_blocks(&mut make(sr, CabSettings::default()), &x, 64);
        let ir = Ir::from_wav_bytes(include_bytes!(
            "../../../assets/ir/4x12-v30/4x12-v30-dyn-even.wav"
        ))
        .unwrap();
        let mut conv = Convolver::new(&ir.prepared(sr), 2048);
        let mut z = x.clone();
        z.chunks_mut(64).for_each(|c| conv.process(c));
        // The bypass crossfade rounds: `x + 1 * (y - x)`.
        z.iter_mut().zip(&x).for_each(|(z, &x)| *z = x + (*z - x));
        assert_eq!(y, z, "sr {sr}");
    }
}

/// Off centre is darker, step by step; the centre is brighter than recorded.
#[test]
fn mic_across_the_cone_changes_the_highs() {
    for sr in RATES {
        let gain = |s, hz| gain_at(sr, &mut make(sr, s), hz);
        let highs: Vec<f32> = [0.0, 0.25, 0.5, 0.75, 1.0]
            .iter()
            .map(|&r| gain(mic_at(r, 2.5), 5000.0))
            .collect();
        assert!(highs.windows(2).all(|w| w[1] < w[0] - 0.8), "{highs:?}");
        assert!(highs[0] - highs[4] > 6.0, "{highs:?}");
        let lows = gain(mic_at(0.0, 2.5), 150.0) - gain(mic_at(1.0, 2.5), 150.0);
        assert!(lows.abs() < 0.3, "sr {sr}: lows move by {lows} dB");
    }
}

/// Moving back takes the lows away, keeps the mids, and narrows the
/// difference between the centre and the edge.
#[test]
fn mic_distance_changes_the_lows() {
    for sr in RATES {
        let gain = |s, hz| gain_at(sr, &mut make(sr, s), hz);
        let lows: Vec<f32> = [0.0, 5.0, 15.0, 30.0]
            .iter()
            .map(|&d| gain(mic_at(0.5, d), 100.0))
            .collect();
        assert!(lows.windows(2).all(|w| w[1] < w[0] - 1.5), "{lows:?}");
        let mids = gain(mic_at(0.5, 0.0), 1500.0) - gain(mic_at(0.5, 30.0), 1500.0);
        assert!(mids.abs() < 1.0, "sr {sr}: mids move by {mids} dB");
        let spread = |d| gain(mic_at(0.0, d), 5000.0) - gain(mic_at(1.0, d), 5000.0);
        assert!(spread(30.0) < 0.5 * spread(0.0));
    }
}

/// Every speaker sounds the same: only the place on its cone counts.
#[test]
fn mic_radius_is_from_the_nearest_speaker() {
    for c in mic::SPEAKERS_CM {
        let m = MicSettings {
            x: c[0] / mic::FRONT_CM[0],
            y: c[1] / mic::FRONT_CM[1],
            distance_cm: 0.0,
        };
        assert!(m.radius() < 1e-3);
    }
    let corner = MicSettings {
        x: 0.0,
        y: 0.0,
        distance_cm: 0.0,
    };
    assert!((1.0..=1.25).contains(&corner.radius()));
}

/// Dragging the microphone while playing: no click, no allocation, and back
/// at the recorded place the sound is the recording again.
#[test]
fn mic_moves_while_playing() {
    for sr in RATES {
        let x = sine(sr, 220.0, -12.0, 2.0);
        let still = process_in_blocks(&mut make(sr, CabSettings::default()), &x, 64);
        let mut c = make(sr, CabSettings::default());
        let mut y = x.clone();
        let blocks = y.len() / 64;
        assert_no_alloc::assert_no_alloc(|| {
            for (i, b) in y.chunks_mut(64).enumerate() {
                let t = i as f32 / blocks as f32;
                let away = if (0.2..0.5).contains(&t) { 1.0 } else { 0.0 };
                let mut s = mic_at(away, 2.5 + 27.5 * away);
                if away == 0.0 {
                    s = CabSettings::default();
                }
                c.set(&s);
                c.process(b);
            }
        });
        assert_clean(&y);
        let step = |v: &[f32]| {
            v.windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0, f32::max)
        };
        let from = (0.25 * sr) as usize;
        assert!(
            step(&y[from..]) < 1.3 * step(&still[from..]),
            "sr {sr}: click"
        );
        let last = y.len() - (0.2 * sr) as usize;
        for (a, b) in y[last..].iter().zip(&still[last..]) {
            assert!((a - b).abs() < 1e-6, "sr {sr}: {a} {b}");
        }
    }
}

#[test]
fn mic_survives_bad_values() {
    for bad in [f32::NAN, f32::INFINITY, -5.0, 1e9] {
        let s = CabSettings {
            mic: MicSettings {
                x: bad,
                y: bad,
                distance_cm: bad,
            },
            ..CabSettings::default()
        };
        let x = noise(3, -12.0, 9600);
        assert_clean(&process_in_blocks(&mut make(48_000.0, s), &x, 64));
    }
}
