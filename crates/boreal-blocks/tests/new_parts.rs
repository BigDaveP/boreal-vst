//! `pitch`, `reverb` and `quality`: what version 2 of the format brings.

use boreal_blocks::{BlockPedal, Pedal};
use boreal_dsp::Mono;
use boreal_dsp::testkit::{
    assert_clean, noise, process_in_blocks, rms_db, run_no_alloc, silence, sine,
};

const SR: f32 = 48_000.0;

fn pedal(circuit: &str) -> Pedal {
    let file = format!(
        r#"{{"knobs":[{{"id":"a","default":5}}],"sound":{{"version":2,"circuit":[{circuit}]}}}}"#
    );
    Pedal::parse(&file).unwrap()
}

fn play(circuit: &str, x: &[f32]) -> Vec<f32> {
    let mut b = BlockPedal::new(&pedal(circuit));
    b.prepare(SR, 64);
    process_in_blocks(&mut b, x, 64)
}

/// One second of `y`: its strongest frequency, and what is not within 6 Hz of
/// a multiple of `step`, in dB under it.
fn strongest(y: &[f32], step: f64) -> (usize, f64) {
    let n = SR as usize;
    let mut x: Vec<f64> = y[y.len() - n..]
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let t = std::f64::consts::TAU * i as f64 / n as f64;
            f64::from(v)
                * (0.35875 - 0.48829 * t.cos() + 0.14128 * (2.0 * t).cos()
                    - 0.01168 * (3.0 * t).cos())
        })
        .collect();
    let fft = realfft::RealFftPlanner::<f64>::new().plan_fft_forward(n);
    let mut out = fft.make_output_vec();
    fft.process(&mut x, &mut out).unwrap();
    let (mut top, mut other) = ((0, 0.0), 0.0f64);
    for (hz, c) in out.iter().enumerate().take(20_000).skip(10) {
        let level = c.norm();
        if level > top.1 {
            top = (hz, level);
        }
        let hz = hz as f64;
        if (hz - (hz / step).round() * step).abs() > 6.0 {
            other = other.max(level);
        }
    }
    (top.0, 20.0 * (other / top.1).log10())
}

