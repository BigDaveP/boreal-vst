use boreal_dsp::clamp::*;
use boreal_dsp::testkit::*;
use std::f32::consts::PI;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];
const MAX_BLOCK: usize = 2048;
/// The amplifier the tests put between the two stages: 40 dB, no delay.
const AMP: f32 = 100.0;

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

#[test]
fn clamp_transparent_when_loud() {
    for sr in RATES {
        let x = sine(sr, 110.0, -20.0, 0.5);
        let mut c = make(sr, ClampSettings::default());
        let y = through(&mut c, &x, AMP, 64);
        let from = (0.100 * sr) as usize;
        assert_eq!(y[from..], amplified(&x)[from..], "sr {sr}");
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
        let g = total_gain_db(&mut make(sr, settings(-50.0, 60.0)), &x);
        let from = (0.1 * sr) as usize; // the opening
        let w = (0.020 * sr) as usize;
        let (mut lowest, mut rise, mut fall) = (g[from], 0.0f32, 0.0f32);
        for i in from..n {
            lowest = lowest.min(g[i]);
            rise = rise.max(g[i] - lowest);
            if i >= from + w {
                fall = fall.max(g[i - w] - g[i]);
            }
        }
        println!(
            "sr {sr}: rises {rise:.2} dB at most, falls {fall:.2} dB in 20 ms at most, from {:.1} to {:.1} dB",
            g[from],
            g[n - 1]
        );
        assert_eq!(g[from], 0.0, "sr {sr}: not open on the note");
        assert!(g[n - 1] < -50.0, "sr {sr}: still {} dB", g[n - 1]);
        assert!(rise <= 0.5, "sr {sr}: rises {rise} dB");
        assert!(fall <= 6.0, "sr {sr}: falls {fall} dB in 20 ms");
    }
}

#[test]
fn clamp_tames_noise_under_a_weak_note() {
    for sr in RATES {
        let s = ClampSettings::default();
        let clean = note(sr, 110.0, s.thresh_db + 6.0, 1.0);
        let x = mix(&clean, &gaussian(23, -62.0, clean.len()));
        let y = through(&mut make(sr, s), &x, AMP, 64);
        let from = (0.3 * sr) as usize;
        let hiss = |x: &[f32]| rms_db(&band(x, sr, 1800.0, 8000.0)[from..]);
        let fund = |x: &[f32]| magnitude_db_at(&x[from..], sr, 110.0);
        let x = amplified(&x);
        let (less, lost) = (hiss(&x) - hiss(&y), fund(&x) - fund(&y));
        println!("sr {sr}: hiss -{less:.1} dB, fundamental -{lost:.1} dB");
        assert!(less >= 8.0, "sr {sr}: only {less} dB less hiss");
        assert!(lost <= 8.0, "sr {sr}: the note loses {lost} dB");
    }
}

#[test]
fn clamp_silence_is_silent() {
    for sr in RATES {
        for (under, want) in [(6.0, 25.0), (20.0, 55.0)] {
            let s = ClampSettings::default();
            let mut x = note(sr, 110.0, -20.0, 0.2);
            x.extend(note(sr, 110.0, s.thresh_db - under, 0.3));
            let y = through(&mut make(sr, s), &x, AMP, 64);
            let from = x.len() - (0.1 * sr) as usize;
            let less = rms_db(&amplified(&x)[from..]) - rms_db(&y[from..]);
            println!("sr {sr}: {under} dB under THRESH, -{less:.1} dB");
            assert!(less >= want, "sr {sr}: {under} dB under, only {less} dB");
        }
    }
}

#[test]
fn clamp_keeps_the_attack() {
    for sr in RATES {
        let at = (0.5 * sr) as usize;
        let mut x = silence(at);
        x.extend(sine(sr, 110.0, -20.0, 0.1));
        let y = through(&mut make(sr, settings(-50.0, 60.0)), &x, AMP, 64);
        let first = at..at + (0.010 * sr) as usize;
        let d = rms_db(&y[first.clone()]) - rms_db(&amplified(&x)[first]);
        println!("sr {sr}: first 10 ms {d:.2} dB");
        assert!(d.abs() <= 1.0, "sr {sr}: first 10 ms {d} dB");
    }
}

#[test]
fn clamp_no_ripple_on_low_notes() {
    for sr in RATES {
        let s = settings(-50.0, 60.0);
        // A low D, then a bass's low E and low B: their half periods reach
        // the hold's length or pass it.
        for (hz, over, most) in [
            (73.4, 8.0, 1.0),
            (41.2, 8.0, 3.0),
            (41.2, 4.0, 3.0),
            (30.87, 8.0, 3.0),
            (30.87, 4.0, 3.0),
        ] {
            let x = note(sr, hz, s.thresh_db + over, 1.0);
            let g = total_gain_db(&mut make(sr, s), &x);
            let steady = &g[(0.3 * sr) as usize..];
            let (lo, hi) = steady
                .iter()
                .fold((f32::MAX, f32::MIN), |(lo, hi), &g| (lo.min(g), hi.max(g)));
            println!("sr {sr}, {hz} Hz at THRESH + {over}: gain {lo:.2} to {hi:.2} dB");
            assert!(lo < -0.05, "sr {sr}, {hz} Hz: the gate does not act");
            assert!(
                hi - lo < most,
                "sr {sr}, {hz} Hz at THRESH + {over}: gain from {lo} to {hi} dB"
            );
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
            noise(7, -70.0, (0.5 * sr) as usize),
            gaussian(11, -70.0, (0.5 * sr) as usize),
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
        assert!(g[to] < -50.0, "sr {sr}: still open at its end");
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
