use boreal_dsp::Mono;
use boreal_dsp::ember::*;
use boreal_dsp::testkit::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];

fn make(sr: f32, s: EmberSettings) -> Ember {
    let mut e = Ember::new();
    e.set(&s);
    e.prepare(sr, 2048);
    e
}

fn knobs(drive: f32, tone: f32, level: f32) -> EmberSettings {
    EmberSettings { drive, tone, level }
}

fn gain_at_secs(sr: f32, e: &mut Ember, hz: f32, dbfs: f32, secs: f32, skip: f32) -> f32 {
    let x = sine(sr, hz, dbfs, secs);
    let y = process_in_blocks(e, &x, 64);
    let from = (skip * sr) as usize;
    magnitude_db_at(&y[from..], sr, hz) - magnitude_db_at(&x[from..], sr, hz)
}

/// Steady-state response of `e` to a sine, skipping the first 0.25 s.
fn gain_at(sr: f32, e: &mut Ember, hz: f32, dbfs: f32) -> f32 {
    let x = sine(sr, hz, dbfs, 1.0);
    let y = process_in_blocks(e, &x, 64);
    let from = (0.25 * sr) as usize;
    magnitude_db_at(&y[from..], sr, hz) - magnitude_db_at(&x[from..], sr, hz)
}

#[test]
fn ember_mid_hump() {
    for sr in RATES {
        let mut e = make(sr, knobs(0.0, 5.0, 5.0));
        let low = gain_at(sr, &mut e, 100.0, -40.0);
        let mid = gain_at(sr, &mut e, 720.0, -40.0);
        assert!(
            mid >= low + 6.0,
            "sr {sr}: 720 Hz {mid} dB, 100 Hz {low} dB"
        );
    }
}

#[test]
fn ember_unity_at_level_5() {
    for sr in RATES {
        let mut e = make(sr, knobs(0.0, 5.0, 5.0));
        let g = gain_at(sr, &mut e, 1000.0, -12.0);
        assert!(g.abs() <= 1.0, "sr {sr}: {g} dB");
    }
}

#[test]
fn ember_drive_adds_harmonics() {
    for sr in RATES {
        let x = sine(sr, 220.0, -12.0, 1.0);
        let h3 = |drive: f32| {
            let mut e = make(sr, knobs(drive, 5.0, 5.0));
            let y = process_in_blocks(&mut e, &x, 64);
            let y = &y[(0.25 * sr) as usize..];
            magnitude_db_at(y, sr, 660.0) - magnitude_db_at(y, sr, 220.0)
        };
        let (lo, hi) = (h3(0.0), h3(10.0));
        assert!(hi >= lo + 30.0, "sr {sr}: H3 {lo} dB -> {hi} dB");
    }
}

#[test]
fn ember_aliasing() {
    let sr = 48_000.0;
    let hz = aliasing_probe_hz(sr, 3000.0, 1.0);
    // Analyse a whole-second window so the probe frequency stays on a bin.
    let mut e = make(sr, knobs(10.0, 5.0, 5.0));
    let y = process_in_blocks(&mut e, &sine(sr, hz, -12.0, 2.0), 64);
    let a = aliasing_db(&y[sr as usize..], sr, hz);
    assert!(a < -60.0, "aliasing {a} dB at {hz} Hz");
}

#[test]
fn ember_no_click() {
    for sr in RATES {
        let mut e = make(sr, knobs(0.0, 5.0, 5.0));
        let x = sine(sr, 220.0, -12.0, 0.6);
        let change = (0.2 * sr) as usize + 7;
        let mut y = x.clone();
        e.process(&mut y[..change]);
        e.set(&knobs(10.0, 5.0, 5.0));
        e.process(&mut y[change..]);
        assert_no_click(&y, change, sr);
    }
}

#[test]
fn ember_clean() {
    for sr in RATES {
        let n = (0.3 * sr) as usize;
        let signals = [
            noise(3, -6.0, n),
            silence(n),
            impulse(n),
            sine(sr, 1000.0, 0.0, 0.3),
        ];
        for s in [EmberSettings::default(), knobs(10.0, 10.0, 10.0)] {
            for x in &signals {
                let mut e = make(sr, s);
                assert_clean(&process_in_blocks(&mut e, x, 64));
            }
        }
    }
}

#[test]
fn ember_block_invariance() {
    for sr in RATES {
        let x = noise(5, -12.0, 8192);
        let a = process_in_blocks(&mut make(sr, knobs(7.0, 4.0, 6.0)), &x, 16);
        let b = process_in_blocks(&mut make(sr, knobs(7.0, 4.0, 6.0)), &x, 2048);
        let worst = a
            .iter()
            .zip(&b)
            .map(|(p, q)| (p - q).abs())
            .fold(0.0, f32::max);
        assert!(worst < 1e-6, "sr {sr}: {worst}");
    }
}

#[test]
fn ember_no_comb() {
    // DRIVE 0, small signal: the response must be smooth. A clean path that is
    // not delayed by the oversampler latency makes a notch (comb) in the mix.
    for sr in [48_000.0, 96_000.0] {
        let mut e = make(sr, knobs(0.0, 10.0, 5.0));
        let mut resp = Vec::new();
        let mut hz = 100.0f32;
        while hz <= 15_000.0 {
            e.reset();
            resp.push((hz, gain_at_secs(sr, &mut e, hz, -40.0, 0.5, 0.2)));
            hz *= 2f32.powf(1.0 / 12.0);
        }
        for w in resp.windows(3) {
            let mean = 0.5 * (w[0].1 + w[2].1);
            assert!(
                w[1].1 >= mean - 1.0,
                "sr {sr}: notch at {} Hz: {} dB vs neighbours {} / {}",
                w[1].0,
                w[1].1,
                w[0].1,
                w[2].1
            );
        }
    }
}

#[test]
fn ember_no_alloc() {
    let mut e = make(48_000.0, EmberSettings::default());
    let mut buf = noise(9, -12.0, 2048);
    run_no_alloc(|| {
        e.set(&knobs(8.0, 3.0, 6.0));
        e.process(&mut buf);
        e.process(&mut buf[..17]);
    });
}
