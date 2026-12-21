//! Amp building blocks: preamp tube stage, passive tone stack, power stage.
//!
//! These are per-sample (`tick`) blocks meant to be composed by an amp model
//! (FORGE). [`TubeStage`] runs at the oversampled rate, inside an
//! `Oversampler` closure; [`ToneStack`] is linear and runs at the base rate;
//! [`PowerAmp`] runs at whatever rate its `prepare` is given.

pub mod power;
pub mod tonestack;
pub mod tube;

pub use power::PowerAmp;
pub use tonestack::{ToneStack, ToneStackValues};
pub use tube::TubeStage;
