//! Plays a [`Pedal`].
//!
//! ```text
//! input -> blocks above the first clip -> [ up 4x -> first to last clip -> down ] -> blocks below -> output
//! ```
//!
//! Everything between the first and the last block that makes new frequencies
//! runs at 4 times the rate, in one go: a pedal with four clipping stages has
//! the same latency as a pedal with one. What goes around that part is delayed
//! as much, so the sides of a mix stay in line.
//!
//! Knobs and control signals are read every [`TICK`] samples and ramp in
//! between. Ticks are counted from the last reset, not from the host's blocks:
//! the sound does not depend on the block size.

use crate::curve::Last;
use crate::format::{Base, Kind, Node, Pedal, Shape, Source, Value, Wave};
use crate::pitch::Shifter;
use crate::reverb::Reverb;
use boreal_dsp::Mono;
use boreal_dsp::modulation::Line;
use boreal_dsp::oversample::Oversampler;
use boreal_dsp::util::{Biquad, BiquadKind, OnePole, db_to_gain};
use std::f32::consts::{PI, TAU};

/// Samples between two readings of the knobs.
pub const TICK: usize = 16;
/// Largest output, linear: what a wrong circuit can do to the ears.
pub const MAX_OUT: f32 = 4.0;
const FACTOR: usize = 4;
const HI: usize = TICK * FACTOR;
/// Ramp of the knobs, and of those that move a delay time (a faster one is
/// heard as a jump of pitch).
const SMOOTH_MS: f32 = 20.0;
const SLOW_MS: f32 = 120.0;
/// What an uneven clip loses below this is its shift, not the guitar.
const SHIFT_HZ: f32 = 8.0;
/// Fed to the recursive parts so their states never decay into denormals.
pub(crate) const ANTI_DENORMAL: f32 = 1e-20;

type Buf = [f32; HI];

/// A number and its way to the next tick.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Ramp {
    at: f32,
    step: f32,
}

impl Ramp {
    /// From where it is to `to`, `n` samples from now.
    pub fn to(&mut self, to: f32, n: usize, jump: bool) {
        if jump {
            self.at = to;
        }
        self.step = if self.at == to {
            0.0
        } else {
            (to - self.at) / n as f32
        };
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        let v = self.at;
        self.at += self.step;
        v
    }
}

/// A knob on its way to where it was put.
#[derive(Clone, Copy, Debug, Default)]
struct Glide {
    at: f32,
    target: f32,
    step: f32,
    left: u32,
}

impl Glide {
    fn set(&mut self, v: f32, ticks: u32) {
        if v != self.target {
            self.target = v;
            self.left = ticks;
            self.step = (v - self.at) / ticks as f32;
        }
    }

    fn jump(&mut self) {
        self.at = self.target;
        self.left = 0;
    }

    fn tick(&mut self) {
        if self.left > 0 {
            self.left -= 1;
            self.at = if self.left == 0 {
                self.target
            } else {
                self.at + self.step
            };
        }
    }
}

#[derive(Clone, Debug)]
enum State {
    Gain(Ramp),
    Biquad(Biquad),
    OnePole(OnePole),
    Clip {
        /// The last sample; the last two, for `high`.
        x1: (f32, f64),
        last: Option<Last>,
        bias: Ramp,
        headroom: Ramp,
        /// An uneven clip shifts the wave off zero: what the capacitor after
        /// a real stage takes out, and how much of it is taken.
        shift: OnePole,
        uneven: bool,
        block: Ramp,
    },
    Mix(Vec<Ramp>),
    Delay {
        line: Line,
        damp: OnePole,
        samples: Ramp,
        feedback: Ramp,
    },
    Phaser {
        stages: Vec<f32>,
        last: f32,
        coef: Ramp,
        feedback: Ramp,
    },
    Octave {
        low: [OnePole; 2],
        armed: bool,
        sign: f32,
        peak: f32,
        /// Rounds the corner where the wave turns over, for `high`: the
        /// sample before, the two that wait, and what is due to the next.
        round: Option<Round>,
    },
    Reverb(Box<Reverb>),
    Pitch(Box<Shifter>),
    Envelope {
        level: f32,
        attack: f32,
        release: f32,
        out: f32,
    },
    Lfo {
        phase: f32,
        out: f32,
    },
}

