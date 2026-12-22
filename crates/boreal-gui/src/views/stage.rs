//! The stage: FORGE A on its cab.

use super::{Placed, Scene};
use crate::widgets::channel;

pub fn paint(scene: &Scene) {
    scene.object("stage").body();
    scene.object("cab_a").body();

    let forge = scene.object("forge_a");
    forge.channel_buttons();
    head(&forge, true);
}

/// FORGE's head; its controls work if `live`.
pub fn head(forge: &Placed, live: bool) {
    let scene = forge.scene;
    let ch = channel::selected(scene.bridge.normalized(channel::PARAM));
    forge.body();
    // The amp is powered: the jewel and the tube glow are always lit.
    forge.lamps(|name| match name {
        "chan_1" => ch == 1,
        "chan_2" => ch == 2,
        "chan_3" => ch == 3,
        _ => true,
    });
    if live {
        forge.knobs(ch);
        forge.toggles();
        forge.sliders();
    } else {
        forge.knobs_at_rest(ch);
    }
    forge.overlays();
}
