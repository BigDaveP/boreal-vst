//! A pedal made of blocks, in a seat of the chain.

use crate::engine::BlockPedal;
use crate::format::Pedal;
use boreal_dsp::Mono;
use boreal_dsp::guest::Guest;

/// Both sides of a pedal, turned by the same knobs: the trims come after the
/// knobs, as in [`BlockPedal::set`].
pub struct BlockPair([BlockPedal; 2]);

impl BlockPair {
    pub fn new(pedal: &Pedal) -> Self {
        Self([BlockPedal::new(pedal), BlockPedal::right(pedal)])
    }
}

impl Guest for BlockPair {
    fn prepare(&mut self, sample_rate: f32, max_block: usize) {
        self.0
            .iter_mut()
            .for_each(|p| p.prepare(sample_rate, max_block));
    }

    fn reset(&mut self) {
        self.0.iter_mut().for_each(Mono::reset);
    }

    fn set(&mut self, i: usize, v: f32) {
        self.0.iter_mut().for_each(|p| p.set(i, v));
    }

    fn process(&mut self, side: usize, buf: &mut [f32]) {
        self.0[side].process(buf);
    }

    fn latency(&self) -> usize {
        self.0[0].latency()
    }
}
