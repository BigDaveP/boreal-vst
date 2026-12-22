//! Keeps each channel at its own MASTER while two of them crossfade.
//!
//! The power amp has one master, which ramps to the new channel's over 20 ms
//! while the preamps crossfade over 10 ms. Alone, that plays the end of a
//! quiet channel, or the start of a loud one, at the other's volume: a burst.
//! So, from a channel change until the master has settled, each channel's
//! preamp is multiplied by its own master over the power amp's, which is 1
//! once settled. The rest of the time nothing is multiplied.

use super::forge::SMOOTH_MS;
use super::power::master_gain;
use crate::util::Smoother;

/// Highest correction: a fade-in weighs its channel by at most as much as
/// the master has risen, which needs 2.
const MAX_RATIO: f32 = 4.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct Balance<const N: usize> {
    /// Each channel's master, linear.
    own: [Smoother; N],
    /// The same ramp as the power amp's.
    shared: Smoother,
    active: bool,
}

impl<const N: usize> Balance<N> {
    pub fn new() -> Self {
        Self {
            own: [Smoother::new(SMOOTH_MS); N],
            shared: Smoother::new(SMOOTH_MS),
            active: false,
        }
    }

    /// `rate` is the one the preamps run at. Snaps to the targets.
    pub fn prepare(&mut self, rate: f32) {
        self.own.iter_mut().for_each(|s| s.prepare(rate));
        self.shared.prepare(rate);
        self.active = false;
    }

    /// MASTER knobs, 0..10, and the channel whose master the power amp has.
    pub fn set(&mut self, masters: [f32; N], channel: usize) {
        for (s, m) in self.own.iter_mut().zip(masters) {
            s.set_target(master_gain(m));
        }
        self.shared.set_target(master_gain(masters[channel]));
    }

    /// A crossfade starts.
    pub fn start(&mut self) {
        self.active = true;
    }

    fn settled(&self) -> bool {
        self.shared.settled() && self.own.iter().all(Smoother::settled)
    }

    /// Each channel's correction for the next sample.
    fn next(&mut self) -> [f32; N] {
        let shared = self.shared.next().max(1e-6);
        std::array::from_fn(|i| (self.own[i].next() / shared).min(MAX_RATIO))
    }

    /// During a crossfade: `a` and `b` are the blocks of channels `from` and
    /// `to`.
    pub fn both(&mut self, from: usize, to: usize, a: &mut [f32], b: &mut [f32]) {
        for (a, b) in a.iter_mut().zip(b) {
            let g = self.next();
            *a *= g[from];
            *b *= g[to];
        }
    }

    /// Outside a crossfade, `channel` alone.
    pub fn alone(&mut self, channel: usize, buf: &mut [f32]) {
        for v in buf {
            if self.settled() {
                self.active = false;
                return;
            }
            let g = self.next();
            if self.active {
                *v *= g[channel];
            }
        }
    }
}
