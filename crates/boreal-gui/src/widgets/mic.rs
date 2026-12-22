//! The microphone in front of the cabinet: dragged, it goes where the
//! pointer takes it, on the front; the wheel, or a vertical drag with
//! Shift, brings it closer or takes it away; a double-click puts it back.

use super::{Bridge, drag_to_normalized, knob, set_once};
use egui::{CursorIcon, Id, PointerButton, Pos2, Rect, Sense, Ui, Vec2};

/// Its parameters: across the front, down it, and from the cloth.
pub const X: &str = "a_mic_x";
pub const Y: &str = "a_mic_y";
pub const DISTANCE: &str = "a_mic_distance";

/// What it remembers between frames.
#[derive(Clone, Copy, Default)]
struct State {
    gesture: Option<Gesture>,
    /// When its distance was last changed (egui time), for the bubble.
    touched_at: Option<f64>,
}

#[derive(Clone, Copy, PartialEq)]
enum Gesture {
    /// Dragged by the point this far from its tip.
    Move(Vec2),
    Pull,
    Wheel,
}

pub struct Mic {
    pub id: Id,
    /// The cabinet's front, that X and Y are places on.
    pub front: Rect,
    /// The cloth: the tip stays over it.
    pub cloth: Rect,
    /// Where the microphone is grabbed, from its tip.
    pub grab: Rect,
}

/// Where the tip is on `front`.
pub fn tip(bridge: &dyn Bridge, front: Rect) -> Pos2 {
    front.min + Vec2::new(bridge.normalized(X), bridge.normalized(Y)) * front.size()
}

impl Mic {
    pub fn show(self, ui: &Ui, bridge: &dyn Bridge) {
        let Self {
            id,
            front,
            cloth,
            grab,
        } = self;
        let at = tip(bridge, front);
        // The wheel works anywhere over the cabinet, a drag from the microphone.
        let over = ui.interact(front, id.with("front"), Sense::hover());
        let zone = grab.translate(at.to_vec2());
        let mic = ui
            .interact(zone, id, Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::Grab);
        if mic.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        let mut state: State = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        let now = ui.input(|i| i.time);

        if mic.drag_started_by(PointerButton::Primary) && state.gesture.is_none() {
            if ui.input(|i| i.modifiers.shift) {
                bridge.begin(DISTANCE);
                state.gesture = Some(Gesture::Pull);
            } else if let Some(p) = ui.input(|i| i.pointer.press_origin()) {
                bridge.begin(X);
                bridge.begin(Y);
                state.gesture = Some(Gesture::Move(p - at));
            }
        }
        match state.gesture {
            Some(Gesture::Move(held)) => {
                if let Some(p) = mic.interact_pointer_pos() {
                    let to = (p - held).clamp(cloth.min, cloth.max);
                    if to != at {
                        let v = (to - front.min) / front.size();
                        bridge.set_normalized(X, v.x);
                        bridge.set_normalized(Y, v.y);
                    }
                }
                if !mic.dragged() {
                    bridge.end(X);
                    bridge.end(Y);
                    state.gesture = None;
                }
            }
            Some(Gesture::Pull) => {
                let dy = mic.drag_delta().y;
                if dy != 0.0 {
                    let v = drag_to_normalized(bridge.normalized(DISTANCE), dy, false);
                    bridge.set_normalized(DISTANCE, v);
                }
                state.touched_at = Some(now);
                if !mic.dragged() {
                    bridge.end(DISTANCE);
                    state.gesture = None;
                }
            }
            Some(Gesture::Wheel) | None => {}
        }

        let notches = if over.contains_pointer() && !mic.dragged() {
            let speed = ui.ctx().options(|o| o.input_options.line_scroll_speed);
            ui.input(|i| i.smooth_scroll_delta.y) / speed
        } else {
            0.0
        };
        let wheel = state.gesture == Some(Gesture::Wheel);
        if wheel && notches == 0.0 {
            bridge.end(DISTANCE);
            state.gesture = None;
        } else if notches != 0.0 && (wheel || state.gesture.is_none()) {
            let v = bridge.normalized(DISTANCE);
            let to = (v + 2.0 * knob::WHEEL_STEP * notches).clamp(0.0, 1.0);
            if to != v {
                if !wheel {
                    bridge.begin(DISTANCE);
                    state.gesture = Some(Gesture::Wheel);
                }
                bridge.set_normalized(DISTANCE, to);
            }
            state.touched_at = Some(now);
        }

        if mic.double_clicked() && state.gesture.is_none() {
            for p in [X, Y, DISTANCE] {
                set_once(bridge, p, bridge.default_normalized(p));
            }
        }

        // The distance, which the drawing can only suggest.
        if let Some(t) = state.touched_at {
            let opacity = (1.5 - (now - t) / knob::BUBBLE_FADE_S).clamp(0.0, 1.0) as f32;
            if opacity > 0.0 {
                let by = Rect::from_center_size(tip(bridge, front), Vec2::splat(28.0));
                knob::bubble(ui, id, by, &bridge.display(DISTANCE), opacity);
            }
        }
        ui.data_mut(|d| d.insert_temp(id, state));
    }
}