/// Where a block reads: which buffer of the pool.
#[derive(Clone, Copy, Debug)]
struct Tap(usize);

struct Compiled {
    node: Node,
    /// Its sound is oversampled.
    hi: bool,
    /// It comes down to the plain rate for its own work, then goes back up:
    /// it adds no frequency that would fold, and is late anyway.
    aside: Option<Box<[Oversampler; 2]>>,
    taps: Vec<Tap>,
    state: State,
    /// Its values at the last tick, to know what moved.
    seen: Vec<f32>,
    peak: f32,
}

/// A sound carried across the edge of the oversampled part.
enum Bridge {
    Up(Oversampler),
    Down(Oversampler),
    /// Around it: delayed by its latency.
    Late {
        line: Vec<f32>,
        pos: usize,
    },
}

struct Crossing {
    from: Tap,
    to: Tap,
    bridge: Bridge,
}

/// Plays one side of a pedal. Implements [`Mono`]; for stereo, one for each
/// side, the second made with [`BlockPedal::right`].
pub struct BlockPedal {
    nodes: Vec<Compiled>,
    span: Option<(usize, usize)>,
    /// Buffer 0 is the input, then one per block, then one per crossing.
    pool: Vec<Buf>,
    /// Taken before the first oversampled block, and after the last.
    enter: Vec<Crossing>,
    leave: Vec<Crossing>,
    out: Tap,
    knobs: Vec<Glide>,
    slow: Vec<Glide>,
    controls: Vec<f32>,
    side: f32,
    sr: f32,
    /// Samples since the last tick; `TICK` when one is due.
    phase: usize,
    fresh: bool,
    latency: usize,
}

impl BlockPedal {
    pub fn new(pedal: &Pedal) -> Self {
        Self::build(pedal, 0.0)
    }

    /// The right side: its LFOs are ahead by their `spread`.
    pub fn right(pedal: &Pedal) -> Self {
        Self::build(pedal, 1.0)
    }

    fn build(pedal: &Pedal, side: f32) -> Self {
        let span = pedal.oversampled();
        let mut p = Builder {
            span,
            pool: 1 + pedal.circuit.len(),
            enter: Vec::new(),
            leave: Vec::new(),
        };
        let nodes = pedal
            .circuit
            .iter()
            .enumerate()
            .map(|(i, node)| Compiled {
                hi: place(span, i) == Place::In,
                aside: (place(span, i) == Place::In && node.kind.works_aside())
                    .then(|| Box::new([(); 2].map(|()| Oversampler::new(FACTOR)))),
                taps: node
                    .inputs
                    .iter()
                    .map(|&s| p.tap(s, place(span, i)))
                    .collect(),
                state: State::new(node, side > 0.0),
                seen: vec![f32::NAN; node.values.len()],
                node: node.clone(),
                peak: 0.0,
            })
            .collect();
        let out = p.tap(Source::Node(pedal.output), Place::After);
        let controls = pedal.knobs.iter().chain(&pedal.trims).map(|c| c.default);
        let knobs: Vec<Glide> = controls
            .map(|v| Glide {
                at: v,
                target: v,
                ..Glide::default()
            })
            .collect();
        let mut this = Self {
            nodes,
            span,
            pool: vec![[0.0; HI]; p.pool],
            enter: p.enter,
            leave: p.leave,
            out,
            slow: knobs.clone(),
            knobs,
            controls: vec![0.0; pedal.circuit.len()],
            side,
            sr: 48_000.0,
            phase: TICK,
            fresh: true,
            latency: 0,
        };
        this.prepare(48_000.0, 0);
        this
    }

