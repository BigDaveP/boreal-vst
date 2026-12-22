//! The floor: the rails, the TN-1 tuner pedal, CLAMP and EMBER, and the
//! cables that run over the stage's edge. The TN-1's cable to CLAMP leaves
//! from its OUTPUT or its BYPASS jack (rule R42): a click on a jack moves
//! it there.

use super::{Scene, tuner};
use crate::tuner_logic::{Lights, TunerOutput};
use std::sync::atomic::Ordering;

/// The cables layer, the TN-1's cable in OUTPUT…
pub const CABLES: &str = "floor_cables";
/// …or in BYPASS (the same layer otherwise).
pub const CABLES_BYPASS: &str = "floor_cables_bypass";

/// The TN-1's output jacks, by zone.
const JACKS: [(&str, TunerOutput); 2] = [
    ("jack_output", TunerOutput::Output),
    ("jack_bypass", TunerOutput::Bypass),
];

/// The floor, then the pedals. A click on the TN-1's pedal opens the tuner.
/// It shows `lights`, as the big view does, while there is a reading or the
/// tuner is open, and is dark otherwise. Returns the TN-1's jack clicked
/// this frame, if any.
pub fn paint_pedals(scene: &Scene, lights: &Lights) -> Option<TunerOutput> {
    scene.object("floor").body();
    let tn1 = scene.object("tn1");
    if tn1.clicked("pedal") {
        scene.shared.tuner_open.store(true, Ordering::Relaxed);
    }
    let mut jack = None;
    for (zone, output) in JACKS {
        if tn1.clicked(zone) {
            jack = Some(output);
        }
    }
    tn1.body();
    let open = scene.shared.tuner_open.load(Ordering::Relaxed);
    let on = open || lights.reading.is_some();
    tn1.lamps(|name| on && tuner::lit(name, lights));
    for name in ["clamp", "ember"] {
        let pedal = scene.object(name);
        pedal.pedal_switch();
        pedal.body();
        pedal.lamps_from_params();
        pedal.knobs(1);
    }
    jack
}

/// The cables layer for the TN-1's cable in BYPASS (`bypass`) or OUTPUT.
pub fn cables_layer(bypass: bool) -> &'static str {
    if bypass { CABLES_BYPASS } else { CABLES }
}

/// The cables, painted after the stage they hang over, the TN-1's in the
/// jack `shared.tuner_bypass` says.
pub fn paint_cables(scene: &Scene) {
    let bypass = scene.shared.tuner_bypass.load(Ordering::Relaxed);
    scene.object(cables_layer(bypass)).body();
}
