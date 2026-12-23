//! The factory presets: usable as they come, one after the other.

use boreal_dsp::chain::{Chain, ChainSettings};
use boreal_dsp::presets::{INIT, Preset, factory};
use boreal_dsp::testkit::*;

const SR: f32 = 48_000.0;

/// The left side of a low string picked hard, through a preset.
fn play(p: &Preset) -> Vec<f32> {
    let mut chain = Chain::new();
    chain.set(&p.settings);
    chain.prepare(SR, 64);
    let x = pluck(SR, 73.4, -12.0, 12.0, 1.5);
    let (mut l, mut r) = (vec![0.0; x.len()], vec![0.0; x.len()]);
    for ((x, l), r) in x.chunks(64).zip(l.chunks_mut(64)).zip(r.chunks_mut(64)) {
        chain.process(x, l, r);
    }
    assert_clean(&r);
    l
}

#[test]
fn preset_names_are_unique_and_fit_the_display() {
    let names: Vec<_> = factory().iter().map(|p| p.name).collect();
    assert_eq!(names[0], INIT);
    for (k, name) in names.iter().enumerate() {
        assert!(name.len() <= 14, "{name} is cut");
        let plain = |c: char| c == ' ' || c.is_ascii_uppercase() || c.is_ascii_digit();
        assert!(name.chars().all(plain), "{name}");
        assert!(!names[..k].contains(name), "{name} twice");
    }
}

/// What belongs to the player's rig stays at its default.
#[test]
fn presets_leave_the_rig_alone() {
    let d = ChainSettings::default();
    for p in factory() {
        let s = p.settings;
        assert_eq!(
            (s.cal_dbfs, s.tuner_on, s.tuner_thru, s.out_db),
            (d.cal_dbfs, d.tuner_on, d.tuner_thru, d.out_db),
            "{}",
            p.name
        );
    }
}

/// No jump in volume from one to the next, and nothing that clips.
#[test]
fn presets_play_about_as_loud() {
    let all = factory();
    let init = rms_db(&play(&all[0]));
    for p in &all {
        let y = play(p);
        assert_clean(&y);
        let (level, peak) = (rms_db(&y) - init, peak_db(&y));
        println!("{}: {level:+.1} dB, peak {peak:.1} dBFS", p.name);
        assert!(level.abs() < 6.0, "{}: {level} dB from INIT", p.name);
        assert!(peak < -1.0, "{}: {peak} dBFS", p.name);
    }
}