    /// Knob or trim `i` (the trims come after the knobs), 0 to 10.
    pub fn set(&mut self, i: usize, v: f32) {
        let v = if v.is_finite() {
            v.clamp(0.0, 10.0)
        } else {
            return;
        };
        let ticks = |ms: f32| (ms * 0.001 * self.sr / TICK as f32).round().max(1.0) as u32;
        if let (Some(k), Some(s)) = (self.knobs.get_mut(i), self.slow.get_mut(i)) {
            k.set(v, ticks(SMOOTH_MS));
            s.set(v, ticks(SLOW_MS));
        }
    }

    /// Highest level out of block `i` since the last call, linear.
    pub fn take_peak(&mut self, i: usize) -> f32 {
        self.nodes
            .get_mut(i)
            .map_or(0.0, |n| std::mem::take(&mut n.peak))
    }

    /// What `filter` `i` does to a frequency now, dB; 0 for another block.
    pub fn response_db(&self, i: usize, hz: f32) -> f32 {
        let Some(n) = self.nodes.get(i) else {
            return 0.0;
        };
        let rate = if n.hi {
            self.sr * FACTOR as f32
        } else {
            self.sr
        };
        match (&n.state, &n.node.kind) {
            (State::Biquad(b), _) => b.response_db(rate, hz),
            (State::OnePole(_), Kind::Filter { shape, .. }) => {
                let warp = |f: f32| (PI * f.min(0.45 * rate) / rate).tan();
                let r = warp(hz) / warp(n.seen[0]);
                let r = if *shape == Shape::HighPass {
                    1.0 / r
                } else {
                    r
                };
                -10.0 * (1.0 + r * r).log10()
            }
            _ => 0.0,
        }
    }

    /// What `clip` `i` gives for an input `x` now; `x` for another block.
    pub fn transfer(&self, i: usize, x: f32) -> f32 {
        match self.nodes.get(i).map(|n| (&n.state, &n.node.kind)) {
            Some((State::Clip { bias, headroom, .. }, Kind::Clip(c, _))) => {
                headroom.at * (c.value(x / headroom.at + bias.at) - c.value(bias.at))
            }
            _ => x,
        }
    }

    fn base(&self, b: Base, slow: bool) -> f32 {
        match b {
            Base::Fixed(v) => v,
            Base::Knob {
                knob,
                from,
                to,
                taper,
            } => {
                let bank = if slow { &self.slow } else { &self.knobs };
                taper.at(from, to, bank[knob].at / 10.0)
            }
        }
    }

    fn value(&self, v: &Value, node: &Node, i: usize) -> f32 {
        let spec = node.param(i);
        let slow = match node.kind {
            Kind::Delay => i == 0,
            Kind::Reverb => i == 1,
            _ => false,
        };
        let base = self.base(v.base, slow);
        let v = match v.modulation {
            None => base,
            Some(m) => {
                let by = self.controls[m.by] * self.base(m.amount, slow);
                if spec.unit == "Hz" {
                    base * by.exp2()
                } else {
                    base + by
                }
            }
        };
        v.clamp(spec.min, spec.max)
    }

    /// Reads the knobs and the control signals.
    fn tick(&mut self) {
        let jump = std::mem::take(&mut self.fresh);
        for g in self.knobs.iter_mut().chain(&mut self.slow) {
            if jump {
                g.jump();
            } else {
                g.tick();
            }
        }
        for i in 0..self.nodes.len() {
            // Taken out, so that `value` can read the rest.
            let mut seen = std::mem::take(&mut self.nodes[i].seen);
            let mut moved = jump;
            {
                let node = &self.nodes[i].node;
                for (k, (v, s)) in node.values.iter().zip(&mut seen).enumerate() {
                    let now = self.value(v, node, k);
                    moved |= now != *s;
                    *s = now;
                }
            }
            let c = &mut self.nodes[i];
            c.seen = seen;
            let fast = c.hi && c.aside.is_none();
            let rate = if fast {
                self.sr * FACTOR as f32
            } else {
                self.sr
            };
            let n = if fast { HI } else { TICK };
            self.controls[i] = c
                .state
                .update(&c.node, &c.seen, moved, jump, n, rate, self.side);
        }
    }

