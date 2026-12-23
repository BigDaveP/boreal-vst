use boreal_dsp::clamp::*;
use boreal_dsp::testkit::*;
use std::f32::consts::PI;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];
const MAX_BLOCK: usize = 2048;
/// The amplifier the tests put between the two stages: 40 dB, no delay.
const AMP: f32 = 100.0;
/// Two strings a fifth apart, down to a drop A: their sum swells and dips at
/// the difference of their notes, 41 to 27 Hz.
const POWER_CHORDS: [(&str, f32, f32); 4] = [
    ("E2+B2", 82.41, 123.47),
    ("D2+A2", 73.42, 110.0),
    ("C2+G2", 65.41, 98.0),
    ("A1+E2", 55.0, 82.41),
];

fn settings(thresh_db: f32, decay_ms: f32) -> ClampSettings {
    ClampSettings {
        thresh_db,
        decay_ms,
    }
}

fn make_with(sr: f32, on: bool, s: ClampSettings, path_latency: usize) -> Clamp {
    let mut c = Clamp::new();
    c.set(on, &s);
    c.prepare(sr, MAX_BLOCK, path_latency); // snaps to the settings
    c
}

fn make(sr: f32, s: ClampSettings) -> Clamp {
    make_with(sr, true, s, 0)
}

/// `x` through `pre`, a clean `amp`, then `post`.
fn through(c: &mut Clamp, x: &[f32], amp: f32, block: usize) -> Vec<f32> {
    let mut y = x.to_vec();
    for b in y.chunks_mut(block) {
        c.pre(b);
        b.iter_mut().for_each(|v| *v *= amp);
        c.post(b);
    }
    y
}

fn amplified(x: &[f32]) -> Vec<f32> {
    x.iter().map(|v| v * AMP).collect()
}

/// The gains, in dB, that `pre` and `post` apply while the guitar plays `x`.
/// `pre` is read where `x` is large enough to divide by (else its last value
/// holds); `post` is fed a constant, which its low-pass leaves alone.
fn gains_db(c: &mut Clamp, x: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let (mut pre, mut post) = (Vec::new(), Vec::new());
    let mut last = f32::NAN;
    for b in x.chunks(64) {
        let mut y = b.to_vec();
        c.pre(&mut y);
        for (&y, &x) in y.iter().zip(b) {
            if x.abs() > 1e-6 {
                last = y / x;
            }
            pre.push(20.0 * last.log10());
        }
        let mut one = vec![1.0; b.len()];
        c.post(&mut one);
        post.extend(one.iter().map(|g| 20.0 * g.log10()));
    }
    (pre, post)
}

fn total_gain_db(c: &mut Clamp, x: &[f32]) -> Vec<f32> {
    let (pre, post) = gains_db(c, x);
    pre.iter().zip(&post).map(|(a, b)| a + b).collect()
}

/// A sine whose RMS level is `rms`, in dBFS.
fn note(sr: f32, hz: f32, rms: f32, secs: f32) -> Vec<f32> {
    sine(sr, hz, rms + 3.0103, secs)
}

fn mix(a: &[f32], b: &[f32]) -> Vec<f32> {
    a.iter().zip(b).map(|(a, b)| a + b).collect()
}

/// Bit for bit, also once the gate has closed and opened again, and at the
/// lowest level the guarantee names.
#[test]
fn clamp_transparent_when_loud() {
    for sr in RATES {
        let s = ClampSettings::default();
        let rest = (0.5 * sr) as usize;
        for (what, hz, rms, rest) in [
            ("from the start", 110.0, -23.0, 0),
            ("after a rest", 110.0, -23.0, rest),
            ("after a rest, THRESH + 16", 110.0, s.thresh_db + 16.0, rest),
            ("after a rest, THRESH + 16", 73.4, s.thresh_db + 16.0, rest),
        ] {
            let mut x = silence(rest);
            x.extend(note(sr, hz, rms, 0.5));
            let y = through(&mut make(sr, s), &x, AMP, 64);
            let from = rest + (0.100 * sr) as usize;
            let same = y[from..] == amplified(&x)[from..];
            assert!(same, "sr {sr}, {hz} Hz {what}: not bit-exact");
        }
    }
}

