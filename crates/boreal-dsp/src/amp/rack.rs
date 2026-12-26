//! The amp slot: every model ready to play, one heard at a time.
//!
//! A change of model crossfades over 10 ms, like a channel change. Outside a
//! crossfade only the chosen amp runs; the one coming in starts from a
//! cleared state, so nothing of what it last played comes back. Every model
//! has the same latency.
//!
//! The amp plays whole ([`Mono::process`]) or open, for an effects loop:
//! [`AmpRack::process_preamp`], the pedals, then [`AmpRack::process_power`].
//! Whole, nothing of the loop runs. Going from one to the other is not
//! smoothed: the chain does it in a short silence.

use crate::Mono;
use crate::amp::forge::FADE_MS;
use crate::amp::output::Halves;
use crate::amp::{
    Forge, ForgeSettings, Rampart, RampartSettings, Regent, RegentSettings, Sovereign,
    SovereignSettings,
};

/// The names are final: projects and settings files carry them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum AmpModel {
    #[default]
    Forge,
    Rampart,
    Regent,
    Sovereign,
}

/// The amp heard, and the crossfade to another.
#[derive(Clone, Copy, Debug, Default)]
struct Switch {
    /// Heard, or fading in.
    now: AmpModel,
    /// Fading out, while `left` > 0.
    from: AmpModel,
    /// Asked for by the last `set`.
    want: AmpModel,
    /// Samples left in the crossfade, out of `len`.
    left: usize,
    len: usize,
}

impl Switch {
    /// Starts the crossfade asked for, or turns the running one around. A
    /// third model waits for the running one to end. Tells whether `now` has
    /// just come in, from rest.
    fn update(&mut self) -> bool {
        if self.want == self.now {
            return false;
        }
        if self.left == 0 {
            self.from = self.now;
            self.now = self.want;
            self.left = self.len;
            return true;
        }
        if self.want == self.from {
            std::mem::swap(&mut self.now, &mut self.from);
            self.left = self.len - self.left;
        }
        false
    }

    /// No crossfade: straight to the model asked for.
    fn settle(&mut self) {
        self.now = self.want;
        self.left = 0;
    }
}

/// What of the amps to run.
#[derive(Clone, Copy, Debug)]
enum Part {
    Whole,
    Preamp,
    /// 0 left, 1 right.
    Power(usize),
}

impl Part {
    /// The old and the new model, `share` of the way through a crossfade.
    ///
    /// Open, the loop carries one sound for both power amps, whose masters
    /// may be far apart: neither may play the other's preamp. So the old
    /// preamp leaves (4 ms), the power amps change over in silence (2 ms),
    /// and the new preamp comes in (4 ms).
    #[inline]
    fn mix(self, old: f32, new: f32, share: f32) -> f32 {
        let ramp = |from: f32, to: f32| ((share - from) / (to - from)).clamp(0.0, 1.0);
        match self {
            Part::Whole => old + (new - old) * share,
            Part::Preamp => old * (1.0 - ramp(0.0, 0.4)) + new * ramp(0.6, 1.0),
            Part::Power(_) => old + (new - old) * ramp(0.4, 0.6),
        }
    }
}

struct Amps {
    forge: Forge,
    rampart: Rampart,
    regent: Regent,
    sovereign: Sovereign,
}

impl Amps {
    fn get(&mut self, model: AmpModel) -> &mut dyn Halves {
        match model {
            AmpModel::Forge => &mut self.forge,
            AmpModel::Rampart => &mut self.rampart,
            AmpModel::Regent => &mut self.regent,
            AmpModel::Sovereign => &mut self.sovereign,
        }
    }

    fn process(&mut self, model: AmpModel, part: Part, buf: &mut [f32]) {
        let amp = self.get(model);
        match part {
            Part::Whole => amp.process(buf),
            Part::Preamp => amp.preamp(buf),
            Part::Power(side) => amp.outputs()[side].process_apart(buf),
        }
    }
}

pub struct AmpRack {
    amps: Amps,
    switch: Switch,
    /// Where `switch` was before the last preamp block: the power amps play
    /// that block through the same crossfade.
    behind: Switch,
    /// The right power amp played the last block.
    right_ran: bool,
    scratch: Vec<f32>,
}

impl AmpRack {
    pub fn new() -> Self {
        Self {
            amps: Amps {
                forge: Forge::new(),
                rampart: Rampart::new(),
                regent: Regent::new(),
                sovereign: Sovereign::new(),
            },
            switch: Switch::default(),
            behind: Switch::default(),
            right_ran: false,
            scratch: Vec::new(),
        }
    }

