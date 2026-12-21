//! The floor: the rails, the TN-1 tuner pedal, CLAMP and EMBER, and the
//! cables that run over the stage's edge.

use super::Scene;
use std::sync::atomic::Ordering;

/// The floor, then the pedals. A click on the TN-1's pedal opens the tuner;
/// its CHECK LED is lit while the tuner is open.
pub fn paint_pedals(scene: &Scene) {
    scene.object("floor").body();
    let tn1 = scene.object("tn1");
    if tn1.clicked("pedal") {
        scene.shared.tuner_open.store(true, Ordering::Relaxed);
    }
    tn1.body();
    let open = scene.shared.tuner_open.load(Ordering::Relaxed);
    tn1.lamps(|name| open && name == "check");
    for name in ["clamp", "ember"] {
        let pedal = scene.object(name);
        pedal.pedal_switch();
        pedal.body();
        pedal.lamps_from_params();
        pedal.knobs(1);
    }
}

/// The cables, painted after the stage they hang over.
pub fn paint_cables(scene: &Scene) {
    scene.object("floor_cables").body();
}
