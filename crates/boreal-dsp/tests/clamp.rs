use boreal_dsp::Mono;
use boreal_dsp::clamp::*;
use boreal_dsp::testkit::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];

fn make(sr: f32, s: ClampSettings) -> Clamp {
    let mut c = Clamp::new();
    c.prepare(sr, 2048);
    c.set(&s);
    c.reset();
    c
}

#[test]
fn clamp_passes_loud() {
    for sr in RATES {
        let x = sine(sr, 110.0, -12.0, 0.5);
        let mut c = make(sr, ClampSettings::default());
        let y = process_in_blocks(&mut c, &x, 64);
        let from = (0.005 * sr) as usize;
        let d = (rms_db(&y[from..]) - rms_db(&x[from..])).abs();
        assert!(d < 0.1, "sr {sr}: {d} dB");
        let worst = (from..x.len())
            .map(|n| (y[n] - x[n]).abs())
            .fold(0.0f32, f32::max);
        assert!(worst < 0.012, "sr {sr}: sample error {worst}");
    }
}

#[test]
fn clamp_closes_on_hiss() {
    for sr in RATES {
        let note_len = (0.5 * sr) as usize;
        let mut x = sine(sr, 110.0, -12.0, 0.5);
        let total = note_len + (0.4 * sr) as usize;
        let hiss = noise(7, -70.0, total - note_len);
        x.extend(hiss);
        let mut c = make(sr, ClampSettings::default());
        let y = process_in_blocks(&mut c, &x, 64);
        let from = note_len + (0.2 * sr) as usize;
        let r = rms_db(&y[from..]);
        assert!(r <= -110.0, "sr {sr}: {r} dBFS");
    }
}

#[test]
fn clamp_no_chatter() {
    for sr in RATES {
        // 110 Hz sine decaying slowly from -40 dBFS to -90 dBFS over 2 s, threshold -60.
        let n = (2.0 * sr) as usize;
        let x: Vec<f32> = (0..n)
            .map(|i| {
                let t = i as f32 / sr;
                let db = -40.0 - 25.0 * t;
                10f32.powf(db / 20.0) * (2.0 * std::f32::consts::PI * 110.0 * t).sin()
            })
            .collect();
        let mut c = make(sr, ClampSettings::default());
        let mut transitions = 0;
        let mut was = c.is_open();
        for &s in &x {
            let mut b = [s];
            c.process(&mut b);
            let now = c.is_open();
            if now != was {
                transitions += 1;
                was = now;
            }
        }
        assert!(transitions <= 2, "sr {sr}: {transitions} transitions");
        assert!(transitions >= 1, "sr {sr}: gate never moved");
    }
}

#[test]
fn clamp_no_click() {
    for sr in RATES {
        let s = ClampSettings {
            thresh_db: -30.0,
            decay_ms: 60.0,
        };
        // Brief case: -40 dBFS sine under a -30 dB threshold, cut dead.
        let cut = (0.3 * sr) as usize;
        let mut x = sine(sr, 110.0, -40.0, 0.3);
        x.extend(silence((0.4 * sr) as usize));
        let y = process_in_blocks(&mut make(sr, s), &x, 64);
        assert_no_click(&y, cut, sr);

        // Stronger case: the gate is open (-20 dBFS) and closes after a dead cut.
        let mut x = sine(sr, 110.0, -20.0, 0.3);
        x.extend(sine(sr, 110.0, -20.0, 0.0));
        x.extend(silence((0.4 * sr) as usize));
        let y = process_in_blocks(&mut make(sr, s), &x, 64);
        assert_no_click(&y, cut, sr);
    }
}

#[test]
fn clamp_threshold_change_no_click() {
    for sr in RATES {
        let x = sine(sr, 110.0, -30.0, 0.6);
        let mut c = make(
            sr,
            ClampSettings {
                thresh_db: -60.0,
                decay_ms: 60.0,
            },
        );
        let mut y = x.clone();
        let half = y.len() / 2;
        let (a, b) = y.split_at_mut(half);
        c.process(a);
        c.set(&ClampSettings {
            thresh_db: -20.0,
            decay_ms: 60.0,
        });
        c.process(b);
        // Gate closes after the change; fade must stay smooth, no jump above signal steps.
        let max_in = x
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        let skip = (0.010 * sr) as usize; // ignore the initial opening
        let max_out = y[skip..]
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        assert!(max_out <= 1.1 * max_in, "sr {sr}: {max_out} vs {max_in}");
    }
}

#[test]
fn clamp_clean() {
    let max = ClampSettings {
        thresh_db: -20.0,
        decay_ms: 500.0,
    };
    for sr in RATES {
        for s in [ClampSettings::default(), max] {
            let n = (0.5 * sr) as usize;
            for x in [
                noise(1, -6.0, n),
                silence(n),
                impulse(n),
                sine(sr, 110.0, 0.0, 0.5),
            ] {
                let mut c = make(sr, s);
                let y = process_in_blocks(&mut c, &x, 256);
                assert_clean(&y);
            }
        }
    }
}

#[test]
fn clamp_block_invariance() {
    for sr in RATES {
        let mut x = sine(sr, 110.0, -20.0, 0.3);
        x.extend(noise(3, -75.0, (0.3 * sr) as usize));
        let mut a = make(sr, ClampSettings::default());
        let mut b = make(sr, ClampSettings::default());
        let ya = process_in_blocks(&mut a, &x, 16);
        let yb = process_in_blocks(&mut b, &x, 2048);
        for (i, (p, q)) in ya.iter().zip(&yb).enumerate() {
            assert!((p - q).abs() < 1e-6, "sr {sr}: sample {i}: {p} vs {q}");
        }
    }
}

#[test]
fn clamp_no_alloc() {
    let sr = 48_000.0;
    let mut c = make(sr, ClampSettings::default());
    let mut buf = sine(sr, 110.0, -20.0, 0.05);
    buf.truncate(2048);
    run_no_alloc(|| {
        c.set(&ClampSettings {
            thresh_db: -40.0,
            decay_ms: 100.0,
        });
        c.process(&mut buf);
        c.process(&mut buf[..0]);
    });
}
