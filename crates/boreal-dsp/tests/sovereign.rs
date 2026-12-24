//! SOVEREIGN: the criteria of the three-amps spec, §4.3 and §7.3.

use boreal_dsp::Mono;
use boreal_dsp::amp::{Forge, Sovereign, SovereignSettings};
use boreal_dsp::cab::Cab;
use boreal_dsp::cab::ir::Ir;
use boreal_dsp::testkit::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];
const REF_DBFS: f32 = -12.0;

fn make(sr: f32, s: SovereignSettings) -> Sovereign {
    let mut a = Sovereign::new();
    a.set(&s);
    a.prepare(sr, 2048);
    a
}

fn forge(sr: f32) -> Forge {
    let mut f = Forge::new();
    f.prepare(sr, 2048);
    f
}

fn input(high: bool) -> SovereignSettings {
    SovereignSettings {
        high,
        ..SovereignSettings::default()
    }
}

fn gain(gain: f32) -> SovereignSettings {
    SovereignSettings {
        gain,
        ..SovereignSettings::default()
    }
}

/// Every knob at `v`.
fn all_knobs(high: bool, v: f32) -> SovereignSettings {
    SovereignSettings {
        high,
        gain: v,
        master: v,
        bass: v,
        middle: v,
        treble: v,
        presence: v,
    }
}

fn play(s: SovereignSettings, x: &[f32]) -> Vec<f32> {
    process_in_blocks(&mut make(48_000.0, s), x, 64)
}

/// How much louder a hard pick comes out than a soft one, dB.
fn touch(sr: f32, hz: f32, s: SovereignSettings) -> f32 {
    let level = |dbfs: f32| {
        let y = process_in_blocks(&mut make(sr, s), &sine(sr, hz, dbfs, 0.6), 64);
        rms_db(&y[(0.3 * sr) as usize..])
    };
    level(REF_DBFS) - level(-30.0)
}

/// Almost clean down low, and still answering to the pick at 7, where the
/// other amps have long given in.
#[test]
fn sovereign_gain_keeps_the_touch() {
    for sr in RATES {
        let t: Vec<f32> = (1..=5)
            .map(|k| touch(sr, 82.4, gain(2.0 * k as f32)))
            .collect();
        let at_7 = touch(sr, 82.4, gain(7.0));
        println!("sr {sr}: {t:?}, at 7: {at_7}");
        assert!(t[0] > 6.0, "GAIN 2: {t:?}");
        assert!((1.0..6.0).contains(&at_7), "GAIN 7: {at_7}");
        for w in t.windows(2) {
            assert!(w[1] < w[0], "not falling: {t:?}");
        }
    }
}

/// Rolling the guitar's volume off cleans the amp up.
#[test]
fn sovereign_cleans_up_when_played_softly() {
    let sr = 48_000.0;
    // Everything but the note itself, against the note.
    let dirt = |dbfs| {
        let y = play(SovereignSettings::default(), &sine(sr, 220.0, dbfs, 1.0));
        let y = &y[24_000..];
        rms_db(&highs(y, sr, 600.0)) - rms_db(y)
    };
    let (hard, soft) = (dirt(REF_DBFS), dirt(-42.0));
    println!("hard {hard} dB, soft {soft} dB");
    assert!(soft < hard - 6.0, "hard {hard} dB, soft {soft} dB");
}

#[test]
fn sovereign_aliasing() {
    for sr in RATES {
        for high in [true, false] {
            for (name, s) in [
                ("defaults", input(high)),
                ("everything at 10", all_knobs(high, 10.0)),
            ] {
                let f0 = aliasing_probe_hz(sr, 3_000.0, 1.0);
                let x = sine(sr, f0, REF_DBFS, 1.25);
                let y = process_in_blocks(&mut make(sr, s), &x, 64);
                let a = aliasing_db(&y[(0.25 * sr) as usize..], sr, f0);
                println!("sr {sr} input I {high}, {name}: {a:.1} dB");
                assert!(a < -60.0, "sr {sr} input I {high}, {name}: {a} dB");
            }
        }
    }
}

/// Input II: less gain, and more lows for the same loudness. The gain is
/// compared in the mids, which input I does not lower.
#[test]
fn sovereign_second_input_is_cleaner_and_fuller() {
    let sr = 48_000.0;
    for g in [4.0, 7.0, 10.0] {
        let at = |high| touch(sr, 440.0, SovereignSettings { high, ..gain(g) });
        let (one, two) = (at(true), at(false));
        assert!(two > one + 2.0, "GAIN {g}: I {one} dB, II {two} dB");
    }
    // Quiet, so that both stay linear.
    let balance = |high| {
        let s = SovereignSettings { high, ..gain(4.0) };
        let level = |hz| rms_db(&play(s, &sine(sr, hz, -60.0, 0.6))[14_400..]);
        level(80.0) - level(800.0)
    };
    let (one, two) = (balance(true), balance(false));
    assert!(two > one + 6.0, "I {one} dB, II {two} dB");
}

