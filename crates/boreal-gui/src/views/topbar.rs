//! The top bar: plate, display, live tuner, fork, IN/OUT meters, volume and
//! cog.

use super::{Meters, Scene, live_tuner};
use crate::tuner_logic::TunerReading;
use std::sync::atomic::Ordering;

/// The bar with `vfd_text` on its display and `reading` on the live tuner.
/// A click on the fork opens or closes the tuner; `true` when the cog was
/// clicked (the settings panel).
pub fn paint(
    scene: &Scene,
    meters: Meters,
    vfd_text: &str,
    reading: Option<&TunerReading>,
) -> bool {
    let bar = scene.object("topbar");
    if bar.clicked("fork") {
        scene.shared.tuner_open.fetch_xor(true, Ordering::Relaxed);
    }
    let cog = bar.clicked("cog");
    bar.body();
    bar.knobs(1);
    bar.display(vfd_text);
    bar.overlays();

    live_tuner::paint(scene, reading);

    for (name, pos) in [("vu_in", meters.vu_in), ("vu_out", meters.vu_out)] {
        let vu = scene.object(name);
        vu.body();
        vu.needle(pos);
        vu.overlays();
    }
    cog
}
