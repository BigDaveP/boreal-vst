//! The amp opened at its effects loop: same sound, later by `loop_latency()`.

use boreal_dsp::Mono;
use boreal_dsp::amp::{
    AmpModel, AmpRack, ForgeChannelSettings, ForgeSettings, RampartSettings, RegentSettings,
    SovereignSettings,
};
use boreal_dsp::testkit::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];
const SR: f32 = 48_000.0;
const BLOCK: usize = 64;

/// An amp on one of its channels.
#[derive(Clone, Copy, Debug)]
struct Sound(AmpModel, u8);

const SOUNDS: [Sound; 9] = [
    Sound(AmpModel::Forge, 1),
    Sound(AmpModel::Forge, 2),
    Sound(AmpModel::Forge, 3),
    Sound(AmpModel::Rampart, 1),
    Sound(AmpModel::Rampart, 2),
    Sound(AmpModel::Regent, 1),
    Sound(AmpModel::Regent, 2),
    Sound(AmpModel::Sovereign, 1),
    Sound(AmpModel::Sovereign, 2),
];

fn choose(r: &mut AmpRack, Sound(model, channel): Sound) {
    let forge = ForgeSettings {
        channel,
        ..ForgeSettings::default()
    };
    let rampart = RampartSettings {
        lead: channel == 2,
        ..RampartSettings::default()
    };
    let regent = RegentSettings {
        lead: channel == 2,
        ..RegentSettings::default()
    };
    let sovereign = SovereignSettings {
        high: channel == 1,
        ..SovereignSettings::default()
    };
    r.set(model, &forge, &rampart, &regent, &sovereign);
}

fn rack(sr: f32, sound: Sound) -> AmpRack {
    let mut r = AmpRack::new();
    choose(&mut r, sound);
    r.prepare(sr, 2048);
    r
}

fn whole(sr: f32, sound: Sound, x: &[f32]) -> Vec<f32> {
    process_in_blocks(&mut rack(sr, sound), x, BLOCK)
}

/// Open, with nothing in the loop, choosing `changes[k].1` at block
/// `changes[k].0`.
fn open(r: &mut AmpRack, x: &[f32], changes: &[(usize, Sound)]) -> Vec<f32> {
    let mut y = x.to_vec();
    for (k, b) in y.chunks_mut(BLOCK).enumerate() {
        if let Some((_, s)) = changes.iter().find(|(at, _)| *at == k) {
            choose(r, *s);
        }
        r.process_preamp(b);
        r.process_power(0, b);
    }
    y
}

/// Level of `a - b` under `b`, dB.
fn apart(a: &[f32], b: &[f32]) -> f32 {
    let d: Vec<f32> = a.iter().zip(b).map(|(a, b)| a - b).collect();
    rms_db(&d) - rms_db(b)
}

#[test]
fn open_amp_sounds_like_the_whole_one() {
    for sr in [44_100.0, 48_000.0, 96_000.0] {
        let x = pluck(sr, 82.4, -12.0, 12.0, 0.6);
        for s in SOUNDS {
            let want = whole(sr, s, &x);
            let mut r = rack(sr, s);
            let y = open(&mut r, &x, &[]);
            assert!((rms_db(&y) - rms_db(&want)).abs() < 0.1, "{s:?}");
            // The best match is at the latency announced.
            let at = |late: usize| apart(&y[late..], &want);
            let late = r.loop_latency();
            assert!(at(late) < -20.0, "sr {sr} {s:?}: {} dB", at(late));
            assert!(at(late) < at(late - 1) && at(late) < at(late + 1), "{s:?}");
        }
    }
}

#[test]
fn loop_latency_is_the_same_for_every_amp_and_short() {
    for sr in RATES {
        let late = SOUNDS.map(|s| {
            let r = rack(sr, s);
            (r.latency(), r.loop_latency())
        });
        assert!(late.iter().all(|l| *l == late[0]), "sr {sr}: {late:?}");
        let ms = (late[0].0 + late[0].1) as f32 / sr * 1000.0;
        assert!(ms < 1.0, "sr {sr}: {ms} ms");
    }
}

/// Room for a pedal that clips, on either side.
#[test]
fn loop_level_suits_a_pedal() {
    let x = pluck(SR, 82.4, -12.0, 12.0, 0.6);
    for s in SOUNDS {
        let mut y = x.clone();
        let mut r = rack(SR, s);
        y.chunks_mut(BLOCK).for_each(|b| r.process_preamp(b));
        let peak = peak_db(&y);
        assert!((-20.0..-8.0).contains(&peak), "{s:?}: {peak} dBFS");
    }
}

#[test]
fn open_amp_aliasing() {
    for sr in [44_100.0, 48_000.0] {
        let f0 = aliasing_probe_hz(sr, 3_000.0, 1.0);
        let x = sine(sr, f0, -12.0, 1.25);
        let steady = (0.25 * sr) as usize;
        for s in SOUNDS {
            let y = open(&mut rack(sr, s), &x, &[]);
            let a = aliasing_db(&y[steady..], sr, f0);
            println!("sr {sr} {s:?}: {a:.1} dB");
            assert!(a < -60.0, "sr {sr} {s:?}: {a} dB");
        }
    }
}

