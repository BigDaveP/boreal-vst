//! The top bar: plate, display, fork, IN/OUT meters, volume and cog.

use super::{Meters, Scene};
use crate::i18n::VFD_INIT;
use crate::vfd;

pub fn paint(scene: &Scene, meters: Meters) {
    let bar = scene.object("topbar");
    bar.body();
    bar.knobs(1);
    if let Some(layout) = &bar.object.vfd {
        vfd::draw(
            scene.painter,
            bar.at,
            layout,
            scene.assets.vfd_glow(),
            VFD_INIT,
        );
    }
    bar.overlays();

    for (name, pos) in [("vu_in", meters.vu_in), ("vu_out", meters.vu_out)] {
        let vu = scene.object(name);
        vu.body();
        vu.needle(pos);
        vu.overlays();
    }
}