    /// Up to [`TICK`] samples, all between two ticks.
    fn run(&mut self, buf: &mut [f32]) {
        let n = buf.len();
        for (p, x) in self.pool[0].iter_mut().zip(buf.iter()) {
            *p = x.clamp(-MAX_IN, MAX_IN) + ANTI_DENORMAL;
        }
        for i in 0..self.nodes.len() {
            if self.span.is_some_and(|(first, _)| i == first) {
                cross(&mut self.enter, &mut self.pool, n);
            }
            let c = &mut self.nodes[i];
            let len = if c.hi { n * FACTOR } else { n };
            let Compiled {
                node,
                taps,
                state,
                aside,
                peak,
                ..
            } = c;
            // Not the LFOs, which hear nothing.
            if let Some(first) = taps.first() {
                let mut x = self.pool[first.0];
                if let Some(os) = aside {
                    let mut low = [0.0; TICK];
                    os[0].downsample(&mut x[..len], &mut low[..n]);
                    state.process(&node.kind, &mut low[..n], &self.pool, &taps[1..]);
                    os[1].upsample(&low[..n], &mut x[..len]);
                } else {
                    state.process(&node.kind, &mut x[..len], &self.pool, &taps[1..]);
                }
                if !node.spec.control {
                    *peak = x[..len].iter().fold(*peak, |m, v| m.max(v.abs()));
                    self.pool[1 + i] = x;
                }
            }
            if self.span.is_some_and(|(_, last)| i == last) {
                cross(&mut self.leave, &mut self.pool, n);
            }
        }
        for (x, y) in buf.iter_mut().zip(&self.pool[self.out.0]) {
            *x = if y.abs() < 1e-18 { 0.0 } else { *y };
        }
    }
}

/// Largest input, linear: +12 dBFS.
const MAX_IN: f32 = 4.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Before,
    In,
    After,
}

fn place(span: Option<(usize, usize)>, i: usize) -> Place {
    match span {
        Some((_, last)) if i > last => Place::After,
        Some((first, _)) if i >= first => Place::In,
        _ => Place::Before,
    }
}

struct Builder {
    span: Option<(usize, usize)>,
    pool: usize,
    enter: Vec<Crossing>,
    leave: Vec<Crossing>,
}

impl Builder {
    /// The buffer where a block at `to` finds `source`.
    fn tap(&mut self, source: Source, to: Place) -> Tap {
        let (from, at) = match source {
            Source::Input => (Tap(0), Place::Before),
            Source::Node(i) => (Tap(1 + i), place(self.span, i)),
        };
        // Without an oversampled part, everything is in line.
        if at == to || self.span.is_none() {
            return from;
        }
        let entering = to == Place::In;
        let list = if entering {
            &mut self.enter
        } else {
            &mut self.leave
        };
        if let Some(c) = list.iter().find(|c| c.from.0 == from.0) {
            return c.to;
        }
        let tap = Tap(self.pool);
        self.pool += 1;
        list.push(Crossing {
            from,
            to: tap,
            bridge: match at {
                _ if entering => Bridge::Up(Oversampler::new(FACTOR)),
                Place::In => Bridge::Down(Oversampler::new(FACTOR)),
                _ => Bridge::Late {
                    line: Vec::new(),
                    pos: 0,
                },
            },
        });
        tap
    }
}