/// The right side comes and goes with the pedals that need it. It must come
/// back where the left one is: with the same sound on both, no difference.
#[test]
fn right_side_starts_where_the_left_one_is() {
    let x = pluck(SR, 82.4, -12.0, 12.0, 0.6);
    for s in SOUNDS {
        let mut r = rack(SR, s);
        for (k, b) in x.chunks(BLOCK).enumerate() {
            if k == 200 {
                // While the amp fades to the other one, too.
                choose(&mut r, SOUNDS[(s.0 == AmpModel::Forge) as usize * 4]);
            }
            let mut left = b.to_vec();
            r.process_preamp(&mut left);
            let mut right = left.clone();
            r.process_power(0, &mut left);
            if (100..150).contains(&k) || k >= 202 {
                r.process_power(1, &mut right);
                assert_eq!(left, right, "{s:?}, block {k}");
            }
        }
    }
}

#[test]
fn open_amp_changes_do_not_click() {
    for sr in [44_100.0, 96_000.0] {
        let x = sine(sr, 220.0, -12.0, 1.0);
        let at = x.len() / 2 / BLOCK;
        for from in SOUNDS {
            for to in SOUNDS {
                let y = open(&mut rack(sr, from), &x, &[(at, to)]);
                assert_clean(&y);
                assert_no_click(&y, at * BLOCK, sr);
            }
        }
    }
}

/// Never one amp's preamp through the other's louder power amp.
#[test]
fn open_amp_change_has_no_volume_burst() {
    let forge = ForgeSettings {
        channel: 1,
        ch: ForgeSettings::default().ch.map(|c| ForgeChannelSettings {
            gain: 0.0,
            master: 10.0,
            ..c
        }),
        ..ForgeSettings::default()
    };
    let rampart = RampartSettings {
        lead_pre: 10.0,
        lead_post: 3.0,
        ..RampartSettings::default()
    };
    let x = sine(SR, 220.0, -12.0, 1.0);
    let at = 300;
    let [f, r] = [AmpModel::Forge, AmpModel::Rampart];
    for (from, to) in [(f, r), (r, f)] {
        let mut rack = AmpRack::new();
        rack.set(
            from,
            &forge,
            &rampart,
            &RegentSettings::default(),
            &SovereignSettings::default(),
        );
        rack.prepare(SR, 2048);
        let mut y = x.clone();
        for (k, b) in y.chunks_mut(BLOCK).enumerate() {
            rack.set(
                if k < at { from } else { to },
                &forge,
                &rampart,
                &RegentSettings::default(),
                &SovereignSettings::default(),
            );
            rack.process_preamp(b);
            rack.process_power(0, b);
        }
        let at = at * BLOCK;
        let steady = peak_db(&y[at - 4_800..at]).max(peak_db(&y[at + 9_600..]));
        let during = peak_db(&y[at..at + 2_400]);
        println!("{from:?}: {during} dB, steady {steady}");
        // The margin is the amp coming in from rest: 2 dB for a few ms.
        assert!(during < steady + 3.0, "{from:?}: {during}, steady {steady}");
    }
}

/// Back and forth faster than the crossfade: both halves of the amp end on
/// the one asked for.
#[test]
fn open_amp_survives_fast_changes() {
    let [forge, rampart] = [SOUNDS[2], SOUNDS[4]];
    let x = sine(SR, 110.0, -12.0, 1.5);
    let quick = [(300, rampart), (302, forge), (303, rampart), (305, forge)];
    let y = open(&mut rack(SR, forge), &x, &quick);
    assert_no_click(&y, 300 * BLOCK, SR);
    let still = open(&mut rack(SR, forge), &x, &[]);
    let tail = x.len() - 4_800;
    let rest = apart(&y[tail..], &still[tail..]);
    assert!(rest < -60.0, "{rest} dB away from FORGE");
}

#[test]
fn open_amp_is_block_invariant_and_allocates_nothing() {
    let x = pluck(SR, 82.4, -12.0, 40.0, 0.5);
    let play = |block: usize| {
        let mut r = rack(SR, SOUNDS[2]);
        let mut left = x.clone();
        let mut right = x.clone();
        run_no_alloc(|| {
            for (k, (l, r_)) in left
                .chunks_mut(8_192)
                .zip(right.chunks_mut(8_192))
                .enumerate()
            {
                choose(&mut r, SOUNDS[if k == 1 { 4 } else { 2 }]);
                for (l, r_) in l.chunks_mut(block).zip(r_.chunks_mut(block)) {
                    r.process_preamp(l);
                    r_.copy_from_slice(l);
                    r.process_power(0, l);
                    r.process_power(1, r_);
                }
            }
            r.reset();
        });
        (left, right)
    };
    let y = play(64);
    for block in [1, 17, 2048] {
        assert!(play(block) == y, "blocks of {block}");
    }
}