#[test]
fn clamp_off_is_transparent() {
    for sr in RATES {
        let n = (0.1 * sr) as usize;
        let mut x = silence(n);
        for db in [-100.0, -70.0, -50.0, -20.0, 0.0] {
            x.extend(gaussian(5, db, n));
        }
        let mut c = make_with(sr, false, ClampSettings::default(), 30);
        assert_eq!(through(&mut c, &x, AMP, 64), amplified(&x), "sr {sr}");
    }
}

#[test]
fn clamp_passes_loud() {
    for sr in RATES {
        let x = sine(sr, 110.0, -12.0, 0.5);
        let mut c = make(sr, ClampSettings::default());
        let y = through(&mut c, &x, 1.0, 64);
        let from = (0.005 * sr) as usize;
        let d = (rms_db(&y[from..]) - rms_db(&x[from..])).abs();
        assert!(d < 0.1, "sr {sr}: {d} dB");
        let worst = (from..x.len())
            .map(|n| (y[n] - x[n]).abs())
            .fold(0.0f32, f32::max);
        assert!(worst < 0.012, "sr {sr}: sample error {worst}");
    }
}

/// Checks the way the gate follows `x` down into the hiss, from 100 ms on: in
/// one gesture, and all the way.
fn assert_one_gesture(what: &str, sr: f32, s: ClampSettings, x: &[f32]) {
    let g = total_gain_db(&mut make(sr, s), x);
    let from = (0.1 * sr) as usize;
    let w = (0.020 * sr) as usize;
    let (mut lowest, mut rise, mut fall) = (g[from], 0.0f32, 0.0f32);
    for i in from..x.len() {
        lowest = lowest.min(g[i]);
        rise = rise.max(g[i] - lowest);
        if i >= from + w {
            fall = fall.max(g[i - w] - g[i]);
        }
    }
    let last = g[x.len() - 1];
    println!("{what}: rises {rise:.2} dB, falls {fall:.2} dB in 20 ms, ends at {last:.1} dB");
    assert_eq!(g[from], 0.0, "{what}: not open on the note");
    assert!(last < -50.0, "{what}: still {last} dB");
    assert!(rise <= 0.5, "{what}: rises {rise} dB");
    assert!(fall <= 6.0, "{what}: falls {fall} dB in 20 ms");
}

/// A note dying into the hiss: the gain follows it down smoothly, and the
/// hiss it leaves does not open the gate again.
#[test]
fn clamp_follows_a_dying_note() {
    for sr in RATES {
        let n = (3.0 * sr) as usize;
        let hiss = gaussian(17, -75.0, n);
        let x: Vec<f32> = (0..n)
            .map(|i| {
                let t = i as f32 / sr;
                10f32.powf((-20.0 - 20.0 * t) / 20.0) * (2.0 * PI * 110.0 * t).sin() + hiss[i]
            })
            .collect();
        assert_one_gesture(&format!("sr {sr}"), sr, settings(-50.0, 60.0), &x);
    }
}

/// The same for power chords, whose strings beat against each other.
#[test]
fn clamp_follows_a_dying_power_chord() {
    for sr in [44_100.0, 48_000.0, 96_000.0] {
        for (name, low, high) in POWER_CHORDS {
            let secs = 3.0;
            let strings = mix(
                &pluck(sr, low, -18.0, 20.0, secs),
                &pluck(sr, high, -18.0, 20.0, secs),
            );
            let x = mix(&strings, &gaussian(19, -94.0, strings.len()));
            for decay_ms in [5.0, 60.0, 188.0] {
                let what = format!("sr {sr}, {name}, DECAY {decay_ms}");
                assert_one_gesture(&what, sr, settings(-45.0, decay_ms), &x);
            }
        }
    }
}

