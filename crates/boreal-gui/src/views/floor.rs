//! The floor: the rails, CLAMP and EMBER, and the cables that run over the
//! stage's edge.

use super::Scene;

/// The floor, then the pedals.
pub fn paint_pedals(scene: &Scene) {
    scene.object("floor").body();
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
