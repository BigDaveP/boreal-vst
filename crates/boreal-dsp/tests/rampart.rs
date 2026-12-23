//! RAMPART: the criteria of the three-amps spec, §4.1 and §7.3.

use boreal_dsp::Mono;
use boreal_dsp::amp::{Forge, Rampart, RampartSettings};
use boreal_dsp::cab::Cab;
use boreal_dsp::cab::ir::Ir;
use boreal_dsp::testkit::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];
const REF_DBFS: f32 = -12.0;

fn make(sr: f32, s: RampartSettings) -> Rampart {
    let mut r = Rampart::new();
    r.set(&s);
    r.prepare(sr, 2048);
    r
}

fn forge(sr: f32) -> Forge {
    let mut f = Forge::new();
    f.prepare(sr, 2048);
    f
}

fn channel(lead: bool) -> RampartSettings {
    RampartSettings {
        lead,
        ..RampartSettings::default()
    }
}

/// Every knob at `v`, every switch on.
fn all_knobs(lead: bool, v: f32) -> RampartSettings {
    RampartSettings {
        lead,
        rhythm_pre: v,
        rhythm_post: v,
        crunch: true,
        bright: true,
        lead_pre: v,
        lead_post: v,
        low: v,
        mid: v,
        high: v,
        resonance: v,
        presence: v,
    }
}

/// How much louder a hard pick comes out than a soft one, dB.
fn touch(sr: f32, pre: f32) -> f32 {
    let s = RampartSettings {
        lead_pre: pre,
        ..RampartSettings::default()
    };
    let level = |dbfs: f32| {
        let y = process_in_blocks(&mut make(sr, s), &sine(sr, 82.4, dbfs, 0.6), 64);
        rms_db(&y[(0.3 * sr) as usize..])
    };
    level(REF_DBFS) - level(-30.0)
}

#[test]
fn rampart_gain_knob_spans_crunch_to_saturation() {
    for sr in RATES {
        let t: Vec<f32> = (1..=5).map(|k| touch(sr, 2.0 * k as f32)).collect();
        println!("sr {sr}: {t:?}");
        assert!(t[0] > 6.0, "PRE 2: {t:?}");
        assert!(touch(sr, 7.0).abs() < 1.0);
        for w in t.windows(2) {
            assert!(w[1] < w[0] + 0.5, "not falling: {t:?}");
        }
    }
}

#[test]
fn rampart_aliasing() {
    for sr in RATES {
        for lead in [false, true] {
            for (name, s) in [
                ("defaults", channel(lead)),
                ("everything at 10", all_knobs(lead, 10.0)),
            ] {
                let f0 = aliasing_probe_hz(sr, 3_000.0, 1.0);
                let x = sine(sr, f0, REF_DBFS, 1.25);
                let y = process_in_blocks(&mut make(sr, s), &x, 64);
                let a = aliasing_db(&y[(0.25 * sr) as usize..], sr, f0);
                println!("sr {sr} lead {lead}, {name}: {a:.1} dB");
                assert!(a < -60.0, "sr {sr} lead {lead}, {name}: {a} dB");
            }
        }
    }
}

/// Tight, not thin: less lows than FORGE for the same mids, and palm mutes
/// that do not drag.
#[test]
fn rampart_lows_are_tighter_than_forge() {
    let sr = 48_000.0;
    let lows_to_mids =
        |y: &[f32]| rms_db(&lows(y, sr, 90.0)) - rms_db(&band(y, sr, 150.0, 2_000.0));
    // Time until the lows are 20 dB under their loudest.
    let tail = |y: &[f32]| {
        let k = 1.0 - (-1.0 / (0.015 * f64::from(sr))).exp();
        let mut e = 0.0f64;
        let env: Vec<f64> = lows(y, sr, 150.0)
            .iter()
            .map(|&v| {
                e += (f64::from(v).powi(2) - e) * k;
                e
            })
            .collect();
        let top = env.iter().cloned().fold(0.0, f64::max);
        env.iter().rposition(|&v| v > 0.01 * top).unwrap() as f32 / sr
    };
    for hz in [55.0, 73.4] {
        let held = pluck(sr, hz, REF_DBFS, 20.0, 1.0);
        let r = lows_to_mids(&process_in_blocks(&mut make(sr, channel(true)), &held, 64));
        let f = lows_to_mids(&process_in_blocks(&mut forge(sr), &held, 64));
        assert!(r < f - 2.0, "{hz} Hz: {r} dB, FORGE {f} dB");
        let mute = pluck(sr, hz, REF_DBFS, 150.0, 0.8);
        let r = tail(&process_in_blocks(&mut make(sr, channel(true)), &mute, 64));
        let f = tail(&process_in_blocks(&mut forge(sr), &mute, 64));
        assert!(r < 1.1 * f, "{hz} Hz: {r} s, FORGE {f} s");
    }
}

