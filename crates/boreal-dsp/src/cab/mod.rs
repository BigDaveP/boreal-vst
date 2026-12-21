//! Cabinet: impulse-response loading and zero-latency convolution.

pub mod convolver;
pub mod ir;

pub use convolver::Convolver;
pub use ir::{Ir, IrError};