/// A dying palm mute keeps its low thump: nothing of the body is lost while
/// the string is above THRESH, and little of it down to 6 dB under.
#[test]
fn clamp_keeps_the_body_of_a_palm_mute() {
    for sr in RATES {
        // The most the body may lose, in dB: spec 5.3's limit, and what the
        // low-pass at 1.8 kHz takes off an open high E (0.29 dB by its
        // formula, up to 0.30 dB measured here).
        for (hz, most) in [(73.42, 0.5), (82.41, 0.5), (110.0, 0.5), (329.63, 0.35)] {
            // A peak of -12 dBFS, 120 dB per second.
            let x = pluck(sr, hz, -12.0, 120.0, 0.4);
            let s = settings(-42.0, 188.0);
            let y = through(&mut make(sr, s), &x, AMP, 64);
            let body = |x: &[f32]| lows(x, sr, 1000.0);
            let (on, off) = (body(&y), body(&amplified(&x)));
            let w = (0.010 * sr) as usize;
            // Windows of 10 ms with the string between `lo` and `hi` over
            // THRESH: how many, and the body's level in them.
            let level = |y: &[f32], lo: f32, hi: f32| {
                let kept: Vec<f32> = (0..x.len() / w)
                    .map(|i| i * w..(i + 1) * w)
                    .filter(|r| (lo..hi).contains(&(rms_db(&x[r.clone()]) - s.thresh_db)))
                    .flat_map(|r| y[r].to_vec())
                    .collect();
                (kept.len() / w, rms_db(&kept))
            };
            for (lo, hi) in [(3.0, 90.0), (0.0, 3.0), (-6.0, 0.0)] {
                let ((windows, off), (_, on)) = (level(&off, lo, hi), level(&on, lo, hi));
                let what = format!("sr {sr}, {hz} Hz, {lo} to {hi} dB over THRESH");
                println!("{what}: body loses {:.2} dB, {windows} windows", off - on);
                assert!(windows > 0, "{what}: nothing to measure");
                assert!(off - on <= most, "{what}: body loses {} dB", off - on);
            }
        }
    }
}

/// A note that has died down to THRESH: the hiss under it goes down, and the
/// note does not.
#[test]
fn clamp_tames_noise_under_a_weak_note() {
    for sr in RATES {
        let s = settings(-50.0, 60.0);
        let clean = note(sr, 110.0, s.thresh_db, 1.0);
        let x = mix(&clean, &gaussian(23, -62.0, clean.len()));
        let y = through(&mut make(sr, s), &x, AMP, 64);
        let from = (0.3 * sr) as usize;
        let hiss = |x: &[f32]| rms_db(&band(x, sr, 1800.0, 8000.0)[from..]);
        let fund = |x: &[f32]| magnitude_db_at(&x[from..], sr, 110.0);
        let x = amplified(&x);
        let (less, lost) = (hiss(&x) - hiss(&y), fund(&x) - fund(&y));
        println!("sr {sr}: hiss -{less:.1} dB, fundamental -{lost:.1} dB");
        assert!(less >= 6.0, "sr {sr}: only {less} dB less hiss");
        assert!(lost <= 0.5, "sr {sr}: the note loses {lost} dB");
    }
}

#[test]
fn clamp_silence_is_silent() {
    for sr in RATES {
        // Spec 5.3: at least 25 dB less at 10 dB under THRESH, 55 dB at 20 dB
        // under. The closing is gradual in between.
        for (under, want) in [(10.0, 25.0), (20.0, 55.0)] {
            let s = ClampSettings::default();
            let mut x = note(sr, 110.0, -20.0, 0.2);
            x.extend(gaussian(29, s.thresh_db - under, (0.5 * sr) as usize));
            let y = through(&mut make(sr, s), &x, AMP, 64);
            let from = x.len() - (0.3 * sr) as usize;
            let hiss = |x: &[f32]| rms_db(&band(x, sr, 1800.0, 8000.0)[from..]);
            let less = hiss(&amplified(&x)) - hiss(&y);
            println!("sr {sr}: {under} dB under THRESH, -{less:.1} dB");
            assert!(less >= want, "sr {sr}: {under} dB under, only {less} dB");
        }
    }
}

