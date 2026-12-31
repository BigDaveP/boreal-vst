//! Pedals made of blocks: the sound of a pedal as data, never as code.
//!
//! A pedal file lists small parts (a filter, a gain, a clipping curve...) and
//! what each knob does to them. [`Pedal::parse`] checks it, [`BlockPedal`]
//! plays it. The format is documented in `docs/standard/blocs.md`.

mod curve;
mod engine;
mod format;
mod pair;
mod pitch;
mod reverb;

pub use curve::{Curve, DOMAIN};
pub use engine::{BlockPedal, MAX_OUT, TICK};
pub use format::{
    Amount, BLOCKS, Base, BlockSpec, Control, Error, Kind, Modulation, Node, ParamSpec, Pedal,
    Shape, Source, Taper, VERSION, Value, Wave, limits,
};
pub use pair::BlockPair;
