//! FORGE's graphic EQ sliders.

use super::Bridge;
use egui::{CursorIcon, Id, PointerButton, Rect, Sense, Ui};

/// A vertical slider: its grab zone, and the travel of its cap on screen
/// (`bottom` is 0, `top` is 1; screen y grows downwards).
pub struct EqSlider {
    pub id: Id,
    pub param: &'static str,
    pub rect: Rect,
    pub bottom: f32,
    pub top: f32,
}

impl EqSlider {
    /// The cap follows the pointer one to one along its travel, keeping
    /// the point of the cap that was grabbed under it.
    pub fn show(self, ui: &Ui, bridge: &dyn Bridge) {
        let response = ui
            .interact(self.rect, self.id, Sense::drag())
            .on_hover_cursor(CursorIcon::ResizeVertical);
        let travel = self.bottom - self.top;
        if response.drag_started_by(PointerButton::Primary) {
            bridge.begin(self.param);
            // Where the pointer grabbed the cap, from the cap's centre.
            let cap_y = self.bottom - bridge.normalized(self.param) * travel;
            let press_y = ui
                .input(|i| i.pointer.press_origin())
                .map_or(cap_y, |p| p.y);
            ui.data_mut(|d| d.insert_temp(self.id, press_y - cap_y));
        }
        if response.dragged_by(PointerButton::Primary) && travel > 0.0 {
            let grab: f32 = ui.data(|d| d.get_temp(self.id)).unwrap_or(0.0);
            if let Some(pointer) = response.interact_pointer_pos() {
                let v = (self.bottom - (pointer.y - grab)) / travel;
                let v = v.clamp(0.0, 1.0);
                if v != bridge.normalized(self.param) {
                    bridge.set_normalized(self.param, v);
                }
            }
        }
        if response.drag_stopped_by(PointerButton::Primary) {
            bridge.end(self.param);
        }
    }
}