/// Same loudness as FORGE by default, through the cabinet (spec §5.3).
#[test]
fn rampart_default_level_matches_forge() {
    let sr = 48_000.0;
    let mut mean = [0.0f32; 3];
    let notes = ["E2", "A2", "D3", "G3"];
    for note in notes {
        let path = format!(
            "{}/../../assets/di/notes/{note}.wav",
            env!("CARGO_MANIFEST_DIR")
        );
        let ir = Ir::from_wav_bytes(&std::fs::read(path).unwrap()).unwrap();
        // The notes peak at 0 dBFS.
        let x: Vec<f32> = ir.samples.iter().map(|v| v * 0.251_19).collect();
        let level = |mut y: Vec<f32>| {
            let mut c = Cab::new();
            c.prepare(sr, 64);
            y = process_in_blocks(&mut c, &y, 64);
            rms_db(&y) / notes.len() as f32
        };
        mean[0] += level(process_in_blocks(&mut forge(sr), &x, 64));
        mean[1] += level(process_in_blocks(&mut make(sr, channel(false)), &x, 64));
        mean[2] += level(process_in_blocks(&mut make(sr, channel(true)), &x, 64));
    }
    println!("FORGE, rhythm, lead: {mean:?}");
    assert!((mean[1] - mean[0]).abs() < 1.0, "{mean:?}");
    assert!((mean[2] - mean[0]).abs() < 1.0, "{mean:?}");
}

#[test]
fn rampart_changes_do_not_click() {
    for sr in [44_100.0, 96_000.0] {
        let x = sine(sr, 220.0, REF_DBFS, 1.0);
        let at = (0.5 * sr) as usize / 64 * 64;
        let lead = channel(true);
        // One knob at a time: together, a rising POST meets a PRE that has
        // not come down yet, which is loud but not a click.
        let knobs = [
            RampartSettings {
                lead_pre: 3.0,
                ..lead
            },
            RampartSettings {
                lead_post: 7.0,
                ..lead
            },
            RampartSettings { low: 9.0, ..lead },
            RampartSettings { mid: 1.0, ..lead },
            RampartSettings { high: 9.0, ..lead },
            RampartSettings {
                resonance: 0.0,
                ..lead
            },
            RampartSettings {
                presence: 9.0,
                ..lead
            },
        ];
        let rhythm = channel(false);
        let switches = [
            RampartSettings {
                crunch: false,
                ..rhythm
            },
            RampartSettings {
                bright: true,
                ..rhythm
            },
        ];
        // The channels at different volumes.
        let loud = |s| RampartSettings {
            lead_post: 8.0,
            rhythm_post: 3.0,
            ..s
        };
        let pairs = [
            (lead, rhythm),
            (rhythm, lead),
            (loud(lead), loud(rhythm)),
            (loud(rhythm), loud(lead)),
        ];
        let cases = pairs
            .into_iter()
            .chain(knobs.map(|k| (lead, k)))
            .chain(switches.map(|k| (rhythm, k)));
        for (from, to) in cases {
            let mut r = make(sr, from);
            let mut y = x.clone();
            for (i, b) in y.chunks_mut(64).enumerate() {
                if i * 64 == at {
                    r.set(&to);
                }
                r.process(b);
            }
            assert_no_click(&y, at, sr);
        }
    }
}

/// Back and forth inside one crossfade ends on the channel asked for.
#[test]
fn rampart_settles_on_the_last_channel_asked_for() {
    let sr = 48_000.0;
    let x = sine(sr, 220.0, REF_DBFS, 1.0);
    let mut r = make(sr, channel(true));
    let mut y = x.clone();
    for (i, b) in y.chunks_mut(64).enumerate() {
        r.set(&channel(!(i == 300 || i == 302)));
        r.process(b);
    }
    let want = process_in_blocks(&mut make(sr, channel(true)), &x, 64);
    let d = rms_db(&y[40_000..]) - rms_db(&want[40_000..]);
    assert!(d.abs() < 0.05, "{d} dB");
}

#[test]
fn rampart_is_clean_and_bounded() {
    for sr in RATES {
        let n = (0.3 * sr) as usize;
        for x in [
            noise(3, 0.0, n),
            silence(n),
            impulse(n),
            sine(sr, 60.0, 0.0, 0.3),
        ] {
            for lead in [false, true] {
                for v in [0.0, 5.0, 10.0] {
                    let mut r = make(sr, all_knobs(lead, v));
                    let y = process_in_blocks(&mut r, &x, 64);
                    assert_clean(&y);
                    assert!(peak_db(&y) < 6.0, "sr {sr}: {} dBFS", peak_db(&y));
                    assert_eq!(r.power_solver_failures(), 0);
                }
            }
        }
    }
}

#[test]
fn rampart_block_invariance() {
    let sr = 48_000.0;
    let x = noise(5, REF_DBFS, 48_000);
    for lead in [false, true] {
        let a = process_in_blocks(&mut make(sr, channel(lead)), &x, 16);
        let b = process_in_blocks(&mut make(sr, channel(lead)), &x, 2048);
        assert_eq!(a, b);
    }
}

#[test]
fn rampart_no_alloc() {
    let mut r = make(48_000.0, channel(true));
    let mut x = noise(1, REF_DBFS, 4_096);
    run_no_alloc(|| {
        for (i, b) in x.chunks_mut(64).enumerate() {
            r.set(&channel(i % 20 < 10));
            r.process(b);
        }
        r.reset();
    });
}

/// Changing amps must not move the guitar in time.
#[test]
fn rampart_latency_is_forge_s() {
    for sr in RATES {
        assert_eq!(make(sr, channel(true)).latency(), forge(sr).latency());
    }
}
