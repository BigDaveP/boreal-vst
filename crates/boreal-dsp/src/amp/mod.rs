//! Amp building blocks: preamp tube stage, passive tone stack, power stage.
//!
//! These are per-sample (`tick`) blocks composed by an amp model ([`Forge`]).
//! Each runs at whatever rate its `prepare` is given: [`TubeStage`] and
//! [`PowerAmp`] must be oversampled; [`ToneStack`] is linear (the amps run it
//! inside their oversampler too).

mod balance;
pub mod cascade;
pub mod forge;
pub mod geq;
mod output;
pub mod power;
pub mod rack;
mod ramp;
pub mod rampart;
pub mod regent;
pub mod sovereign;
pub mod tonestack;
pub mod tube;

pub use cascade::{Cascade, Stage};
pub use forge::{FORGE_GEQ_HZ, Forge, ForgeChannelSettings, ForgeSettings};
pub use geq::{GEQ_HZ, GEQ_RANGE_DB};
pub use power::{PowerAmp, PowerVoice};
pub use rack::{AmpModel, AmpRack};
pub use rampart::{Rampart, RampartSettings};
pub use regent::{Regent, RegentSettings};
pub use sovereign::{Sovereign, SovereignSettings};
pub use tonestack::{ToneStack, ToneStackValues};
pub use tube::TubeStage;
