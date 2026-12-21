//! Click switches: EMBER's footswitch, CLAMP's treadle, FORGE's EQ mini
//! toggle. They differ only by their art and zone, which the manifest
//! holds, so one widget serves all three. The LED or toggle position is
//! drawn from the parameter, not from the click.

use super::{Bridge, is_on, set_once};
use egui::{CursorIcon, Id, Rect, Sense, Ui};

/// A click zone that flips an on/off parameter.
pub struct Switch {
    pub id: Id,
    pub param: &'static str,
    pub rect: Rect,
}

impl Switch {
    pub fn show(self, ui: &Ui, bridge: &dyn Bridge) {
        let response = ui
            .interact(self.rect, self.id, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        // Only the primary button: a right click does nothing yet.
        if response.clicked() {
            let on = is_on(bridge.normalized(self.param));
            set_once(bridge, self.param, if on { 0.0 } else { 1.0 });
        }
    }
}
