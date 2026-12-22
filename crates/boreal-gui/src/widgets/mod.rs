//! The controls: gestures bound to parameters through the [`Bridge`].
//!
//! A widget only handles input: it reads and writes a parameter and draws
//! its own feedback (the value bubble). The scene draws the controls
//! themselves, after the widgets have run, from the parameters' values, so
//! a knob always shows what the host holds, automation included.
//!
//! Positions come from the manifest (see `views`), never from here.

pub mod channel;
pub mod knob;
pub mod mic;
pub mod model;
pub mod slider;
pub mod switch;

pub use channel::ChannelButtons;
pub use knob::Knob;
pub use mic::Mic;
pub use slider::EqSlider;
pub use switch::Switch;

use crate::bridge::Bridge;

/// Vertical drag that sweeps a knob from 0 to 1, in logical pixels.
pub const DRAG_TRAVEL_PX: f32 = 250.0;

/// Shift makes the same drag this much shorter.
pub const FINE_FACTOR: f32 = 0.1;

/// A switch parameter reads as on from half way.
pub fn is_on(v: f32) -> bool {
    v >= 0.5
}

/// The value after dragging `dy_px` from `start`: 250 px sweep the whole
/// range, a tenth of that with `fine` (Shift). Up (`dy_px` negative)
/// raises it. The result stays in 0..1; a non-finite `start` counts as 0.
pub fn drag_to_normalized(start: f32, dy_px: f32, fine: bool) -> f32 {
    let start = if start.is_finite() { start } else { 0.0 };
    let travel = if fine {
        DRAG_TRAVEL_PX / FINE_FACTOR
    } else {
        DRAG_TRAVEL_PX
    };
    (start - dy_px / travel).clamp(0.0, 1.0)
}

/// A whole gesture in one go: begin, set, end.
pub(crate) fn set_once(bridge: &dyn Bridge, id: &str, v: f32) {
    bridge.begin(id);
    bridge.set_normalized(id, v);
    bridge.end(id);
}
