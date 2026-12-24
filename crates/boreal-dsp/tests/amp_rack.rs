//! The amp slot: choosing an amp costs nothing and never clicks.

use boreal_dsp::Mono;
use boreal_dsp::amp::{
    AmpModel, AmpRack, Forge, ForgeSettings, Rampart, RampartSettings, Regent, RegentSettings,
    Sovereign, SovereignSettings,
};
use boreal_dsp::testkit::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const SR: f32 = 48_000.0;
const BLOCK: usize = 64;

fn choose(r: &mut AmpRack, model: AmpModel) {
    r.set(
        model,
        &ForgeSettings::default(),
        &RampartSettings::default(),
        &RegentSettings::default(),
        &SovereignSettings::default(),
    );
}

fn rack(sr: f32, model: AmpModel) -> AmpRack {
    let mut r = AmpRack::new();
    choose(&mut r, model);
    r.prepare(sr, 2048);
    r
}

/// Runs `x` in blocks, choosing `models[k].1` at block `models[k].0`.
fn run(r: &mut AmpRack, x: &[f32], models: &[(usize, AmpModel)]) -> Vec<f32> {
    let mut y = x.to_vec();
    for (k, block) in y.chunks_mut(BLOCK).enumerate() {
        if let Some((_, m)) = models.iter().find(|(at, _)| *at == k) {
            choose(r, *m);
        }
        r.process(block);
    }
    y
}

#[test]
fn rack_plays_exactly_the_amp_alone() {
    let x = pluck(SR, 82.4, -12.0, 40.0, 1.0);
    let mut forge = Forge::new();
    forge.prepare(SR, 2048);
    let mut rampart = Rampart::new();
    rampart.prepare(SR, 2048);
    let mut regent = Regent::new();
    regent.prepare(SR, 2048);
    let mut sovereign = Sovereign::new();
    sovereign.prepare(SR, 2048);
    let alone: [(AmpModel, &mut dyn Mono); 4] = [
        (AmpModel::Forge, &mut forge),
        (AmpModel::Rampart, &mut rampart),
        (AmpModel::Regent, &mut regent),
        (AmpModel::Sovereign, &mut sovereign),
    ];
    for (model, amp) in alone {
        let mut want = x.clone();
        want.chunks_mut(BLOCK).for_each(|b| amp.process(b));
        let mut r = rack(SR, model);
        assert_eq!(r.latency(), amp.latency());
        assert_eq!(run(&mut r, &x, &[]), want, "{model:?}");
    }
}

#[test]
fn rack_change_does_not_click() {
    for sr in [44_100.0, 48_000.0, 96_000.0] {
        let x = sine(sr, 110.0, -12.0, 1.0);
        for (from, to) in [
            (AmpModel::Forge, AmpModel::Rampart),
            (AmpModel::Rampart, AmpModel::Forge),
            (AmpModel::Rampart, AmpModel::Regent),
            (AmpModel::Regent, AmpModel::Sovereign),
            (AmpModel::Sovereign, AmpModel::Forge),
        ] {
            let at = x.len() / 2 / BLOCK;
            let y = run(&mut rack(sr, from), &x, &[(at, to)]);
            assert_no_click(&y, at * BLOCK, sr);
        }
    }
}

/// Clicking back and forth faster than the crossfade: no click, and the last
/// amp asked for is the one left playing.
#[test]
fn rack_survives_fast_changes() {
    use AmpModel::{Forge, Rampart};
    let x = sine(SR, 110.0, -12.0, 1.5);
    let quick = [(300, Rampart), (302, Forge), (303, Rampart), (305, Forge)];
    let y = run(&mut rack(SR, Forge), &x, &quick);
    assert_no_click(&y, 300 * BLOCK, SR);
    let still = run(&mut rack(SR, Forge), &x, &[]);
    let tail = x.len() - 4800;
    let rest: Vec<f32> = y[tail..]
        .iter()
        .zip(&still[tail..])
        .map(|(a, b)| a - b)
        .collect();
    let rest = rms_db(&rest) - rms_db(&still[tail..]);
    assert!(rest < -60.0, "{rest} dB away from FORGE");
}

#[test]
fn rack_change_is_block_invariant_and_allocates_nothing() {
    let x = pluck(SR, 82.4, -12.0, 40.0, 0.5);
    let play = |block: usize| {
        let mut r = rack(SR, AmpModel::Forge);
        let mut y = x.clone();
        let (a, b) = y.split_at_mut(8192);
        run_no_alloc(|| {
            a.chunks_mut(block).for_each(|c| r.process(c));
            choose(&mut r, AmpModel::Rampart);
            b.chunks_mut(block).for_each(|c| r.process(c));
        });
        y
    };
    let y = play(64);
    for block in [1, 17, 2048] {
        assert_eq!(play(block), y, "blocks of {block}");
    }
}

#[test]
fn rack_reset_ends_the_crossfade() {
    let x = pluck(SR, 82.4, -12.0, 40.0, 0.3);
    let mut r = rack(SR, AmpModel::Forge);
    run(&mut r, &x, &[(20, AmpModel::Rampart)]);
    choose(&mut r, AmpModel::Forge);
    r.reset();
    let again = run(&mut r, &x, &[]);
    assert_eq!(again, run(&mut rack(SR, AmpModel::Forge), &x, &[]));
}
