//! The engine in a web page: a pedal made of blocks, FORGE and the cabinet.
//!
//! Two rigs hear the same guitar, one with the pedal being worked on, one with
//! the pedal it started from, so the page can go from one to the other at once
//! and at the same level.
//!
//! [`Bench`] is the whole of it; [`abi`] is what the page calls. Build with
//! `cargo build --release -p boreal-web --target wasm32-unknown-unknown`.

use boreal_blocks::{BlockPedal, Pedal};
use boreal_dsp::Mono;
use boreal_dsp::amp::{Forge, ForgeSettings};
use boreal_dsp::cab::Cab;
use boreal_dsp::chain::OUTPUT_TRIM_DB;
use boreal_dsp::util::{OnePole, Smoother, db_to_gain};

/// Largest block of `process`: what an audio worklet asks for.
pub const BLOCK: usize = 128;
const FADE_MS: f32 = 12.0;
const SETTLE: u32 = 4;
/// The two rigs are compared over about this long.
const LEVEL_MS: f32 = 800.0;
/// The original is moved by this much at most to match the other, dB.
const MATCH_DB: f32 = 24.0;

/// A page is not a mixing desk: it plays twice as loud as the plugin,
/// and rounds off the few peaks that go too high.
const LOUDER: f32 = 2.0;

fn limit(x: f32) -> f32 {
    const KNEE: f32 = 0.7;
    let over = x.abs() - KNEE;
    if over <= 0.0 {
        x
    } else {
        (KNEE + (1.0 - KNEE) * (over / (1.0 - KNEE)).tanh()).copysign(x)
    }
}

/// The pedal being worked on, and the one it started from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Edited = 0,
    Original = 1,
}

type Pair = [BlockPedal; 2];

struct Rig {
    pedal: Option<Pair>,
    /// The one it replaces, heard less and less while `swap` goes from 0 to 1,
    /// and the one that waits for the end of it.
    leaving: Option<Pair>,
    waiting: Option<Pair>,
    swap: Smoother,
    /// Blocks a new pedal still has to run unheard: a filter that starts in the
    /// middle of a note gives a thump.
    settle: u32,
    /// Alone, the pedal is in the clean sound's way: 0 off, 1 on.
    on: Smoother,
    amp: Forge,
    cab: Cab,
    out: [[f32; BLOCK]; 2],
    /// Out of the pedal, before the amp: what an oscilloscope on the pedal shows.
    pedal_out: [f32; BLOCK],
    /// Its loudness: the sound without its lows, squared, averaged.
    low: OnePole,
    power: f32,
}

impl Rig {
    fn new(sr: f32) -> Self {
        let mut on = Smoother::new(FADE_MS);
        on.prepare(sr);
        on.snap(1.0);
        let mut swap = Smoother::new(FADE_MS);
        swap.prepare(sr);
        swap.snap(1.0);
        let mut low = OnePole::default();
        low.set(180.0, sr);
        let mut rig = Self {
            pedal: None,
            leaving: None,
            waiting: None,
            swap,
            settle: 0,
            on,
            amp: Forge::new(),
            cab: Cab::new(),
            out: [[0.0; BLOCK]; 2],
            pedal_out: [0.0; BLOCK],
            low,
            power: 0.0,
        };
        rig.amp.prepare(sr, BLOCK);
        rig.cab.prepare(sr, BLOCK);
        rig
    }

    fn put(&mut self, pair: Pair) {
        if self.leaving.is_some() {
            self.waiting = Some(pair);
        } else {
            self.leaving = self.pedal.replace(pair);
            if self.leaving.is_some() {
                self.swap.snap(0.0);
                self.settle = SETTLE;
            }
        }
    }

    /// The pedal's sound in place of the clean one, on one side or both.
    fn play(&mut self, sides: &mut [&mut [f32]]) {
        let n = sides.first().map_or(0, |s| s.len());
        let (mut fade, mut swap) = ([0.0; BLOCK], [1.0; BLOCK]);
        fade[..n].iter_mut().for_each(|f| *f = self.on.next());
        if self.settle > 0 {
            self.settle -= 1;
            if self.settle == 0 {
                self.swap.set_target(1.0);
            }
        }
        swap[..n].iter_mut().for_each(|f| *f = self.swap.next());
        let Some(pair) = &mut self.pedal else { return };
        for (i, side) in sides.iter_mut().enumerate() {
            let (mut dry, mut old) = ([0.0; BLOCK], [0.0; BLOCK]);
            dry[..n].copy_from_slice(side);
            pair[i].process(side);
            if let Some(l) = &mut self.leaving {
                old[..n].copy_from_slice(&dry[..n]);
                l[i].process(&mut old[..n]);
                for ((w, o), f) in side.iter_mut().zip(&old).zip(&swap) {
                    *w = o + (*w - o) * f;
                }
            }
            for ((w, d), f) in side.iter_mut().zip(&dry).zip(&fade) {
                *w = d + (*w - d) * f;
            }
        }
        if swap[n - 1] >= 1.0
            && self.leaving.take().is_some()
            && let Some(next) = self.waiting.take()
        {
            self.put(next);
        }
    }

