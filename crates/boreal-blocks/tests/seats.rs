//! Pedals made of blocks in the seats of the chain.

use assert_no_alloc::{AllocDisabler, assert_no_alloc, violation_count};
use boreal_blocks::{BlockPair, Pedal as File};
use boreal_dsp::board::{BoardOrder, Pedal};
use boreal_dsp::chain::{Chain, ChainSettings};
use boreal_dsp::guest::{Door, GUESTS};
use std::sync::Arc;

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

const N: usize = 128;

fn gain(db: f32) -> File {
    let sound = format!(
        r#"{{"knobs":[{{"id":"g","label":"G","default":5}}],
            "sound":{{"version":1,"trims":[],"circuit":[{{"id":"a","block":"gain","db":{db}}}]}}}}"#
    );
    File::parse(&sound).unwrap()
}

fn burr() -> File {
    File::parse(include_str!("../../../pedals/burr/pedal.json")).unwrap()
}

fn settings(before: &[Pedal], after: &[Pedal]) -> ChainSettings {
    let mut s = ChainSettings {
        board: BoardOrder::new(before, after),
        ..ChainSettings::default()
    };
    s.cab.on = false;
    s
}

struct Rig {
    chain: Chain,
    t: usize,
}

impl Rig {
    fn new(door: &Arc<Door>, s: &ChainSettings) -> Self {
        let mut chain = Chain::with_door(door.clone());
        chain.set(s);
        chain.prepare(48_000.0, N);
        Self { chain, t: 0 }
    }

    /// `blocks` of a quiet note, both sides.
    fn play(&mut self, s: &ChainSettings, blocks: usize) -> (Vec<f32>, Vec<f32>) {
        let (mut left, mut right) = (vec![0.0; N * blocks], vec![0.0; N * blocks]);
        for (l, r) in left.chunks_mut(N).zip(right.chunks_mut(N)) {
            let input: [f32; N] = std::array::from_fn(|i| {
                0.02 * (std::f32::consts::TAU * 196.0 * (self.t + i) as f32 / 48_000.0).sin()
            });
            self.t += N;
            assert_no_alloc(|| {
                self.chain.set(s);
                self.chain.process(&input, l, r);
            });
        }
        assert_eq!(violation_count(), 0, "the audio thread allocated");
        (left, right)
    }
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
}

/// An empty seat lets the sound through; the pedal that takes it is heard,
/// on both sides after the amp.
#[test]
fn a_guest_is_heard_once_seated() {
    let empty = settings(&[], &[]);
    let dry = Rig::new(&Arc::default(), &empty).play(&empty, 60).0;
    for s in [
        settings(&[Pedal::Guest(3)], &[]),
        settings(&[], &[Pedal::Guest(3)]),
    ] {
        let mut s = s;
        s.fx_loop = false;
        let door = Arc::new(Door::default());
        let mut rig = Rig::new(&door, &s);
        assert_eq!(rig.play(&s, 60).0, dry);
        door.send(3, Box::new(BlockPair::new(&gain(-80.0))));
        rig.play(&s, 60);
        let (l, r) = rig.play(&s, 20);
        assert!(rms(&l) < 0.05 * rms(&dry), "{} {}", rms(&l), rms(&dry));
        assert_eq!(l, r);
        s.guests[3].on = false;
        rig.play(&s, 60);
        assert!(rms(&rig.play(&s, 20).0) > 0.8 * rms(&dry), "bypassed");
    }
}

/// A pedal changed over and over while it plays: no allocation, and no step
/// larger than the change of level explains.
#[test]
fn a_change_does_not_click() {
    let door = Arc::new(Door::default());
    let mut s = settings(&[], &[Pedal::Guest(0)]);
    s.fx_loop = false;
    door.send(0, Box::new(BlockPair::new(&gain(0.0))));
    let mut rig = Rig::new(&door, &s);
    rig.play(&s, 100);
    let step = |x: &[f32]| x.windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()));
    let still = step(&rig.play(&s, 40).0);
    let mut moving = Vec::new();
    for k in 0..40 {
        let db = if k % 2 == 0 { -1.0 } else { 0.0 };
        door.send(0, Box::new(BlockPair::new(&gain(db))));
        moving.extend(rig.play(&s, 1 + k % 7).0);
    }
    assert!(step(&moving) < 1.1 * still, "{} {still}", step(&moving));
}

/// The door is used from another thread while the chain plays.
#[test]
fn the_door_is_open_while_it_plays() {
    let door = Arc::new(Door::default());
    let seats: Vec<Pedal> = (0..GUESTS as u8).map(Pedal::Guest).collect();
    let s = settings(&seats[..4], &seats[4..]);
    let mut rig = Rig::new(&door, &s);
    let sender = {
        let door = door.clone();
        std::thread::spawn(move || {
            for k in 0..200 {
                door.send(k % GUESTS, Box::new(BlockPair::new(&burr())));
            }
            door.send(GUESTS, Box::new(BlockPair::new(&burr())));
        })
    };
    while !sender.is_finished() {
        let (l, _) = rig.play(&s, 4);
        assert!(l.iter().all(|x| x.is_finite()));
    }
    sender.join().unwrap();
}

/// The rate changes with pedals seated and one at the door: they follow it,
/// and the latency says what the ones on the board add.
#[test]
fn guests_follow_the_host() {
    let door = Arc::new(Door::default());
    let s = settings(&[Pedal::Guest(0)], &[]);
    let mut rig = Rig::new(&door, &s);
    let own = rig.chain.latency();
    door.send(0, Box::new(BlockPair::new(&burr())));
    door.send(1, Box::new(BlockPair::new(&burr())));
    rig.chain.prepare(48_000.0, N);
    assert_eq!(rig.chain.latency(), own + 4, "not the one off the board");
    rig.chain.prepare(96_000.0, N);
    let (l, _) = rig.play(&s, 40);
    assert!(rms(&l) > 1e-4);
}