fn cross(list: &mut [Crossing], pool: &mut [Buf], n: usize) {
    for c in list {
        let mut x = pool[c.from.0];
        match &mut c.bridge {
            Bridge::Up(os) => {
                let mut hi = [0.0; HI];
                os.upsample(&x[..n], &mut hi[..n * FACTOR]);
                pool[c.to.0] = hi;
            }
            Bridge::Down(os) => os.downsample(&mut x[..n * FACTOR], &mut pool[c.to.0][..n]),
            Bridge::Late { line, pos } => {
                if !line.is_empty() {
                    for v in &mut x[..n] {
                        std::mem::swap(v, &mut line[*pos]);
                        *pos = (*pos + 1) % line.len();
                    }
                }
                pool[c.to.0] = x;
            }
        }
    }
}

/// Of a one-pole that follows a level, for a time constant of `ms`.
fn follow(ms: f32, rate: f32) -> f32 {
    1.0 - (-1.0 / (ms * 0.001 * rate)).exp()
}

/// What a band-limited corner adds to a sharp one that turns by 1, `t` samples
/// after it (cubic B-spline, integrated twice).
#[inline]
fn corner(t: f32) -> f32 {
    let u = t.abs();
    ((2.0 - u).max(0.0).powi(5) - 4.0 * (1.0 - u).max(0.0).powi(5)) / 120.0
}

/// The octave turns its wave over at zero, which leaves a corner between two
/// samples; drawn sharp, it folds. Two samples late, it is drawn round.
#[derive(Clone, Copy, Debug, Default)]
struct Round {
    last: f32,
    held: [f32; 2],
    due: f32,
}

impl Round {
    #[inline]
    fn next(&mut self, y: f32, sign: f32, turned: bool) -> f32 {
        let mut add = [0.0; 4];
        if turned {
            let slope = y - self.last;
            let since = y / slope.max(1e-12);
            for (i, a) in add.iter_mut().enumerate() {
                *a = 2.0 * sign * slope * corner(since + i as f32 - 2.0);
            }
        }
        self.last = y;
        let out = self.held[0] + add[0];
        self.held = [self.held[1] + add[1], y * sign + self.due + add[2]];
        self.due = add[3];
        out
    }
}

impl State {
    fn new(node: &Node, right: bool) -> Self {
        let r = Ramp::default();
        match &node.kind {
            Kind::Gain => Self::Gain(r),
            Kind::Filter { gentle: true, .. } => Self::OnePole(OnePole::default()),
            Kind::Filter { .. } => Self::Biquad(Biquad::default()),
            Kind::Clip(c, high) => Self::Clip {
                x1: c.rest(),
                last: high.then(|| c.still()),
                bias: r,
                headroom: r,
                shift: OnePole::default(),
                uneven: c.uneven(),
                block: r,
            },
            Kind::Mix => Self::Mix(vec![r; node.inputs.len()]),
            Kind::Blend => Self::Mix(vec![r; 2]),
            Kind::Delay => Self::Delay {
                line: Line::default(),
                damp: OnePole::default(),
                samples: r,
                feedback: r,
            },
            Kind::Phaser { stages } => Self::Phaser {
                stages: vec![0.0; *stages],
                last: 0.0,
                coef: r,
                feedback: r,
            },
            Kind::Octave { high } => Self::Octave {
                low: Default::default(),
                armed: false,
                sign: 1.0,
                peak: 0.0,
                round: high.then(Round::default),
            },
            Kind::Reverb => Self::Reverb(Box::new(Reverb::new(right))),
            Kind::Pitch => Self::Pitch(Box::default()),
            Kind::Envelope => Self::Envelope {
                level: 0.0,
                attack: 1.0,
                release: 1.0,
                out: 0.0,
            },
            Kind::Lfo(_) => Self::Lfo {
                phase: 0.0,
                out: 0.0,
            },
        }
    }

    /// Allocates what depends on the rate.
    fn prepare(&mut self, node: &Node, rate: f32) {
        if let Self::Delay { line, .. } = self {
            let spec = node.param(0);
            let most = node.values[0].highest().min(spec.max);
            line.prepare(most * 0.001 * rate + 2.0);
        }
        match self {
            Self::Reverb(r) => r.prepare(rate),
            Self::Pitch(p) => p.prepare(rate),
            _ => {}
        }
    }