/// The first 10 ms of a note of -20 dBFS after a rest, THRESH high.
#[test]
fn clamp_keeps_the_attack() {
    for sr in RATES {
        for (name, played) in [
            ("sine", sine(sr, 110.0, -20.0, 0.1)),
            ("E2", pluck(sr, 82.41, -20.0, 20.0, 0.1)),
            ("G3", pluck(sr, 196.0, -20.0, 20.0, 0.1)),
            ("E5", pluck(sr, 659.26, -20.0, 20.0, 0.1)),
        ] {
            let mut x = gaussian(31, -94.0, (0.5 * sr) as usize);
            let at = x.len();
            x.extend(played);
            let y = through(&mut make(sr, settings(-42.0, 188.0)), &x, AMP, 64);
            let first = at..at + (0.010 * sr) as usize;
            let d = rms_db(&y[first.clone()]) - rms_db(&amplified(&x)[first]);
            println!("sr {sr}, {name}: first 10 ms {d:.2} dB");
            assert!(d.abs() <= 1.5, "sr {sr}, {name}: first 10 ms {d} dB");
        }
    }
}

/// DECAY is the time the level heard takes to fall 60 dB, once the listener's
/// fixed hold is over. A 1 kHz note stops, from 60 then from 10 dB over
/// THRESH: the gate closes later the first time, by the time of a 50 dB fall.
#[test]
fn clamp_decay_sets_the_closing_time() {
    for sr in RATES {
        for decay_ms in [5.0, 20.0, 60.0, 188.0, 500.0] {
            let s = settings(-80.0, decay_ms);
            let closes_after = |over: f32| {
                let mut x = note(sr, 1000.0, s.thresh_db + over, 0.3);
                let stop = x.len();
                x.extend(silence((0.7 * sr) as usize));
                let (_, post) = gains_db(&mut make(sr, s), &x);
                assert_eq!(post[stop], 0.0, "sr {sr}: not open on the note");
                let shut = post.iter().position(|&g| g < -0.5).expect("never closes");
                1000.0 * (shut - stop) as f32 / sr
            };
            let (loud, soft) = (closes_after(60.0), closes_after(10.0));
            let fall = (loud - soft) * 60.0 / 50.0;
            // What is left once the soft note's own fall is taken off.
            let hold = soft - decay_ms * 10.0 / 60.0;
            println!("sr {sr}, DECAY {decay_ms}: falls in {fall:.1} ms after {hold:.1} ms");
            let margin = f32::max(0.15 * decay_ms, 5.0);
            assert!(
                (fall - decay_ms).abs() <= margin,
                "sr {sr}: DECAY {decay_ms} takes {fall} ms"
            );
            assert!(hold < 50.0, "sr {sr}, DECAY {decay_ms}: holds {hold} ms");
        }
    }
}

/// One absurd sample, as a broken plugin upstream may send: the gate closes
/// again, whether CLAMP was on at that moment or not.
#[test]
fn clamp_recovers_from_a_huge_sample() {
    for sr in RATES {
        for on in [true, false] {
            let s = settings(-42.0, 60.0);
            let mut c = make_with(sr, on, s, 0);
            let mut x = sine(sr, 110.0, -20.0, 0.1);
            x.push(2e19);
            x.extend(gaussian(37, -75.0, (0.1 * sr) as usize));
            through(&mut c, &x, 1.0, 64);
            c.set(true, &s);
            let hiss = gaussian(41, -75.0, (2.0 * sr) as usize);
            let y = through(&mut c, &hiss, 1.0, 64);
            let r = rms_db(&y[(1.0 * sr) as usize..]);
            println!("sr {sr}, on {on}: hiss at {r:.1} dBFS");
            assert!(r <= -110.0, "sr {sr}, on {on}: hiss at {r} dBFS");
        }
    }
}

/// A slow swell from under THRESH, as with a volume knob, comes up smoothly.
#[test]
fn clamp_slow_swell_has_no_jump() {
    for sr in RATES {
        for db_per_s in [5.0, 20.0, 40.0] {
            let secs = 40.0 / db_per_s;
            let n = (secs * sr) as usize;
            let x: Vec<f32> = (0..n)
                .map(|i| {
                    let t = i as f32 / sr;
                    10f32.powf((-75.0 + db_per_s * t) / 20.0)
                        * (2.0 * std::f64::consts::PI * 110.0 * i as f64 / sr as f64).sin() as f32
                })
                .collect();
            let g = total_gain_db(&mut make(sr, ClampSettings::default()), &x);
            let w = (0.002 * sr) as usize;
            let from = (0.2 * sr) as usize;
            let jump = (from..n).map(|i| g[i] - g[i - w]).fold(0.0f32, f32::max);
            println!("sr {sr}, {db_per_s} dB/s: at most {jump:.2} dB in 2 ms");
            assert_eq!(g[n - 1], 0.0, "sr {sr}: not open at the end");
            assert!(jump <= 2.0, "sr {sr}, {db_per_s} dB/s: jumps {jump} dB");
        }
    }
}

