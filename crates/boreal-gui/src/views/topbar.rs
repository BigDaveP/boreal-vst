//! The top bar: plate, display, fork, IN/OUT meters, volume and cog.

use super::{Meters, Scene};
use crate::vfd;
use std::sync::atomic::Ordering;

/// The bar with `vfd_text` on its display. A click on the fork opens or
/// closes the tuner; `true` when the cog was clicked (the settings panel).
pub fn paint(scene: &Scene, meters: Meters, vfd_text: &str) -> bool {
    let bar = scene.object("topbar");
    if bar.clicked("fork") {
        scene.shared.tuner_open.fetch_xor(true, Ordering::Relaxed);
    }
    let cog = bar.clicked("cog");
    bar.body();
    bar.knobs(1);
    if let Some(layout) = &bar.object.vfd {
        vfd::draw(
            scene.painter,
            bar.at,
            layout,
            scene.assets.vfd_glow(),
            vfd_text,
        );
    }
    bar.overlays();

    for (name, pos) in [("vu_in", meters.vu_in), ("vu_out", meters.vu_out)] {
        let vu = scene.object(name);
        vu.body();
        vu.needle(pos);
        vu.overlays();
    }
    cog
}
