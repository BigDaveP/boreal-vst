//! The amp slot: every model ready to play, one heard at a time.
//!
//! A change of model crossfades over 10 ms, like a channel change. Outside a
//! crossfade only the chosen amp runs; the one coming in starts from a
//! cleared state, so nothing of what it last played comes back. Every model
//! has the same latency.

use crate::Mono;
use crate::amp::forge::FADE_MS;
use crate::amp::{Forge, ForgeSettings, Rampart, RampartSettings};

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
}

pub struct AmpRack {
    forge: Forge,
    rampart: Rampart,
    /// Heard, or fading in.
    now: AmpModel,
    /// Fading out, while `left` > 0.
    from: AmpModel,
    /// Asked for by the last `set`.
    want: AmpModel,
    /// Samples left in the crossfade, out of `len`.
    left: usize,
    len: usize,
    scratch: Vec<f32>,
}

impl AmpRack {
    pub fn new() -> Self {
        Self {
            forge: Forge::new(),
            rampart: Rampart::new(),
            now: AmpModel::default(),
            from: AmpModel::default(),
            want: AmpModel::default(),
            left: 0,
            len: 1,
            scratch: Vec::new(),
        }
    }

    /// Once per block. Before `prepare`, everything snaps there instead.
    pub fn set(&mut self, model: AmpModel, forge: &ForgeSettings, rampart: &RampartSettings) {
        self.forge.set(forge);
        self.rampart.set(rampart);
        self.want = model;
        self.update();
    }

    fn amp(&mut self, model: AmpModel) -> &mut dyn Mono {
        match model {
            AmpModel::Forge => &mut self.forge,
            AmpModel::Rampart => &mut self.rampart,
        }
    }

    /// Starts the crossfade asked for, or turns the running one around. A
    /// third model waits for the running one to end.
    fn update(&mut self) {
        if self.want == self.now {
            return;
        }
        if self.left > 0 {
            if self.want == self.from {
                std::mem::swap(&mut self.now, &mut self.from);
                self.left = self.len - self.left;
            }
        } else {
            self.from = self.now;
            self.now = self.want;
            self.left = self.len;
            self.amp(self.now).reset();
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
        self.forge.prepare(sample_rate, max_block);
        self.rampart.prepare(sample_rate, max_block);
        self.len = (FADE_MS * 0.001 * sample_rate).round().max(1.0) as usize;
        self.scratch = vec![0.0; max_block];
        self.now = self.want;
        self.left = 0;
    }

    fn reset(&mut self) {
        self.now = self.want;
        self.left = 0;
        self.forge.reset();
        self.rampart.reset();
    }

    fn process(&mut self, buf: &mut [f32]) {
        let mut start = 0;
        while start < buf.len() {
            if self.left == 0 {
                self.amp(self.now).process(&mut buf[start..]);
                return;
            }
            let n = self.left.min(buf.len() - start);
            let old = &mut buf[start..start + n];
            let mut scratch = std::mem::take(&mut self.scratch);
            let new = &mut scratch[..n];
            new.copy_from_slice(old);
            self.amp(self.from).process(old);
            self.amp(self.now).process(new);
            for (k, (o, v)) in old.iter_mut().zip(new).enumerate() {
                let share = 1.0 - (self.left - k) as f32 / self.len as f32;
                *o += (*v - *o) * share;
            }
            self.scratch = scratch;
            self.left -= n;
            start += n;
            if self.left == 0 {
                self.update();
            }
        }
    }

    fn latency(&self) -> usize {
        debug_assert_eq!(self.forge.latency(), self.rampart.latency());
        self.forge.latency()
    }
}