/// The gate starts open; on hiss alone it closes at once, whatever DECAY.
#[test]
fn clamp_closes_fast_after_a_reset() {
    for sr in RATES {
        for decay_ms in [60.0, 500.0] {
            let mut c = make(sr, settings(-60.0, decay_ms));
            let hiss = gaussian(43, -80.0, (0.1 * sr) as usize);
            for run in 0..2 {
                let g = total_gain_db(&mut c, &hiss);
                let at = (0.025 * sr) as usize;
                println!("sr {sr}, DECAY {decay_ms}, run {run}: {:.1} dB", g[at]);
                assert!(g[at] < -20.0, "sr {sr}: {} dB after 25 ms", g[at]);
                c.reset();
            }
        }
    }
}

#[test]
fn clamp_no_ripple_on_low_notes() {
    for sr in RATES {
        let s = settings(-50.0, 60.0);
        // A low D, then a bass's low E and low B, where the gate acts: just
        // under THRESH, and where the gain is steep.
        for (hz, most) in [(73.4, 1.0), (41.2, 3.0), (30.87, 3.0)] {
            for under in [4.0, 9.0] {
                let x = note(sr, hz, s.thresh_db - under, 1.0);
                let g = total_gain_db(&mut make(sr, s), &x);
                let steady = &g[(0.3 * sr) as usize..];
                let (lo, hi) = steady
                    .iter()
                    .fold((f32::MAX, f32::MIN), |(lo, hi), &g| (lo.min(g), hi.max(g)));
                let what = format!("sr {sr}, {hz} Hz at THRESH - {under}");
                println!("{what}: gain {lo:.2} to {hi:.2} dB");
                assert!(hi < -1.0, "{what}: the gate does not act");
                assert!(hi - lo < most, "{what}: gain from {lo} to {hi} dB");
            }
        }
    }
}

/// THRESH keeps its meaning: held notes read at about their RMS level. Read
/// from `pre`'s gain, 0.5 dB per dB under THRESH.
#[test]
fn clamp_reads_the_rms_level_of_held_notes() {
    for sr in RATES {
        for hz in [82.41, 196.0, 659.26] {
            let s = settings(-40.0, 60.0);
            let rms = s.thresh_db - 10.0;
            for (name, x) in [
                ("sine", note(sr, hz, rms, 1.0)),
                ("string", {
                    let x = pluck(sr, hz, 0.0, 0.0, 1.0);
                    let g = 10f32.powf((rms - rms_db(&x)) / 20.0);
                    x.iter().map(|v| v * g).collect()
                }),
            ] {
                // From above, as a dying note gets there.
                let mut c = make(sr, s);
                gains_db(&mut c, &note(sr, hz, rms + 30.0, 0.1));
                let (pre, _) = gains_db(&mut c, &x);
                let read = 2.0 * pre[x.len() - 1] + 10.0;
                println!("sr {sr}, {hz} Hz {name}: reads {read:.2} dB over its RMS");
                // A string's wave is uneven: the loudest part of it counts.
                let most = if name == "sine" { 1.5 } else { 3.5 };
                assert!(
                    (-0.5..=most).contains(&read),
                    "sr {sr}, {hz} Hz {name}: {read} dB"
                );
            }
        }
    }
}

/// `post` hears the guitar when the amplified sound reaches it.
#[test]
fn clamp_post_waits_for_the_path() {
    for sr in RATES {
        let at = (0.3 * sr) as usize + 5;
        let mut x = vec![1e-5; at];
        x.resize(at + (0.050 * sr) as usize, 1.0);
        // The first sample, from the attack on, where the gain moves up.
        let opens = |g: &[f32]| {
            let up = (at..g.len()).find(|&n| g[n] > g[n - 1] + 0.1);
            up.expect("never opens") as i64
        };
        for latency in [0usize, 100] {
            let mut c = make_with(sr, true, ClampSettings::default(), latency);
            let (pre, post) = gains_db(&mut c, &x);
            let late = opens(&post) - opens(&pre);
            assert!(
                (late - latency as i64).abs() <= 1,
                "sr {sr}: post opens {late} samples after pre, not {latency}"
            );
        }
    }
}

