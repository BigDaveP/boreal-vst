//! The top bar: plate, display and preset arrows, live tuner, fork, IN/OUT meters, volume and
//! cog.

use super::{Meters, Scene, live_tuner};
use crate::tuner_logic::TunerReading;
use std::sync::atomic::Ordering;

/// What was clicked in the bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Done {
    /// The cog: the settings panel.
    pub cog: bool,
    /// An arrow: how many presets further.
    pub preset: isize,
}

/// The bar with `vfd_text` on its display and `reading` on the live tuner.
/// A click on the fork opens or closes the tuner.
pub fn paint(
    scene: &Scene,
    meters: Meters,
    vfd_text: &str,
    reading: Option<&TunerReading>,
) -> Done {
    let bar = scene.object("topbar");
    if bar.clicked("fork") {
        scene.shared.tuner_open.fetch_xor(true, Ordering::Relaxed);
    }
    let done = Done {
        cog: bar.clicked("cog"),
        preset: bar.clicked("next") as isize - bar.clicked("previous") as isize,
    };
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
    done
}