    fn reset(&mut self, kind: &Kind) {
        match self {
            Self::Gain(_) | Self::Mix(_) => {}
            Self::Biquad(b) => b.reset(),
            Self::OnePole(f) => f.reset(),
            Self::Clip {
                x1, last, shift, ..
            } => {
                if let Kind::Clip(curve, _) = kind {
                    *x1 = curve.rest();
                    *last = last.map(|_| curve.still());
                }
                shift.reset();
            }
            Self::Delay { line, damp, .. } => {
                line.reset();
                damp.reset();
            }
            Self::Phaser { stages, last, .. } => {
                stages.fill(0.0);
                *last = 0.0;
            }
            Self::Octave {
                low,
                armed,
                sign,
                peak,
                round,
            } => {
                *round = round.map(|_| Round::default());
                low.iter_mut().for_each(OnePole::reset);
                (*armed, *sign, *peak) = (false, 1.0, 0.0);
            }
            Self::Envelope { level, out, .. } => (*level, *out) = (0.0, 0.0),
            Self::Lfo { phase, .. } => *phase = 0.0,
            Self::Reverb(r) => r.reset(),
            Self::Pitch(p) => p.reset(),
        }
    }

    /// One tick: heads for the values `v`, `n` samples from now. Returns the
    /// control signal, for the blocks that give one.
    #[allow(clippy::too_many_arguments)] // one caller, all of it what a tick is
    fn update(
        &mut self,
        node: &Node,
        v: &[f32],
        moved: bool,
        jump: bool,
        n: usize,
        rate: f32,
        side: f32,
    ) -> f32 {
        match self {
            Self::Gain(g) => {
                if moved || g.step != 0.0 {
                    g.to(db_to_gain(v[0]), n, jump);
                }
            }
            Self::Biquad(b) => {
                if moved && let Kind::Filter { shape, .. } = node.kind {
                    let kind = match shape {
                        Shape::LowPass => BiquadKind::LowPass,
                        Shape::HighPass => BiquadKind::HighPass,
                        Shape::BandPass => BiquadKind::BandPass,
                        Shape::Notch => BiquadKind::Notch,
                        Shape::Peak => BiquadKind::Peak,
                        Shape::LowShelf => BiquadKind::LowShelf,
                        Shape::HighShelf => BiquadKind::HighShelf,
                    };
                    b.set(kind, rate, v[0].min(0.45 * rate), v[1], v[2]);
                }
            }
            Self::OnePole(f) => {
                if moved {
                    f.set(v[0], rate);
                }
            }
            Self::Clip {
                bias,
                headroom,
                shift,
                uneven,
                block,
                ..
            } => {
                bias.to(v[0], n, jump);
                headroom.to(v[1], n, jump);
                // An even clip is left alone, to the last bit.
                let share = if *uneven {
                    1.0
                } else {
                    (20.0 * v[0].abs()).min(1.0)
                };
                block.to(share, n, jump);
                shift.set(SHIFT_HZ, rate);
            }
            Self::Mix(levels) => {
                if matches!(node.kind, Kind::Blend) {
                    // Equal powers: the level holds from one end to the other.
                    let (s, c) = (v[0] * PI / 2.0).sin_cos();
                    levels[0].to(c, n, jump);
                    levels[1].to(s, n, jump);
                } else {
                    for (l, &v) in levels.iter_mut().zip(v) {
                        l.to(v, n, jump);
                    }
                }
            }
            Self::Delay {
                damp,
                samples,
                feedback,
                ..
            } => {
                samples.to(v[0] * 0.001 * rate, n, jump);
                feedback.to(v[1], n, jump);
                if moved {
                    damp.set(v[2], rate);
                }
            }
            Self::Phaser { coef, feedback, .. } => {
                let g = (PI * v[0].min(0.45 * rate) / rate).tan();
                coef.to(g / (1.0 + g), n, jump);
                feedback.to(v[1], n, jump);
            }
            Self::Reverb(r) => r.update(v, moved, jump, n, rate),
            Self::Pitch(p) => p.update(v[0], moved, jump, n),
            Self::Octave { low, .. } => {
                if moved {
                    low.iter_mut().for_each(|f| f.set(v[0], rate));
                }
            }
            Self::Envelope {
                level,
                attack,
                release,
                out,
            } => {
                if moved {
                    *attack = follow(v[2], rate);
                    *release = follow(v[3], rate);
                }
                let db = 20.0 * level.max(1e-6).log10();
                *out = ((db - v[0]) / v[1]).clamp(0.0, 1.0);
                return *out;
            }
            Self::Lfo { phase, out } => {
                if !jump {
                    *phase += v[0] * n as f32 / rate;
                    *phase -= phase.floor();
                }
                let at = (*phase + side * v[1]).fract();
                *out = match node.kind {
                    Kind::Lfo(Wave::Triangle) => 1.0 - 4.0 * ((at + 0.25).fract() - 0.5).abs(),
                    // Rounded, so that it does not click.
                    Kind::Lfo(Wave::Square) => (6.0 * (TAU * at).sin()).tanh(),
                    _ => (TAU * at).sin(),
                };
                return *out;
            }
        }
        0.0
    }