#[test]
fn clamp_closes_on_hiss() {
    for sr in RATES {
        for hiss in [
            noise(7, -72.0, (0.5 * sr) as usize),
            gaussian(11, -76.0, (0.5 * sr) as usize),
        ] {
            let mut x = sine(sr, 110.0, -12.0, 0.5);
            let from = x.len() + (0.2 * sr) as usize;
            x.extend(hiss);
            let y = through(&mut make(sr, ClampSettings::default()), &x, 1.0, 64);
            let r = rms_db(&y[from..]);
            assert!(r <= -110.0, "sr {sr}: {r} dBFS");
        }
    }
}

fn max_step(x: &[f32], from: usize, to: usize) -> f32 {
    (from..to)
        .map(|n| (x[n] - x[n - 1]).abs())
        .fold(0.0, f32::max)
}

/// True if no step of `y` over `from..to` exceeds 1.1x the largest step of
/// the ungated reference `x` over the same window.
fn click_free(y: &[f32], x: &[f32], from: usize, to: usize) -> bool {
    max_step(y, from, to) <= 1.1 * max_step(x, from, to)
}

fn drop_signal(sr: f32, cut: usize) -> Vec<f32> {
    (0..(0.8 * sr) as usize)
        .map(|n| {
            let db = if n < cut { -20.0 } else { -50.0 };
            10f32.powf(db / 20.0) * (2.0 * std::f32::consts::PI * 110.0 * n as f32 / sr).sin()
        })
        .collect()
}

#[test]
fn clamp_no_click() {
    for sr in RATES {
        // -20 dBFS sine drops (off a zero crossing) to -50 dBFS, below the
        // threshold: signal keeps flowing while the gate closes. Up to there
        // the gate is fully open, so the low-pass has not touched the sound.
        let cut = (0.3 * sr) as usize + (sr / 110.0 / 8.0) as usize;
        let x = drop_signal(sr, cut);
        assert!(x[cut].abs() > 0.001 && x[cut - 1].abs() > 0.001);
        let s = settings(-36.0, 60.0);
        let y = through(&mut make(sr, s), &x, AMP, 64);
        // Window: from just after the input's own level step (at `cut`) to
        // 120 ms later, covering the whole closure.
        let from = cut + 1;
        let to = cut + (0.120 * sr) as usize;
        let g = total_gain_db(&mut make(sr, s), &x);
        println!("sr {sr}: closes from {:.1} to {:.1} dB", g[from], g[to]);
        assert_eq!(g[from], 0.0, "sr {sr}: closing before the window");
        assert!(g[to] < -45.0, "sr {sr}: still open at its end");
        assert!(
            click_free(&y, &amplified(&x), from, to),
            "sr {sr}: click while closing"
        );
    }
}

#[test]
fn clamp_click_check_negative_control() {
    // The same -50 dBFS signal muted by a hard 1 -> 0 gain step must be caught.
    for sr in RATES {
        let cut = (0.3 * sr) as usize + (sr / 110.0 / 8.0) as usize;
        let x = drop_signal(sr, cut);
        let mut at = cut + (0.025 * sr) as usize;
        while x[at].abs() < 0.002 {
            at += 1;
        }
        let mut y = x.clone();
        y[at..].iter_mut().for_each(|v| *v = 0.0);
        let to = cut + (0.120 * sr) as usize;
        assert!(!click_free(&y, &x, cut + 1, to), "sr {sr}: mute not caught");
        assert!(click_free(&x, &x, cut + 1, to));
    }
}