    fn process(&mut self, input: &[f32], after: bool, amp: bool, slow: f32) {
        if input.is_empty() {
            return;
        }
        let mut out = std::mem::replace(&mut self.out, [[0.0; BLOCK]; 2]);
        let n = input.len();
        let [l, r] = &mut out;
        let (l, r) = (&mut l[..n], &mut r[..n]);
        l.copy_from_slice(input);
        if !after {
            self.play(&mut [l]);
            self.pedal_out[..n].copy_from_slice(l);
        }
        if amp {
            self.amp.process(l);
            self.cab.process(l);
        }
        r.copy_from_slice(l);
        if after {
            self.play(&mut [l, r]);
            self.pedal_out[..n].copy_from_slice(l);
        }
        for (a, b) in l.iter().zip(r.iter()) {
            let x = self.low.highpass(0.5 * (a + b));
            self.power += slow * (x * x - self.power);
        }
        self.out = out;
    }
}

pub struct Bench {
    sr: f32,
    rigs: [Rig; 2],
    /// The pedal goes after the cabinet, in stereo.
    after: bool,
    amp: bool,
    /// 0 the edited rig, 1 the original.
    side: Smoother,
    level: Smoother,
    volume: Smoother,
    slow: f32,
    pub input: [f32; BLOCK],
    pub output: [[f32; BLOCK]; 2],
}

impl Bench {
    pub fn new(sr: f32) -> Self {
        let smoother = |ms, v| {
            let mut s = Smoother::new(ms);
            s.prepare(sr);
            s.snap(v);
            s
        };
        Self {
            sr,
            rigs: [Rig::new(sr), Rig::new(sr)],
            after: false,
            amp: true,
            side: smoother(FADE_MS, 0.0),
            level: smoother(120.0, 1.0),
            volume: smoother(20.0, 1.0),
            slow: 1.0 - (-1_000.0 / (LEVEL_MS * sr)).exp(),
            input: [0.0; BLOCK],
            output: [[0.0; BLOCK]; 2],
        }
    }

    /// Puts a pedal in a rig, its knobs at `knobs`. One that plays already
    /// fades out, so a circuit can change while it is heard.
    pub fn load(&mut self, side: Side, file: &str, knobs: &[f32]) -> Result<(), String> {
        let pedal = Pedal::parse(file).map_err(|e| e.to_string())?;
        let mut pair = [BlockPedal::new(&pedal), BlockPedal::right(&pedal)];
        for p in &mut pair {
            for (i, &v) in knobs.iter().enumerate() {
                p.set(i, v);
            }
            p.prepare(self.sr, BLOCK);
            // Its values are read as it runs: a moment of silence, and its
            // curves can be drawn.
            p.process(&mut [0.0; 32]);
        }
        self.rigs[side as usize].put(pair);
        Ok(())
    }

    pub fn knob(&mut self, side: Side, i: usize, v: f32) {
        let r = &mut self.rigs[side as usize];
        for p in r.pedal.iter_mut().chain(&mut r.waiting).flatten() {
            p.set(i, v);
        }
    }

    pub fn listen(&mut self, side: Side) {
        self.side.set_target(side as usize as f32);
    }

    pub fn pedal_on(&mut self, on: bool) {
        for r in &mut self.rigs {
            r.on.set_target(f32::from(on));
        }
    }

    pub fn set_after(&mut self, after: bool) {
        self.after = after;
    }

    pub fn set_amp(&mut self, on: bool, settings: &ForgeSettings) {
        self.amp = on;
        for r in &mut self.rigs {
            r.amp.set(settings);
        }
    }

    pub fn set_volume(&mut self, v: f32) {
        self.volume.set_target(v.clamp(0.0, 1.0));
    }

    pub fn edited(&mut self) -> Option<&mut BlockPedal> {
        self.rigs[0].pedal.as_mut().map(|p| &mut p[0])
    }

    /// The last pedal put in the edited rig, heard already or not: the one whose
    /// curves are drawn.
    pub fn newest(&mut self) -> Option<&BlockPedal> {
        let r = &self.rigs[0];
        r.waiting.as_ref().or(r.pedal.as_ref()).map(|p| &p[0])
    }

    /// The last samples out of a pedal, before the amp.
    pub fn pedal_out(&self, side: Side) -> &[f32; BLOCK] {
        &self.rigs[side as usize].pedal_out
    }

