//! Needle ballistics: the damped spring of the VU and tuner needles, and the
//! VU scale.

use boreal_gui::ballistics::{Needle, vu_position};

/// Steps `needle` toward 1.0 at `fps` for `seconds`; returns the position
/// after each frame with its time.
fn trace(mut needle: Needle, fps: f32, seconds: f32) -> Vec<(f32, f32)> {
    let dt = 1.0 / fps;
    let frames = (seconds * fps).round() as usize;
    (1..=frames)
        .map(|k| {
            needle.step(1.0, dt);
            (k as f32 * dt, needle.pos())
        })
        .collect()
}

/// First time the trace reaches `level`.
fn first_reach(trace: &[(f32, f32)], level: f32) -> f32 {
    trace
        .iter()
        .find(|(_, x)| *x >= level)
        .map(|(t, _)| *t)
        .expect("never reached")
}

fn max_pos(trace: &[(f32, f32)]) -> f32 {
    trace.iter().map(|(_, x)| *x).fold(f32::MIN, f32::max)
}

#[test]
fn vu_needle_overshoot() {
    let t = trace(Needle::vu(), 1000.0, 2.0);
    let overshoot = max_pos(&t) - 1.0;
    assert!(
        (overshoot - 0.0152).abs() <= 0.0005,
        "overshoot {:.3} %",
        overshoot * 100.0
    );
    let t99 = first_reach(&t, 0.99);
    assert!((0.22..=0.25).contains(&t99), "99 % at {t99} s");
    // It settles on the target.
    assert!((t.last().unwrap().1 - 1.0).abs() < 1e-4);
}

#[test]
fn needle_frame_rate_independent() {
    for needle in [Needle::vu(), Needle::tuner()] {
        let traces: Vec<_> = [30.0, 60.0, 144.0]
            .iter()
            .map(|&fps| trace(needle.clone(), fps, 1.0))
            .collect();
        // 30, 60 and 144 frames per second meet every 1/6 s.
        for k in 1..=6 {
            let at = |t: &[(f32, f32)], fps: usize| t[k * fps / 6 - 1].1;
            let x30 = at(&traces[0], 30);
            let x60 = at(&traces[1], 60);
            let x144 = at(&traces[2], 144);
            assert!(
                (x30 - x60).abs() <= 1e-4 && (x30 - x144).abs() <= 1e-4,
                "t = {k}/6 s: {x30} {x60} {x144}"
            );
        }
    }
}

#[test]
fn tuner_needle_never_overshoots() {
    let t = trace(Needle::tuner(), 1000.0, 3.0);
    assert!(max_pos(&t) <= 1.0 + 1e-6, "max {}", max_pos(&t));
    let t99 = first_reach(&t, 0.99);
    assert!((0.80..=0.86).contains(&t99), "99 % at {t99} s");
}

#[test]
fn needle_jumps_and_ignores_bad_steps() {
    let mut n = Needle::vu();
    n.jump(0.7);
    assert_eq!(n.pos(), 0.7);
    // At rest on its target, it stays there.
    n.step(0.7, 1.0 / 60.0);
    assert!((n.pos() - 0.7).abs() < 1e-6);
    // A zero, negative or non-finite step, or a non-finite target, changes
    // nothing.
    n.step(0.0, 0.0);
    n.step(0.0, -1.0);
    n.step(0.0, f32::NAN);
    n.step(f32::NAN, 1.0 / 60.0);
    assert_eq!(n.pos(), 0.7);
}

#[test]
fn vu_position_knots() {
    let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
    assert!(close(vu_position(-20.0), 0.0));
    assert!(close(vu_position(0.0), 0.7708));
    assert!(close(vu_position(3.0), 1.0));
    assert!(close(vu_position(-40.0), -0.02));
    assert!(close(vu_position(10.0), 1.04));
    // Linear between the knots.
    assert!(close(vu_position(-10.0), 0.7708 / 2.0));
    assert!(close(vu_position(1.5), (0.7708 + 1.0) / 2.0));
    // No signal at all rests on the left stop.
    assert!(close(vu_position(f32::NEG_INFINITY), -0.02));
    assert!(close(vu_position(f32::NAN), -0.02));
}

#[test]
fn vu_target_reference() {
    use boreal_gui::motion::vu_target;
    let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
    let at_minus_18 = 10f32.powf(-18.0 / 20.0);
    assert!(close(vu_target(at_minus_18, -18.0), 0.7708));
    assert!(close(vu_target(at_minus_18, -12.0), vu_position(-6.0)));
    // Silence, and anything that is not a level, rests on the lower stop.
    assert!(close(vu_target(0.0, -18.0), -0.02));
    assert!(close(vu_target(1e-6, -18.0), -0.02));
    assert!(close(vu_target(f32::NAN, -18.0), -0.02));
    assert!(close(vu_target(-1.0, -18.0), -0.02));
    // A runaway level pins the needle on the upper stop.
    assert!(close(vu_target(f32::INFINITY, -18.0), 1.04));
}

#[test]
fn vu_jumps_when_reduced() {
    use boreal_gui::motion::drive_vu;
    let at_minus_18 = 10f32.powf(-18.0 / 20.0);
    let mut needle = Needle::vu();
    needle.jump(-0.02);
    drive_vu(&mut needle, at_minus_18, -18.0, 1.0 / 60.0, true);
    assert!((needle.pos() - 0.7708).abs() < 1e-4);
    // Without it, one frame only starts to move.
    let mut needle = Needle::vu();
    needle.jump(-0.02);
    drive_vu(&mut needle, at_minus_18, -18.0, 1.0 / 60.0, false);
    assert!(
        needle.pos() > -0.02 && needle.pos() < 0.5,
        "{}",
        needle.pos()
    );
}