/// THRESH at its top while playing softly: the note goes down, stops and
/// comes back without a step of the gate's own.
#[test]
fn clamp_high_threshold_no_click() {
    for sr in RATES {
        let s = settings(-20.0, 60.0);
        let one = sine(sr, 110.0, -30.0, 0.3);
        let mut x = one.clone();
        x.truncate(one.len() - (sr / 110.0 / 8.0) as usize); // off a zero crossing
        let stop = x.len();
        x.extend(silence((0.2 * sr) as usize));
        let back = x.len();
        x.extend(&one);
        let y = through(&mut make(sr, s), &x, AMP, 64);
        let loud = amplified(&x);
        for (from, to) in [(1, stop), (stop, back), (back, x.len())] {
            assert!(click_free(&y, &loud, from, to), "sr {sr}: click");
        }
        // It really turns the note down, and does not mute it.
        let from = x.len() - (0.1 * sr) as usize;
        let g = rms_db(&y[from..]) - rms_db(&loud[from..]);
        println!("sr {sr}: note at {g:.1} dB");
        assert!((-70.0..-20.0).contains(&g), "sr {sr}: {g} dB");
    }
}

#[test]
fn clamp_threshold_change_no_click() {
    for sr in RATES {
        let x = sine(sr, 110.0, -30.0, 0.6);
        let mut c = make(sr, settings(-60.0, 60.0));
        let (a, b) = x.split_at(x.len() / 2);
        let mut y = through(&mut c, a, AMP, 64);
        c.set(true, &settings(-20.0, 60.0));
        y.extend(through(&mut c, b, AMP, 64));
        // Closes after the change; the fade stays smooth, with no jump above
        // the signal's own steps.
        let skip = (0.010 * sr) as usize; // ignore the initial opening
        assert!(
            click_free(&y, &amplified(&x), skip, x.len()),
            "sr {sr}: click"
        );
        let end = &y[x.len() - (0.1 * sr) as usize..];
        assert!(rms_db(end) < rms_db(&y[skip..a.len()]) - 20.0);
    }
}

#[test]
fn clamp_clean() {
    for sr in RATES {
        for s in [ClampSettings::default(), settings(-20.0, 500.0)] {
            let n = (0.5 * sr) as usize;
            for x in [
                noise(1, -6.0, n),
                silence(n),
                impulse(n),
                sine(sr, 110.0, 0.0, 0.5),
            ] {
                assert_clean(&through(&mut make(sr, s), &x, AMP, 256));
            }
        }
    }
}

#[test]
fn clamp_block_invariance() {
    for sr in RATES {
        let mut x = sine(sr, 110.0, -20.0, 0.3);
        x.extend(noise(3, -75.0, (0.3 * sr) as usize));
        x.extend(sine(sr, 110.0, -45.0, 0.1));
        let half = x.len() / 2 / 960 * 960; // a multiple of every block
        let run = |block: usize| {
            let mut c = make_with(sr, true, settings(-60.0, 60.0), 37);
            let mut y = through(&mut c, &x[..half], AMP, block);
            c.set(true, &settings(-40.0, 100.0));
            y.extend(through(&mut c, &x[half..], AMP, block));
            y
        };
        let want = run(MAX_BLOCK);
        for block in [1, 64, 480] {
            assert_eq!(run(block), want, "sr {sr}: blocks of {block}");
        }
    }
}

#[test]
fn clamp_no_alloc() {
    let sr = 48_000.0;
    let mut c = make_with(sr, true, ClampSettings::default(), 40);
    let mut buf = sine(sr, 110.0, -20.0, 0.05);
    buf.truncate(MAX_BLOCK);
    run_no_alloc(|| {
        c.set(false, &settings(-40.0, 100.0));
        for n in [MAX_BLOCK, 0, 17] {
            c.pre(&mut buf[..n]);
            c.post(&mut buf[..n]);
        }
        c.reset();
    });
}

fn gaussian(seed: u64, db_rms: f32, n: usize) -> Vec<f32> {
    let mut st = seed.max(1);
    let mut u = move || {
        st ^= st << 13;
        st ^= st >> 7;
        st ^= st << 17;
        ((st >> 11) as f64 + 1.0) / ((1u64 << 53) as f64 + 2.0)
    };
    let sigma = 10f64.powf(db_rms as f64 / 20.0);
    (0..n)
        .map(|_| {
            let (a, b) = (u(), u());
            (sigma * (-2.0 * a.ln()).sqrt() * (2.0 * std::f64::consts::PI * b).cos()) as f32
        })
        .collect()
}