/// The bright cap: turning GAIN down takes more lows than highs.
#[test]
fn sovereign_gets_brighter_as_gain_comes_down() {
    let sr = 48_000.0;
    let tilt = |g| {
        let level = |hz| rms_db(&play(gain(g), &sine(sr, hz, -70.0, 0.6))[14_400..]);
        level(3_000.0) - level(150.0)
    };
    let t = [10.0, 7.0, 4.0].map(tilt);
    println!("{t:?}");
    assert!(t[1] > t[0] + 1.0 && t[2] > t[1] + 1.0, "{t:?}");
}

/// Same loudness as FORGE by default, through the cabinet (spec §5.3).
#[test]
fn sovereign_default_level_matches_forge() {
    let sr = 48_000.0;
    let mut mean = [0.0f32; 2];
    let notes = ["E2", "A2", "D3", "G3"];
    for note in notes {
        let path = format!(
            "{}/../../assets/di/notes/{note}.wav",
            env!("CARGO_MANIFEST_DIR")
        );
        let ir = Ir::from_wav_bytes(&std::fs::read(path).unwrap()).unwrap();
        // The notes peak at 0 dBFS.
        let x: Vec<f32> = ir.samples.iter().map(|v| v * 0.251_19).collect();
        let level = |y: Vec<f32>| {
            let mut c = Cab::new();
            c.prepare(sr, 64);
            rms_db(&process_in_blocks(&mut c, &y, 64)) / notes.len() as f32
        };
        mean[0] += level(process_in_blocks(&mut forge(sr), &x, 64));
        mean[1] += level(play(SovereignSettings::default(), &x));
    }
    println!("FORGE, SOVEREIGN: {mean:?}");
    assert!((mean[1] - mean[0]).abs() < 1.0, "{mean:?}");
}

#[test]
fn sovereign_changes_do_not_click() {
    for sr in [44_100.0, 96_000.0] {
        let x = sine(sr, 220.0, REF_DBFS, 1.0);
        let at = (0.5 * sr) as usize / 64 * 64;
        let one = input(true);
        let two = input(false);
        let pairs = [
            (one, two),
            (two, one),
            (one, gain(3.0)),
            (gain(3.0), gain(10.0)),
            (one, SovereignSettings { master: 7.0, ..one }),
            (one, SovereignSettings { bass: 9.0, ..one }),
            (one, SovereignSettings { middle: 2.0, ..one }),
            (one, SovereignSettings { treble: 9.0, ..one }),
            (
                one,
                SovereignSettings {
                    presence: 9.0,
                    ..one
                },
            ),
        ];
        for (from, to) in pairs {
            let mut a = make(sr, from);
            let mut y = x.clone();
            for (i, b) in y.chunks_mut(64).enumerate() {
                if i * 64 == at {
                    a.set(&to);
                }
                a.process(b);
            }
            assert_no_click(&y, at, sr);
        }
    }
}

/// Back and forth inside one crossfade ends on the input asked for.
#[test]
fn sovereign_settles_on_the_last_input_asked_for() {
    let sr = 48_000.0;
    let x = sine(sr, 220.0, REF_DBFS, 1.0);
    let mut a = make(sr, input(true));
    let mut y = x.clone();
    for (i, b) in y.chunks_mut(64).enumerate() {
        a.set(&input(!(i == 300 || i == 302)));
        a.process(b);
    }
    let want = play(input(true), &x);
    let d = rms_db(&y[40_000..]) - rms_db(&want[40_000..]);
    assert!(d.abs() < 0.05, "{d} dB");
}

#[test]
fn sovereign_is_clean_and_bounded() {
    for sr in RATES {
        let n = (0.3 * sr) as usize;
        for x in [
            noise(3, 0.0, n),
            silence(n),
            impulse(n),
            sine(sr, 60.0, 0.0, 0.3),
        ] {
            for high in [true, false] {
                for v in [0.0, 5.0, 10.0] {
                    let mut a = make(sr, all_knobs(high, v));
                    let y = process_in_blocks(&mut a, &x, 64);
                    assert_clean(&y);
                    assert!(peak_db(&y) < 6.0, "sr {sr}: {} dBFS", peak_db(&y));
                    assert_eq!(a.power_solver_failures(), 0);
                }
            }
        }
    }
}

#[test]
fn sovereign_block_invariance() {
    let sr = 48_000.0;
    let x = noise(5, REF_DBFS, 48_000);
    for high in [true, false] {
        let a = process_in_blocks(&mut make(sr, input(high)), &x, 16);
        let b = process_in_blocks(&mut make(sr, input(high)), &x, 2048);
        assert_eq!(a, b);
    }
}

#[test]
fn sovereign_no_alloc() {
    let mut a = make(48_000.0, input(true));
    let mut x = noise(1, REF_DBFS, 4_096);
    run_no_alloc(|| {
        for (i, b) in x.chunks_mut(64).enumerate() {
            a.set(&input(i % 20 < 10));
            a.process(b);
        }
        a.reset();
    });
}

/// Changing amps must not move the guitar in time.
#[test]
fn sovereign_latency_is_forge_s() {
    for sr in RATES {
        assert_eq!(make(sr, input(true)).latency(), forge(sr).latency());
    }
}