    /// Once per block. Before `prepare`, everything snaps there instead.
    pub fn set(
        &mut self,
        model: AmpModel,
        forge: &ForgeSettings,
        rampart: &RampartSettings,
        regent: &RegentSettings,
        sovereign: &SovereignSettings,
    ) {
        self.amps.forge.set(forge);
        self.amps.rampart.set(rampart);
        self.amps.regent.set(regent);
        self.amps.sovereign.set(sovereign);
        self.switch.want = model;
        if self.switch.update() {
            self.amps.get(self.switch.now).reset();
        }
    }

    /// The amp up to its effects loop: around -12 dBFS peak at the default
    /// settings, on every model.
    pub fn process_preamp(&mut self, buf: &mut [f32]) {
        self.behind = self.switch;
        self.run(Part::Preamp, buf);
    }

    /// The amp from its effects loop on, for the block `process_preamp` has
    /// just played. `side` is 0 (left, or mono) then, if there is one, 1
    /// (right). The right power amp costs nothing while it is not called;
    /// it comes back where the left one is.
    pub fn process_power(&mut self, side: usize, buf: &mut [f32]) {
        if side == 0 {
            if !self.right_ran {
                for model in [self.behind.now, self.behind.from] {
                    let [left, right] = self.amps.get(model).outputs();
                    right.follow(left);
                }
            }
            self.right_ran = false;
        } else {
            self.right_ran = true;
        }
        self.run(Part::Power(side), buf);
    }

    /// What the open path adds to `latency()`, in samples.
    pub fn loop_latency(&self) -> usize {
        let amps = &self.amps;
        debug_assert_eq!(amps.forge.loop_latency(), amps.rampart.loop_latency());
        debug_assert_eq!(amps.forge.loop_latency(), amps.regent.loop_latency());
        debug_assert_eq!(amps.forge.loop_latency(), amps.sovereign.loop_latency());
        amps.forge.loop_latency()
    }

    fn run(&mut self, part: Part, buf: &mut [f32]) {
        let Self {
            amps,
            switch,
            behind,
            scratch,
            ..
        } = self;
        let mut replay = *behind;
        // Only the first half of an amp moves the crossfade on, and clears
        // the amp coming in, both halves of it.
        let leads = !matches!(part, Part::Power(_));
        let s = if leads { switch } else { &mut replay };
        let mut start = 0;
        while start < buf.len() {
            if s.left == 0 {
                amps.process(s.now, part, &mut buf[start..]);
                return;
            }
            let n = s.left.min(buf.len() - start);
            let old = &mut buf[start..start + n];
            let new = &mut scratch[..n];
            new.copy_from_slice(old);
            amps.process(s.from, part, old);
            amps.process(s.now, part, new);
            for (k, (o, v)) in old.iter_mut().zip(new).enumerate() {
                let share = 1.0 - (s.left - k) as f32 / s.len as f32;
                *o = part.mix(*o, *v, share);
            }
            s.left -= n;
            start += n;
            if s.left == 0 && s.update() && leads {
                amps.get(s.now).reset();
            }
        }
    }
}

impl Default for AmpRack {
    fn default() -> Self {
        Self::new()
    }
}

impl Mono for AmpRack {
    fn prepare(&mut self, sample_rate: f32, max_block: usize) {
        self.amps.forge.prepare(sample_rate, max_block);
        self.amps.rampart.prepare(sample_rate, max_block);
        self.amps.regent.prepare(sample_rate, max_block);
        self.amps.sovereign.prepare(sample_rate, max_block);
        self.switch.len = (FADE_MS * 0.001 * sample_rate).round().max(1.0) as usize;
        self.switch.settle();
        self.right_ran = false;
        self.scratch = vec![0.0; max_block];
    }

    fn reset(&mut self) {
        self.switch.settle();
        self.right_ran = false;
        self.amps.forge.reset();
        self.amps.rampart.reset();
        self.amps.regent.reset();
        self.amps.sovereign.reset();
    }

    fn process(&mut self, buf: &mut [f32]) {
        self.right_ran = false;
        self.run(Part::Whole, buf);
    }

    fn latency(&self) -> usize {
        debug_assert_eq!(self.amps.forge.latency(), self.amps.rampart.latency());
        debug_assert_eq!(self.amps.forge.latency(), self.amps.regent.latency());
        debug_assert_eq!(self.amps.forge.latency(), self.amps.sovereign.latency());
        self.amps.forge.latency()
    }
}