#[test]
fn a_held_note_moves_and_stays_whole() {
    for (hz, shift) in [
        (61.7, -12.0),
        (82.4, 12.0),
        (110.0, 7.0),
        (196.0, -5.0),
        (440.0, 24.0),
        (440.0, -24.0),
        (3_001.0, 12.0),
        (3_001.0, -12.0),
        (220.0, 0.0),
    ] {
        let x = sine(SR, hz, -12.0, 3.0);
        let y = play(
            &format!(r#"{{"id":"p","block":"pitch","shift":{shift}}}"#),
            &x,
        );
        let wanted = hz * (shift / 12.0f32).exp2();
        let (got, other) = strongest(&y, f64::from(wanted));
        assert!(
            (got as f32 - wanted).abs() <= 0.6,
            "{hz} {shift}: {got} / {wanted}"
        );
        assert!(other < -60.0, "{hz} {shift}: {other:.1} dB");
        let level = rms_db(&y[SR as usize..]) - rms_db(&x);
        assert!(level.abs() < 0.2, "{hz} {shift}: {level:.2} dB");
    }
}

/// What goes past the top of the band is taken out before it comes back down.
#[test]
fn a_high_note_moved_too_high_is_quiet() {
    let y = play(
        r#"{"id":"p","block":"pitch","shift":24}"#,
        &sine(SR, 9_000.0, -12.0, 1.0),
    );
    assert!(rms_db(&y[24_000..]) < -35.0);
}

#[test]
fn a_room_falls_as_its_decay_says() {
    for (decay, size) in [(0.6, 0.3), (2.0, 0.6), (5.0, 1.0)] {
        let circuit =
            format!(r#"{{"id":"r","block":"reverb","decay":{decay},"size":{size},"damp":20000}}"#);
        let mut x: Vec<f32> = noise(1, -18.0, 3 * SR as usize);
        x.extend(silence(6 * SR as usize));
        let y = play(&circuit, &x);
        let held = rms_db(&y[2 * SR as usize..3 * SR as usize]) - rms_db(&x[..SR as usize]);
        assert!(held.abs() < 4.0, "{decay} s: {held:.1} dB");
        let at = |s: f32| {
            let i = (s * SR) as usize;
            rms_db(&y[i..i + SR as usize / 10])
        };
        let fall = (at(3.05) - at(3.05 + 0.5 * decay)) / 0.5;
        // The highs go first, whatever the damping.
        assert!((55.0..75.0).contains(&fall), "{decay} s: {fall:.1} dB");
    }
}

#[test]
fn the_two_sides_of_a_room_differ() {
    let p = pedal(r#"{"id":"r","block":"reverb"}"#);
    let x = noise(3, -18.0, 2 * SR as usize);
    let side = |mut b: BlockPedal| {
        b.prepare(SR, 64);
        process_in_blocks(&mut b, &x, 64)[SR as usize..].to_vec()
    };
    let (l, r) = (side(BlockPedal::new(&p)), side(BlockPedal::right(&p)));
    let dot = |a: &[f32], b: &[f32]| -> f32 { a.iter().zip(b).map(|(a, b)| a * b).sum() };
    let same = dot(&l, &r) / (dot(&l, &l) * dot(&r, &r)).sqrt();
    assert!(same.abs() < 0.2, "{same}");
    assert!((rms_db(&l) - rms_db(&r)).abs() < 1.0);
}

/// `high` keeps the sound, and takes out most of what folds.
#[test]
fn high_quality_folds_less_and_sounds_the_same() {
    let clip = |q: &str| {
        format!(
            r#"{{"id":"g","block":"gain","db":50}},{{"id":"c","block":"clip","curve":"hard","quality":"{q}"}}"#
        )
    };
    let octave = |q: &str| format!(r#"{{"id":"o","block":"octave","track":1000,"quality":"{q}"}}"#);
    let x = sine(SR, 3_001.0, -12.0, 2.0);
    for (name, normal, high, least) in [
        ("clip", clip("normal"), clip("high"), 15.0),
        ("octave", octave("normal"), octave("high"), 15.0),
    ] {
        let (a, b) = (play(&normal, &x), play(&high, &x));
        let (fa, fb) = (strongest(&a, 1_500.5).1, strongest(&b, 1_500.5).1);
        println!("{name}: {fa:.1} dB, {fb:.1} dB");
        assert!(fb < fa - least, "{name}: {fa:.1} dB, then {fb:.1} dB");
        // A guitar's low notes, where nothing folds: the same sound.
        let x = sine(SR, 110.0, -12.0, 1.0);
        let (a, b) = (play(&normal, &x), play(&high, &x));
        let level = rms_db(&a[24_000..]) - rms_db(&b[24_000..]);
        assert!(level.abs() < 0.05, "{name}: {level:.3} dB");
    }
}

#[test]
fn they_play_at_every_rate_and_every_block_size() {
    let circuit = r#"
        {"id":"l","block":"lfo","rate":8},
        {"id":"p","block":"pitch","shift":{"knob":"a","from":-24,"to":24,"mod":{"by":"l","amount":6}}},
        {"id":"o","block":"octave","quality":"high"},
        {"id":"c","block":"clip","quality":"high","bias":0.5},
        {"id":"r","block":"reverb","decay":20,"size":{"knob":"a","from":0.1,"to":1},"motion":1}"#;
    let p = pedal(circuit);
    for sr in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        let mut x = noise(9, 0.0, sr as usize);
        x.extend(silence(sr as usize / 2));
        let play = |block: usize| {
            let mut b = BlockPedal::new(&p);
            b.prepare(sr, 64);
            let mut y = x.clone();
            // The knob moves at the same places, whatever the block.
            for (k, half) in y.chunks_mut(5_600).enumerate() {
                b.set(0, (k * 7 % 11) as f32);
                half.chunks_mut(block).for_each(|c| b.process(c));
            }
            y
        };
        let y = play(64);
        assert_clean(&y);
        assert!(play(7) == y, "{sr} Hz");
    }
    let mut b = BlockPedal::new(&p);
    b.prepare(SR, 64);
    let mut x = noise(4, -12.0, 48_000);
    run_no_alloc(|| {
        for (k, c) in x.chunks_mut(64).enumerate() {
            b.set(0, (k % 11) as f32);
            b.process(c);
        }
    });
}

/// Between two clips, everything runs at four times the rate, but not these.
#[test]
fn between_two_clips_they_sound_the_same() {
    let around = |part: &str| {
        format!(
            r#"{{"id":"a","block":"clip","headroom":4}},{part},{{"id":"z","block":"clip","headroom":4}}"#
        )
    };
    let x = sine(SR, 220.0, -30.0, 2.0);
    let shift = r#"{"id":"p","block":"pitch","shift":7}"#;
    let (got, other) = strongest(&play(&around(shift), &x), 329.6);
    assert!((329..=330).contains(&got) && other < -60.0, "{got} {other}");

    let room = r#"{"id":"r","block":"reverb"}"#;
    let mut x = noise(5, -40.0, SR as usize);
    x.extend(silence(SR as usize));
    let (a, b) = (play(room, &x), play(&around(room), &x));
    for part in [24_000..48_000, 52_800..72_000] {
        let level = rms_db(&a[part.clone()]) - rms_db(&b[part]);
        assert!(level.abs() < 0.5, "{level}");
    }
    let cost = |c: &str| pedal(c).cost();
    let gain = r#"{"id":"g","block":"gain"}"#;
    assert!(cost(&around(room)) - cost(&around(gain)) < 60.0);
}

#[test]
fn a_file_says_which_version_it_asks_for() {
    for (circuit, version) in [
        (r#"{"id":"a","block":"gain"}"#, 1),
        (r#"{"id":"a","block":"clip","quality":"normal"}"#, 1),
        (r#"{"id":"a","block":"clip","quality":"high"}"#, 2),
        (r#"{"id":"a","block":"octave","quality":"high"}"#, 2),
        (r#"{"id":"a","block":"pitch"}"#, 2),
        (r#"{"id":"a","block":"reverb"}"#, 2),
    ] {
        assert_eq!(pedal(circuit).version(), version, "{circuit}");
    }
}