    fn process(&mut self, kind: &Kind, x: &mut [f32], pool: &[Buf], others: &[Tap]) {
        match self {
            Self::Gain(g) => x.iter_mut().for_each(|v| *v *= g.next()),
            Self::Biquad(b) => x.iter_mut().for_each(|v| *v = b.tick(*v + ANTI_DENORMAL)),
            Self::OnePole(f) => {
                if matches!(
                    kind,
                    Kind::Filter {
                        shape: Shape::HighPass,
                        ..
                    }
                ) {
                    x.iter_mut()
                        .for_each(|v| *v = f.highpass(*v + ANTI_DENORMAL));
                } else {
                    x.iter_mut()
                        .for_each(|v| *v = f.lowpass(*v + ANTI_DENORMAL));
                }
            }
            Self::Clip {
                x1,
                last,
                bias,
                headroom,
                shift,
                block,
                ..
            } => {
                let Kind::Clip(curve, _) = kind else { return };
                let even = block.at == 0.0 && block.step == 0.0;
                // Where the wave rests; looked up once while the knob is still.
                let rest = (bias.step == 0.0).then(|| curve.value(bias.at));
                for v in x {
                    let (b, h) = (bias.next(), headroom.next());
                    let y = *v / h + b;
                    *v = h * match last {
                        Some(last) => curve.spread(y, last),
                        None => curve.average(y, x1),
                    };
                    if !even {
                        *v -= h * rest.unwrap_or_else(|| curve.value(b));
                        *v -= block.next() * shift.lowpass(*v + ANTI_DENORMAL);
                    }
                }
            }
            Self::Mix(levels) => {
                let (first, rest) = levels.split_first_mut().expect("a mix has an input");
                x.iter_mut().for_each(|v| *v *= first.next());
                for (l, t) in rest.iter_mut().zip(others) {
                    for (v, o) in x.iter_mut().zip(&pool[t.0]) {
                        *v += l.next() * o;
                    }
                }
            }
            Self::Delay {
                line,
                damp,
                samples,
                feedback,
            } => {
                for v in x {
                    let y = line.read(samples.next());
                    line.write(*v + feedback.next() * damp.lowpass(y) + ANTI_DENORMAL);
                    *v = y;
                }
            }
            Self::Phaser {
                stages,
                last,
                coef,
                feedback,
            } => {
                for v in x {
                    let (c, fb) = (coef.next(), feedback.next());
                    let mut y = *v + ANTI_DENORMAL + fb * *last;
                    for s in stages.iter_mut() {
                        let d = (y - *s) * c;
                        let low = d + *s;
                        *s = low + d;
                        y = 2.0 * low - y;
                    }
                    *last = y;
                    // The feedback raises the power by 1 / (1 - fb^2).
                    *v = y * (1.0 - fb * fb).sqrt();
                }
            }
            Self::Octave {
                low,
                armed,
                sign,
                peak,
                round,
            } => {
                for v in x {
                    let y = low.iter_mut().fold(*v + ANTI_DENORMAL, |v, f| f.lowpass(v));
                    // It turns over once per wave of the note, where the note
                    // passes through zero; the small waves in it do not count.
                    *peak = (*peak * 0.9995).max(y.abs());
                    let mut turned = false;
                    if y < -0.3 * *peak {
                        *armed = true;
                    } else if *armed && y >= 0.0 {
                        *armed = false;
                        *sign = -*sign;
                        turned = true;
                    }
                    *v = match round {
                        Some(r) => r.next(y, *sign, turned),
                        None => y * *sign,
                    };
                }
            }
            Self::Reverb(r) => r.process(x),
            Self::Pitch(p) => p.process(x),
            Self::Envelope {
                level,
                attack,
                release,
                ..
            } => {
                for v in x {
                    let d = v.abs() - *level;
                    *level += d * if d > 0.0 { *attack } else { *release };
                }
            }
            Self::Lfo { .. } => {}
        }
    }
}