    /// `n` samples of `input` to `output`.
    pub fn process(&mut self, n: usize) {
        let n = n.min(BLOCK);
        for r in &mut self.rigs {
            r.process(&self.input[..n], self.after, self.amp, self.slow);
        }
        let [edited, original] = &self.rigs;
        if edited.power > 1e-9 && original.power > 1e-9 {
            let most = db_to_gain(MATCH_DB);
            let g = (edited.power / original.power).sqrt();
            self.level.set_target(g.clamp(1.0 / most, most));
        }
        let trim = LOUDER * db_to_gain(OUTPUT_TRIM_DB) * if self.amp { 1.0 } else { 2.0 };
        for i in 0..n {
            let (side, level) = (self.side.next(), self.level.next());
            let g = self.volume.next() * trim;
            for (o, (e, a)) in self
                .output
                .iter_mut()
                .zip(edited.out.iter().zip(&original.out))
            {
                o[i] = limit(g * (e[i] * (1.0 - side) + a[i] * side * level));
            }
        }
    }
}

/// What the page calls: numbers in, numbers out, one bench.
#[cfg(target_arch = "wasm32")]
pub mod abi;

#[cfg(test)]
mod tests {
    use super::*;

    const EMBER: &str = include_str!("../../../pedals/ember/pedal.json");

    fn rms(b: &mut Bench, seconds: f32) -> f32 {
        let (mut sum, mut n, mut t) = (0.0f64, 0, 0.0f32);
        for k in 0..(seconds * 48_000.0) as usize / BLOCK {
            for x in &mut b.input {
                *x = 0.2 * (t * std::f32::consts::TAU).sin();
                t = (t + 330.0 / 48_000.0).fract();
            }
            b.process(BLOCK);
            if k > 300 {
                sum += b.output[0].iter().map(|v| f64::from(v * v)).sum::<f64>();
                n += BLOCK;
            }
        }
        (10.0 * (sum / n as f64).log10()) as f32
    }

    #[test]
    fn the_original_is_heard_at_the_level_of_the_edited_pedal() {
        for amp in [false, true] {
            let mut b = Bench::new(48_000.0);
            b.set_amp(amp, &ForgeSettings::default());
            b.load(Side::Original, EMBER, &[5.0, 5.0, 5.0]).unwrap();
            b.load(Side::Edited, EMBER, &[9.0, 5.0, 1.0]).unwrap();
            rms(&mut b, 3.0);
            let edited = rms(&mut b, 2.0);
            b.listen(Side::Original);
            let original = rms(&mut b, 2.0);
            assert!((edited - original).abs() < 0.5, "{edited} / {original}");
        }
    }

    /// A curve drawn with the mouse loads the pedal again and again while it
    /// plays: no jump larger than those of the sound itself.
    #[test]
    fn a_circuit_changes_without_a_click() {
        let step = |change: bool| {
            let mut b = Bench::new(48_000.0);
            b.set_amp(false, &ForgeSettings::default());
            b.load(Side::Edited, EMBER, &[3.0, 5.0, 5.0]).unwrap();
            let (mut last, mut most, mut t) = (0.0f32, 0.0f32, 0.0f32);
            for k in 0..600 {
                for x in &mut b.input {
                    *x = 0.2 * (t * std::f32::consts::TAU).sin();
                    t = (t + 110.0 / 48_000.0).fract();
                }
                if change && k > 100 && k % 3 == 0 {
                    b.load(Side::Edited, EMBER, &[3.0, 5.0, 5.0]).unwrap();
                }
                b.process(BLOCK);
                for &v in &b.output[0] {
                    if k > 50 {
                        most = most.max((v - last).abs());
                    }
                    last = v;
                }
            }
            most
        };
        let (still, changing) = (step(false), step(true));
        assert!(changing < 1.5 * still, "{changing} / {still}");
    }

    /// A page that only draws curves never calls `process`.
    #[test]
    fn curves_are_those_of_the_last_pedal_without_playing() {
        let curve = |name| {
            format!(
                r#"{{"knobs":[],"sound":{{"version":1,"trims":[],"circuit":[{{"id":"c","block":"clip","curve":"{name}"}}]}}}}"#
            )
        };
        let mut b = Bench::new(48_000.0);
        for name in ["soft", "hard", "fold", "hard"] {
            b.load(Side::Edited, &curve(name), &[]).unwrap();
        }
        assert_eq!(b.newest().unwrap().transfer(0, 3.0), 1.0);
    }

    #[test]
    fn a_refused_pedal_leaves_the_one_that_plays() {
        let mut b = Bench::new(48_000.0);
        b.load(Side::Edited, EMBER, &[]).unwrap();
        assert!(b.load(Side::Edited, "{}", &[]).is_err());
        assert!(b.edited().is_some());
    }
}
