//! The stage: the cabinet, and the amp beside it.

use super::{PULLS, Placed, Scene, cab, cables};
use crate::layout::Floor;
use crate::widgets::{channel, is_on, model};

pub fn paint(scene: &Scene, floor: &Floor) {
    scene.object("stage").body();
    cables::behind(scene, floor);
    cab::paint(scene);

    let amp = scene.object(model::object(scene.bridge));
    if amp.name_clicked() {
        // The other amp is drawn from the next frame on.
        model::next(scene.bridge);
        scene.ui.ctx().request_repaint();
    }
    amp.channel_buttons();
    amp.pulls();
    amp.inputs();
    head(&amp, true);
}

/// The amp's head; its controls work if `live`.
pub fn head(amp: &Placed, live: bool) {
    let scene = amp.scene;
    let ch = channel::selected(scene.bridge.normalized(channel::PARAM));
    let lead = ["channel", "mode"].iter().any(|t| is_on(amp.value(t, 1)));
    amp.body();
    // The amp is powered: the jewel and the tube glow are always lit.
    amp.lamps(|name| match name {
        "rhythm" => !lead,
        "lead" => lead,
        "chan_1" => ch == 1,
        "chan_2" => ch == 2,
        "chan_3" => ch == 3,
        pull if PULLS.contains(&pull) => is_on(amp.value(pull, 1)),
        _ => true,
    });
    if live {
        amp.knobs(ch);
        amp.toggles();
        amp.sliders();
    } else {
        amp.knobs_at_rest(ch);
        amp.toggles_at_rest();
    }
    amp.overlays();
}