impl Mono for BlockPedal {
    fn prepare(&mut self, sample_rate: f32, _max_block: usize) {
        self.sr = sample_rate;
        for c in self.enter.iter_mut().chain(&mut self.leave) {
            if let Bridge::Up(os) | Bridge::Down(os) = &mut c.bridge {
                os.prepare(sample_rate, TICK);
            }
        }
        self.latency = if self.span.is_some() {
            let mut os = Oversampler::new(FACTOR);
            os.prepare(sample_rate, 0);
            os.latency()
        } else {
            0
        };
        for c in &mut self.leave {
            if let Bridge::Late { line, .. } = &mut c.bridge {
                *line = vec![0.0; self.latency];
            }
        }
        for c in &mut self.nodes {
            for os in c.aside.iter_mut().flat_map(|os| os.iter_mut()) {
                os.prepare(sample_rate, TICK);
            }
            let rate = if c.hi && c.aside.is_none() {
                sample_rate * FACTOR as f32
            } else {
                sample_rate
            };
            c.state.prepare(&c.node, rate);
        }
        self.reset();
    }

    fn reset(&mut self) {
        for c in &mut self.nodes {
            c.state.reset(&c.node.kind);
            for os in c.aside.iter_mut().flat_map(|os| os.iter_mut()) {
                os.reset();
            }
            c.peak = 0.0;
        }
        for c in self.enter.iter_mut().chain(&mut self.leave) {
            match &mut c.bridge {
                Bridge::Up(os) | Bridge::Down(os) => os.reset(),
                Bridge::Late { line, pos } => {
                    line.fill(0.0);
                    *pos = 0;
                }
            }
        }
        self.pool.iter_mut().for_each(|b| b.fill(0.0));
        self.phase = TICK;
        self.fresh = true;
    }

    fn process(&mut self, buf: &mut [f32]) {
        let mut rest = buf;
        while !rest.is_empty() {
            if self.phase == TICK {
                self.phase = 0;
                self.tick();
            }
            let n = rest.len().min(TICK - self.phase);
            let (now, later) = rest.split_at_mut(n);
            self.run(now);
            // A wrong circuit goes silent and starts again; it never reaches
            // the ears.
            if now.iter().any(|v| !v.is_finite()) {
                now.fill(0.0);
                self.reset();
            } else {
                now.iter_mut().for_each(|v| *v = v.clamp(-MAX_OUT, MAX_OUT));
                self.phase += n;
            }
            rest = later;
        }
    }

    fn latency(&self) -> usize {
        self.latency
    }
}
