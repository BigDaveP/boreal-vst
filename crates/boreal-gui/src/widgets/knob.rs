//! The knob: vertical drag, Shift for fine, double-click for the default,
//! wheel 1 % a notch, and the value bubble while it is touched.

use super::{Bridge, drag_to_normalized, set_once};
use crate::app::BG_000;
use egui::{
    Area, Color32, CursorIcon, FontId, Frame, Id, Margin, Order, PointerButton, Rect, Sense, Ui,
    vec2,
};

/// `ember-300`: the colour of the value text (design system, Stage theme).
pub const EMBER_300: Color32 = Color32::from_rgb(0xff, 0xa7, 0x66);

/// One wheel notch moves the value by this much.
pub const WHEEL_STEP: f32 = 0.01;

/// The bubble stays this long after the touch ends, fading out.
pub const BUBBLE_FADE_S: f64 = 1.0;

/// What a knob remembers between frames.
#[derive(Clone, Copy, Default)]
struct State {
    /// The parameter of the gesture in progress (a drag or the wheel), so
    /// that it ends on the parameter it began on.
    gesture: Option<&'static str>,
    /// The gesture is the wheel, not a drag.
    wheel: bool,
    /// When the knob was last touched (egui time), for the bubble.
    touched_at: Option<f64>,
}

pub struct Knob {
    pub id: Id,
    pub param: &'static str,
    /// The grab zone.
    pub rect: Rect,
}

impl Knob {
    pub fn show(self, ui: &Ui, bridge: &dyn Bridge) {
        let Self { id, param, rect } = self;
        let response = ui
            .interact(rect, id, Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::ResizeVertical);
        let mut state: State = ui.data(|d| d.get_temp(id)).unwrap_or_default();

        // Wheel notches, in lines (egui smooths them over a few frames).
        let notches = if response.hovered() && !response.dragged() {
            let speed = ui.ctx().options(|o| o.input_options.line_scroll_speed);
            ui.input(|i| i.smooth_scroll_delta.y) / speed
        } else {
            0.0
        };

        // The wheel is one gesture for as long as the scrolling lasts.
        if state.wheel && notches == 0.0 {
            if let Some(p) = state.gesture.take() {
                bridge.end(p);
            }
            state.wheel = false;
        }

        // Drag, from the value the host holds now (so automation during the
        // gesture does not make it jump).
        if response.drag_started_by(PointerButton::Primary) && state.gesture.is_none() {
            bridge.begin(param);
            state.gesture = Some(param);
        }
        if let (Some(p), false) = (state.gesture, state.wheel) {
            if response.dragged_by(PointerButton::Primary) {
                let dy = response.drag_delta().y;
                if dy != 0.0 {
                    let fine = ui.input(|i| i.modifiers.shift);
                    bridge.set_normalized(p, drag_to_normalized(bridge.normalized(p), dy, fine));
                }
            }
            if response.drag_stopped_by(PointerButton::Primary) {
                bridge.end(p);
                state.gesture = None;
            }
        }

        if notches != 0.0 && (state.gesture.is_none() || state.wheel) {
            let p = state.gesture.unwrap_or(param);
            let now = bridge.normalized(p);
            let v = (now + WHEEL_STEP * notches).clamp(0.0, 1.0);
            // At a limit nothing changes, so no gesture is opened.
            if v != now {
                if !state.wheel {
                    bridge.begin(param);
                    state.gesture = Some(param);
                    state.wheel = true;
                }
                bridge.set_normalized(p, v);
            }
        }

        if response.double_clicked() && state.gesture.is_none() {
            set_once(bridge, param, bridge.default_normalized(param));
        }

        // The bubble: while touched, then fading for a second.
        let now = ui.input(|i| i.time);
        if response.hovered() || state.gesture.is_some() {
            state.touched_at = Some(now);
        }
        let opacity = match state.touched_at {
            _ if response.hovered() || state.gesture.is_some() => 1.0,
            Some(t) => (1.0 - (now - t) / BUBBLE_FADE_S).clamp(0.0, 1.0) as f32,
            None => 0.0,
        };
        if opacity > 0.0 {
            bubble(ui, id, rect, &bridge.display(param), opacity);
        }
        ui.data_mut(|d| d.insert_temp(id, state));
    }
}

/// The value, under the knob, on `bg-000` in `ember-300`: one line whatever
/// the text, and inside the window. It is laid out before its place is
/// chosen: an [`Area`] would place it, and wrap it, by the size of the
/// frame before, which a value that widens has outgrown.
pub(super) fn bubble(ui: &Ui, id: Id, knob: Rect, text: &str, opacity: f32) {
    let margin = Margin::symmetric(6, 2);
    let font = FontId::proportional(12.0);
    let text = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, EMBER_300);
    let size = text.size() + margin.sum();
    let window = ui.ctx().content_rect();
    let under = knob.center_bottom() + vec2(-size.x / 2.0, 2.0);
    let at = under.min(window.max - size).max(window.min);
    Area::new(id.with("bubble"))
        .order(Order::Tooltip)
        .interactable(false)
        .fixed_pos(at)
        .constrain(false)
        .show(ui.ctx(), |ui| {
            ui.set_opacity(opacity);
            Frame::new()
                .fill(BG_000)
                .corner_radius(3.0)
                .inner_margin(margin)
                .show(ui, |ui| ui.label(text));
        });
}
