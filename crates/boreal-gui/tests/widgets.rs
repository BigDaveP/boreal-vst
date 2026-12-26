//! The controls: gestures on knobs, pedals, channel buttons and sliders,
//! against a `FakeBridge` that logs every call.

use boreal_gui::assets::Manifest;
use boreal_gui::bridge::{Call, FakeBridge};
use boreal_gui::widgets::drag_to_normalized;
use boreal_gui::{BorealUi, Bridge, Shared, UserSettings};
use egui::{
    Event, Modifiers, MouseWheelSource, MouseWheelUnit, Pos2, Shape, TextureId, TouchPhase, pos2,
    vec2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::path::PathBuf;
use std::sync::Arc;

const DT: f32 = 1.0 / 60.0;

/// Parameters `(id, value, default)` away from zero, so lamps and knobs show.
fn entries() -> Vec<(&'static str, f32, f32)> {
    vec![
        ("out_volume", 0.75, 0.75),
        ("clamp_on", 1.0, 1.0),
        ("clamp_thresh", 0.35, 0.35),
        ("ember_on", 0.0, 0.0),
        ("ember_drive", 0.3, 0.5),
        ("a_forge_channel", 0.0, 0.0),
        ("a_forge_c1_gain", 0.1, 0.5),
        ("a_forge_c2_gain", 0.2, 0.5),
        ("a_forge_c2_bass", 0.5, 0.5),
        ("a_forge_c3_gain", 0.7, 0.5),
        ("a_forge_geq_on", 1.0, 0.0),
        ("a_forge_geq_750", 0.4, 0.5),
    ]
}

struct Rig {
    h: Harness<'static, BorealUi>,
    bridge: FakeBridge,
}

fn rig_with(entries: &[(&str, f32, f32)]) -> Rig {
    let bridge = FakeBridge::new(entries);
    let boreal = BorealUi::new(
        Box::new(bridge.clone()),
        Arc::new(Shared::default()),
        UserSettings::default(),
    )
    .with_settings_path(PathBuf::from("unused.toml"));
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 870.0))
        .with_step_dt(DT)
        .build_ui_state(|ui, boreal: &mut BorealUi| boreal.ui(ui), boreal);
    h.run_steps(2);
    Rig { h, bridge }
}

fn rig() -> Rig {
    rig_with(&entries())
}

/// Screen position of a control of an object: its own `(x, y)` plus the
/// control's, both from the manifest.
fn knob_at(object: &str, label: &str) -> Pos2 {
    let o = &Manifest::embedded().objects[object];
    let k = o.knobs.iter().find(|k| k.label == label).unwrap();
    pos2(o.x + k.cx, o.y + k.cy)
}

fn hit_at(object: &str, name: &str) -> Pos2 {
    let o = &Manifest::embedded().objects[object];
    let [x, y, w, h] = o.hits.iter().find(|h| h.name == name).unwrap().rect;
    pos2(o.x + x + w / 2.0, o.y + y + h / 2.0)
}

impl Rig {
    fn frames(&mut self, n: usize) {
        self.h.run_steps(n);
    }

    fn hover(&mut self, at: Pos2) {
        self.h.hover_at(at);
        self.h.step();
    }

    fn press(&mut self, at: Pos2) {
        self.h.drag_at(at);
        self.h.step();
    }

    fn move_to(&mut self, at: Pos2) {
        self.hover(at);
    }

    fn release(&mut self, at: Pos2) {
        self.h.drop_at(at);
        self.h.step();
    }

    fn click(&mut self, at: Pos2) {
        self.hover(at);
        self.press(at);
        self.release(at);
        self.frames(2);
    }

    /// `notches` wheel notches, up when positive.
    fn wheel(&mut self, notches: f32) {
        self.h.event(Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: vec2(0.0, notches),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        });
        self.h.step();
    }

    fn value(&self, id: &str) -> f32 {
        self.bridge.normalized(id)
    }

    /// The meshes painted last frame.
    fn meshes(&self) -> Vec<Arc<egui::Mesh>> {
        self.h
            .output()
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Mesh(m) => Some(m.clone()),
                _ => None,
            })
            .collect()
    }

    /// The filmstrip frame painted for the knob centred at `center`.
    fn knob_frame(&self, center: Pos2) -> usize {
        let mesh = self
            .meshes()
            .into_iter()
            .find(|m| {
                let r = bounds(m);
                (r.center() - center).length() < 0.01 && r.width() < 60.0
            })
            .expect("no knob painted there");
        let uv = mesh.vertices[0].uv;
        let (col, row) = (
            (uv.x * 16.0).round() as usize,
            (uv.y * 8.0).round() as usize,
        );
        row * 16 + col
    }

    /// The texture painted for the lamp centred at `center`.
    fn lamp_texture(&self, center: Pos2) -> TextureId {
        // The smallest image centred there.
        self.meshes()
            .into_iter()
            .filter(|m| (bounds(m).center() - center).length() < 0.01)
            .min_by(|a, b| bounds(a).area().total_cmp(&bounds(b).area()))
            .expect("no lamp painted there")
            .texture_id
    }

    fn has_label(&self, text: &str) -> bool {
        self.h.query_all_by_label(text).next().is_some()
    }
}

fn bounds(m: &egui::Mesh) -> egui::Rect {
    m.calc_bounds()
}

fn sets(calls: &[Call]) -> Vec<f32> {
    calls
        .iter()
        .filter_map(|c| match c {
            Call::Set(_, v) => Some(*v),
            _ => None,
        })
        .collect()
}

#[test]
fn drag_math() {
    assert_eq!(drag_to_normalized(0.5, -125.0, false), 1.0);
    assert_eq!(drag_to_normalized(0.5, 125.0, false), 0.0);
    assert!((drag_to_normalized(0.5, -125.0, true) - 0.55).abs() < 1e-6);
    // Full travel is 250 px; the result stays in 0..1.
    assert!((drag_to_normalized(0.0, -250.0, false) - 1.0).abs() < 1e-6);
    assert_eq!(drag_to_normalized(0.9, -500.0, false), 1.0);
    assert_eq!(drag_to_normalized(0.1, 500.0, false), 0.0);
    assert_eq!(drag_to_normalized(f32::NAN, 10.0, false), 0.0);
}

#[test]
fn knob_drag_brackets_gesture() {
    let mut r = rig();
    let at = knob_at("ember", "DRIVE");
    r.hover(at);
    r.press(at);
    for step in 1..=4 {
        r.move_to(at + vec2(0.0, -10.0 * step as f32));
    }
    r.release(at + vec2(0.0, -40.0));
    r.frames(2);

    let calls = r.bridge.calls();
    let id = "ember_drive".to_owned();
    assert_eq!(calls.first(), Some(&Call::Begin(id.clone())), "{calls:?}");
    assert_eq!(calls.last(), Some(&Call::End(id.clone())), "{calls:?}");
    let begins = calls.iter().filter(|c| matches!(c, Call::Begin(_))).count();
    let ends = calls.iter().filter(|c| matches!(c, Call::End(_))).count();
    assert_eq!((begins, ends), (1, 1), "{calls:?}");
    let values = sets(&calls);
    assert!(!values.is_empty(), "{calls:?}");
    assert!(
        calls[1..calls.len() - 1]
            .iter()
            .all(|c| matches!(c, Call::Set(i, _) if *i == id))
    );
    // Dragging up raises the value: 40 px of 250.
    assert!((r.value("ember_drive") - (0.3 + 40.0 / 250.0)).abs() < 1e-3);
}

#[test]
fn knob_double_click_resets() {
    let mut r = rig();
    let at = knob_at("ember", "DRIVE");
    r.hover(at);
    r.press(at);
    r.release(at);
    r.press(at);
    r.release(at);
    r.frames(2);
    let calls = r.bridge.calls();
    assert!(
        calls.contains(&Call::Set("ember_drive".into(), 0.5)),
        "{calls:?}"
    );
    assert_eq!(r.value("ember_drive"), 0.5);
    // Not a stray gesture: balanced, and nothing else was set.
    let begins = calls.iter().filter(|c| matches!(c, Call::Begin(_))).count();
    let ends = calls.iter().filter(|c| matches!(c, Call::End(_))).count();
    assert_eq!(begins, ends, "{calls:?}");
    assert!(sets(&calls).iter().all(|&v| v == 0.5), "{calls:?}");
}

#[test]
fn knob_wheel_steps_one_percent() {
    let mut r = rig();
    let at = knob_at("ember", "DRIVE");
    r.hover(at);
    r.wheel(1.0);
    r.frames(60);
    assert!(
        (r.value("ember_drive") - 0.31).abs() < 1e-4,
        "{}",
        r.value("ember_drive")
    );
    // The wheel is one gesture, bracketed.
    let calls = r.bridge.calls();
    assert_eq!(calls.first(), Some(&Call::Begin("ember_drive".into())));
    assert_eq!(calls.last(), Some(&Call::End("ember_drive".into())));
    let begins = calls.iter().filter(|c| matches!(c, Call::Begin(_))).count();
    assert_eq!(begins, 1, "{calls:?}");

    // Down is down.
    r.bridge.clear_calls();
    r.wheel(-2.0);
    r.frames(60);
    assert!((r.value("ember_drive") - 0.29).abs() < 1e-4);
}

#[test]
fn knob_wheel_ignored_away_from_knobs() {
    let mut r = rig();
    r.hover(pos2(600.0, 500.0));
    r.wheel(1.0);
    r.frames(30);
    assert!(r.bridge.calls().is_empty());
}

#[test]
fn right_click_does_nothing() {
    let mut r = rig();
    let at = knob_at("ember", "DRIVE");
    r.hover(at);
    for pressed in [true, false] {
        r.h.event(Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        r.h.step();
    }
    r.frames(2);
    assert!(r.bridge.calls().is_empty());
}

#[test]
fn knob_drag_continues_from_host_value() {
    let mut r = rig();
    let at = knob_at("ember", "DRIVE");
    r.hover(at);
    r.press(at);
    r.move_to(at + vec2(0.0, -10.0));
    r.move_to(at + vec2(0.0, -20.0));
    assert!(
        r.bridge
            .calls()
            .contains(&Call::Begin("ember_drive".into())),
        "the gesture started"
    );
    // The host automates the parameter while the knob is held.
    r.bridge.host_set("ember_drive", 0.6);
    r.frames(1);
    r.move_to(at + vec2(0.0, -45.0));
    assert!(
        (r.value("ember_drive") - 0.7).abs() < 1e-4,
        "0.6 + 25/250, not a jump back: {}",
        r.value("ember_drive")
    );
    r.release(at + vec2(0.0, -45.0));
}

#[test]
fn knob_shift_is_ten_times_finer() {
    let mut r = rig();
    let at = knob_at("ember", "DRIVE");
    r.hover(at);
    r.press(at);
    r.move_to(at + vec2(0.0, -5.0));
    let before = r.value("ember_drive");
    r.h.event_modifiers(Event::PointerMoved(at + vec2(0.0, -55.0)), Modifiers::SHIFT);
    r.h.step();
    let moved = r.value("ember_drive") - before;
    assert!((moved - 50.0 / 250.0 / 10.0).abs() < 1e-4, "{moved}");
    r.release(at + vec2(0.0, -55.0));
}

#[test]
fn knob_frame_follows_value() {
    for (v, frame) in [(0.0, 0), (1.0, 127), (0.5, 64)] {
        let mut e = entries();
        e.retain(|(id, ..)| *id != "ember_drive");
        e.push(("ember_drive", v, 0.5));
        let r = rig_with(&e);
        assert_eq!(r.knob_frame(knob_at("ember", "DRIVE")), frame, "value {v}");
    }
    // And it moves with a drag.
    let mut r = rig();
    let at = knob_at("ember", "DRIVE");
    let before = r.knob_frame(at);
    r.hover(at);
    r.press(at);
    r.move_to(at + vec2(0.0, -10.0));
    r.move_to(at + vec2(0.0, -50.0));
    r.release(at + vec2(0.0, -50.0));
    assert!(r.knob_frame(at) > before);
}

#[test]
fn bubble_only_while_touched() {
    let mut r = rig();
    let text = "0.30";
    assert!(!r.has_label(text), "no value at rest");

    r.hover(knob_at("ember", "DRIVE"));
    r.frames(2);
    assert!(r.has_label(text), "the host's display text while hovered");

    // The pointer leaves: still there until a second has passed.
    r.hover(pos2(600.0, 500.0));
    r.frames(30); // 0.5 s
    assert!(r.has_label(text), "fading");
    r.frames(23); // 0.9 s
    assert!(r.has_label(text), "still fading");
    r.frames(7); // 1.0 s and a bit
    assert!(!r.has_label(text), "gone 1 s after the hover ended");

    // It shows while dragging, even with the pointer far from the knob.
    let at = knob_at("ember", "DRIVE");
    r.hover(at);
    r.press(at);
    r.move_to(at + vec2(0.0, -10.0));
    r.move_to(at + vec2(0.0, -60.0));
    assert!(r.h.query_all_by_label_contains("0.").next().is_some());
    r.release(at + vec2(0.0, -60.0));
}

/// Shows its values ×10 with a unit, as the plugin does: « 0.0 dB »,
/// « 10.00 dB ». The text widens while the value changes.
struct WideBridge(FakeBridge);

impl Bridge for WideBridge {
    fn normalized(&self, id: &str) -> f32 {
        self.0.normalized(id)
    }
    fn default_normalized(&self, id: &str) -> f32 {
        self.0.default_normalized(id)
    }
    fn begin(&self, id: &str) {
        self.0.begin(id);
    }
    fn set_normalized(&self, id: &str, v: f32) {
        self.0.set_normalized(id, v);
    }
    fn end(&self, id: &str) {
        self.0.end(id);
    }
    fn display(&self, id: &str) -> String {
        format!("{:.2} dB", 10.0 * self.normalized(id))
    }
}

/// The value bubble's text painted last frame: its place and its lines.
fn bubble_painted(h: &Harness<'static, BorealUi>) -> Option<(egui::Rect, usize)> {
    h.output().shapes.iter().find_map(|s| match &s.shape {
        Shape::Text(t) if t.galley.text().ends_with(" dB") => {
            Some((t.visual_bounding_rect(), t.galley.rows.len()))
        }
        _ => None,
    })
}

/// The text of the bubble gets wider while a knob turns: it stays on one
/// line, centred under the knob, and inside the window by its edges.
#[test]
fn bubble_stays_on_one_line_in_the_window() {
    let window = egui::Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 870.0));
    for (object, label, param) in [
        ("ember", "DRIVE", "ember_drive"),
        ("forge_a", "GAIN", "a_forge_c3_gain"),
        ("topbar", "VOLUME", "out_volume"),
    ] {
        let mut e = entries();
        e.retain(|(id, ..)| *id != "a_forge_channel" && *id != param);
        e.push(("a_forge_channel", 1.0, 0.0));
        e.push((param, 0.111, 0.5));
        // The window's right edge cuts through the bubble if it may.
        for width in [1200.0, 1130.0] {
            let bridge = WideBridge(FakeBridge::new(&e));
            let boreal = BorealUi::new(
                Box::new(bridge),
                Arc::new(Shared::default()),
                UserSettings::default(),
            )
            .with_settings_path(PathBuf::from("unused.toml"));
            let window = window.with_max_x(width);
            let mut h = Harness::builder()
                .with_size(vec2(1200.0, 870.0))
                .with_step_dt(DT)
                .build_ui_state(|ui, boreal: &mut BorealUi| boreal.ui(ui), boreal);
            h.run_steps(2);
            // Not at once: a window that opens at this size is corrected.
            h.set_size(window.size());
            h.run_steps(2);
            let at = knob_at(object, label);
            h.hover_at(at);
            h.run_steps(3);
            h.drag_at(at);
            h.step();
            let mut widths = Vec::new();
            for i in 1..=60 {
                h.hover_at(at + vec2(0.0, -4.0 * i as f32));
                h.step();
                let (text, lines) = bubble_painted(&h).expect("no bubble");
                assert_eq!(lines, 1, "{label} at step {i}: {text:?}");
                assert!(window.contains_rect(text), "{label} {i}: {text:?}");
                if width == 1200.0 && object != "topbar" {
                    let off = text.center().x - at.x;
                    assert!(off.abs() <= 1.0, "{label} at step {i}: off by {off}");
                }
                widths.push(text.width());
            }
            // The test means something: the text did widen.
            assert!(widths.last().unwrap() > &(widths[0] + 5.0), "{widths:?}");
            h.drop_at(at);
        }
    }
}

#[test]
fn footswitch_toggles() {
    let mut r = rig();
    let ember_led = {
        let o = &Manifest::embedded().objects["ember"];
        let l = o.lamps.iter().find(|l| l.name == "led").unwrap();
        pos2(o.x + l.cx, o.y + l.cy)
    };
    let off_texture = r.lamp_texture(ember_led);

    r.click(hit_at("ember", "footswitch"));
    assert_eq!(r.value("ember_on"), 1.0);
    let calls = r.bridge.calls();
    assert_eq!(
        calls.first(),
        Some(&Call::Begin("ember_on".into())),
        "{calls:?}"
    );
    assert_eq!(
        calls.last(),
        Some(&Call::End("ember_on".into())),
        "{calls:?}"
    );
    let on_texture = r.lamp_texture(ember_led);
    assert_ne!(on_texture, off_texture, "the LED lights");

    r.click(hit_at("ember", "footswitch"));
    assert_eq!(r.value("ember_on"), 0.0);
    assert_eq!(r.lamp_texture(ember_led), off_texture, "and goes out");

    // The LED is the parameter: the host switching it on lights it.
    r.bridge.host_set("ember_on", 1.0);
    r.frames(2);
    assert_eq!(r.lamp_texture(ember_led), on_texture);

    // CLAMP's plate.
    r.bridge.clear_calls();
    r.click(hit_at("clamp", "treadle"));
    assert_eq!(r.value("clamp_on"), 0.0, "was on");
    r.click(hit_at("clamp", "treadle"));
    assert_eq!(r.value("clamp_on"), 1.0);
}

#[test]
fn mini_toggle_flips_eq() {
    let mut r = rig();
    assert_eq!(r.value("a_forge_geq_on"), 1.0);
    r.click(hit_at("forge_a", "eq"));
    assert_eq!(r.value("a_forge_geq_on"), 0.0);
    r.click(hit_at("forge_a", "eq"));
    assert_eq!(r.value("a_forge_geq_on"), 1.0);
}

#[test]
fn channel_buttons_select() {
    let mut r = rig();
    // Channel I: GAIN reads c1.
    assert_eq!(r.knob_frame(knob_at("forge_a", "GAIN")), 13); // round(0.1 · 127)

    r.click(hit_at("forge_a", "chan_2"));
    assert_eq!(r.value("a_forge_channel"), 0.5);
    let calls = r.bridge.calls();
    assert_eq!(
        calls.first(),
        Some(&Call::Begin("a_forge_channel".into())),
        "{calls:?}"
    );
    assert_eq!(sets(&calls), vec![0.5]);
    // The six knobs now read a_forge_c2_*.
    assert_eq!(r.knob_frame(knob_at("forge_a", "GAIN")), 25); // round(0.2 · 127)

    r.click(hit_at("forge_a", "chan_3"));
    assert_eq!(r.value("a_forge_channel"), 1.0);
    assert_eq!(r.knob_frame(knob_at("forge_a", "GAIN")), 89); // round(0.7 · 127)

    // Dragging the GAIN knob now writes the channel's own parameter.
    r.bridge.clear_calls();
    let at = knob_at("forge_a", "GAIN");
    r.hover(at);
    r.press(at);
    r.move_to(at + vec2(0.0, -5.0));
    r.move_to(at + vec2(0.0, -25.0));
    r.release(at + vec2(0.0, -25.0));
    assert!(
        r.bridge
            .calls()
            .iter()
            .all(|c| matches!(c, Call::Begin(i) | Call::Set(i, _) | Call::End(i) if i == "a_forge_c3_gain")),
        "{:?}",
        r.bridge.calls()
    );
    assert!(r.value("a_forge_c3_gain") > 0.7);
}

#[test]
fn eq_slider_drag() {
    let mut r = rig();
    let o = &Manifest::embedded().objects["forge_a"];
    let s = o.sliders.iter().find(|s| s.label == "750").unwrap();
    let (x, top, bottom) = (o.x + s.cx, o.y + s.top, o.y + s.bottom);
    let v = r.value("a_forge_geq_750");
    // The cap sits at its value on the travel.
    let cap = pos2(x, bottom + (top - bottom) * v);
    r.hover(cap);
    r.press(cap);
    r.move_to(cap + vec2(0.0, -5.0));
    // Up to the top stop: maximum.
    r.move_to(pos2(x, top - 30.0));
    assert!(
        (r.value("a_forge_geq_750") - 1.0).abs() < 1e-3,
        "{}",
        r.value("a_forge_geq_750")
    );
    // Down below the bottom: minimum.
    r.move_to(pos2(x, bottom + 30.0));
    assert!(r.value("a_forge_geq_750").abs() < 1e-3);
    // Back to half way.
    r.move_to(pos2(x, (top + bottom) / 2.0));
    assert!(
        (r.value("a_forge_geq_750") - 0.5).abs() < 0.05,
        "{}",
        r.value("a_forge_geq_750")
    );
    r.release(pos2(x, (top + bottom) / 2.0));
    let calls = r.bridge.calls();
    assert_eq!(calls.first(), Some(&Call::Begin("a_forge_geq_750".into())));
    assert_eq!(calls.last(), Some(&Call::End("a_forge_geq_750".into())));
    assert!(calls.iter().all(
        |c| matches!(c, Call::Begin(i) | Call::Set(i, _) | Call::End(i) if i == "a_forge_geq_750")
    ));
}

#[cfg(feature = "snapshots")]
#[test]
fn snapshot_controls_moved() {
    // FORGE on channel III with GAIN at 7, EMBER on, and the bubble on GAIN.
    let mut e = entries();
    e.retain(|(id, ..)| !matches!(*id, "a_forge_channel" | "a_forge_c3_gain" | "ember_on"));
    e.push(("a_forge_channel", 1.0, 0.0));
    e.push(("a_forge_c3_gain", 0.7, 0.5));
    e.push(("ember_on", 1.0, 0.0));
    let bridge = FakeBridge::new(&e);
    let boreal = BorealUi::new(
        Box::new(bridge),
        Arc::new(Shared::default()),
        UserSettings::default(),
    )
    .with_settings_path(PathBuf::from("unused.toml"));
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 870.0))
        .with_pixels_per_point(1.0)
        .wgpu()
        .build_ui_state(|ui, boreal: &mut BorealUi| boreal.ui(ui), boreal);
    h.run_steps(2);
    h.hover_at(knob_at("forge_a", "GAIN"));
    h.run_steps(3);
    h.snapshot("snapshot_controls_moved");
}

#[test]
fn gestures_in_flight_end_when_the_editor_closes() {
    let mut r = rig();
    let at = knob_at("ember", "DRIVE");
    r.hover(at);
    r.press(at);
    r.move_to(at + vec2(0.0, -10.0));
    r.move_to(at + vec2(0.0, -20.0));
    assert!(!r.bridge.calls().contains(&Call::End("ember_drive".into())));

    // The window closes mid-drag: the host gets its `end`, once.
    r.h.state().end_gestures();
    r.h.state().end_gestures();
    let ends = |r: &Rig| {
        r.bridge
            .calls()
            .iter()
            .filter(|c| **c == Call::End("ember_drive".into()))
            .count()
    };
    assert_eq!(ends(&r), 1);
    assert_eq!(
        r.bridge.calls().last(),
        Some(&Call::End("ember_drive".into()))
    );

    // Dropping the interface with a slider drag open does the same.
    r.release(at + vec2(0.0, -20.0));
    r.bridge.clear_calls();
    let bridge = r.bridge.clone();
    let o = &Manifest::embedded().objects["forge_a"];
    let s = o.sliders.iter().find(|s| s.label == "750").unwrap();
    let cap = pos2(o.x + s.cx, o.y + s.bottom);
    r.hover(cap);
    r.press(cap);
    r.move_to(cap + vec2(0.0, -10.0));
    r.move_to(cap + vec2(0.0, -20.0));
    drop(r);
    let calls = bridge.calls();
    let n = |c: Call| calls.iter().filter(|x| **x == c).count();
    assert_eq!(n(Call::Begin("a_forge_geq_750".into())), 1);
    assert_eq!(n(Call::End("a_forge_geq_750".into())), 1);
    assert_eq!(calls.last(), Some(&Call::End("a_forge_geq_750".into())));

    // A finished gesture is not ended again on close.
    let mut r = rig();
    r.click(hit_at("ember", "footswitch"));
    let before = r.bridge.calls();
    r.h.state().end_gestures();
    assert_eq!(r.bridge.calls(), before);
}

/// Only the primary button turns a control: a drag with another button
/// does no gesture at all.
#[test]
fn secondary_and_middle_drags_do_nothing() {
    let o = &Manifest::embedded().objects["forge_a"];
    let s = o.sliders.iter().find(|s| s.label == "750").unwrap();
    let cap = pos2(o.x + s.cx, o.y + s.bottom);
    for button in [egui::PointerButton::Secondary, egui::PointerButton::Middle] {
        for at in [knob_at("ember", "DRIVE"), cap] {
            let mut r = rig();
            r.hover(at);
            let event = |pressed| Event::PointerButton {
                pos: at,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            };
            r.h.event(event(true));
            r.h.step();
            for step in 1..=5 {
                r.move_to(at + vec2(0.0, -10.0 * step as f32));
            }
            r.h.event(event(false));
            r.h.step();
            r.frames(2);
            assert!(
                r.bridge.calls().is_empty(),
                "{button:?}: {:?}",
                r.bridge.calls()
            );
        }
    }
}

/// The wheel at a limit changes nothing and opens no gesture.
#[test]
fn knob_wheel_at_limit_is_silent() {
    let mut e = entries();
    e.retain(|(id, ..)| *id != "ember_drive");
    e.push(("ember_drive", 1.0, 0.5));
    let mut r = rig_with(&e);
    r.hover(knob_at("ember", "DRIVE"));
    r.wheel(1.0);
    r.frames(60);
    assert!(r.bridge.calls().is_empty(), "{:?}", r.bridge.calls());
}

/// A click on the amp's name puts the next amp in its place, and the first
/// one back after the last. Each amp keeps its own controls.
#[test]
fn the_name_changes_the_amp() {
    let mut e = entries();
    e.push(("a_model", 0.0, 0.0));
    e.push(("a_rampart_lead_pre", 0.8, 0.6));
    e.push(("a_rampart_channel", 1.0, 1.0));
    e.push(("a_rampart_crunch", 0.0, 1.0));
    e.push(("a_rampart_bright", 0.0, 0.0));
    e.push(("a_regent_lead_on", 1.0, 1.0));
    e.push(("a_regent_geq_on", 1.0, 1.0));
    e.push(("a_regent_bright", 0.0, 0.0));
    e.push(("a_regent_shift", 0.0, 0.0));
    e.push(("a_regent_deep", 0.0, 0.0));
    e.push(("a_regent_lead_master", 0.5, 0.5));
    e.push(("a_sovereign_input", 1.0, 1.0));
    e.push(("a_sovereign_gain", 0.7, 0.7));
    let mut r = rig_with(&e);
    r.click(hit_at("forge_a", "name"));
    assert!((r.value("a_model") - 1.0 / 3.0).abs() < 1e-6);
    assert_eq!(
        r.bridge.calls().first(),
        Some(&Call::Begin("a_model".into()))
    );
    assert_eq!(r.knob_frame(knob_at("rampart_a", "LEAD PRE")), 102); // round(0.8 · 127)

    // RAMPART's switches, where FORGE has nothing or something else.
    for (hit, id, before) in [
        ("channel", "a_rampart_channel", 1.0),
        ("crunch", "a_rampart_crunch", 0.0),
        ("bright", "a_rampart_bright", 0.0),
    ] {
        assert_eq!(r.value(id), before, "{id}");
        r.click(hit_at("rampart_a", hit));
        assert_eq!(r.value(id), 1.0 - before, "{id}");
    }
    assert_eq!(r.value("a_forge_channel"), 0.0, "FORGE is untouched");

    r.click(hit_at("rampart_a", "name"));
    assert!((r.value("a_model") - 2.0 / 3.0).abs() < 1e-6);
    // REGENT's switches, and the words under the knobs that pull.
    for (hit, id) in [
        ("mode", "a_regent_lead_on"),
        ("eq", "a_regent_geq_on"),
        ("bright", "a_regent_bright"),
        ("shift", "a_regent_shift"),
        ("deep", "a_regent_deep"),
    ] {
        let before = r.value(id);
        r.click(hit_at("regent_a", hit));
        assert_eq!(r.value(id), 1.0 - before, "{id}");
    }
    assert_eq!(r.value("a_rampart_bright"), 1.0, "RAMPART is untouched");
    assert_eq!(r.knob_frame(knob_at("regent_a", "LEAD MASTER")), 64); // round(0.5 · 127)

    r.click(hit_at("regent_a", "name"));
    assert_eq!(r.value("a_model"), 1.0);
    // SOVEREIGN's inputs: the cable goes where the click is, and stays there.
    for (hit, plugged) in [("jack_2", 0.0), ("jack_2", 0.0), ("jack_1", 1.0)] {
        r.click(hit_at("sovereign_a", hit));
        assert_eq!(r.value("a_sovereign_input"), plugged, "{hit}");
    }
    assert_eq!(r.knob_frame(knob_at("sovereign_a", "GAIN")), 89); // round(0.7 · 127)

    r.click(hit_at("sovereign_a", "name"));
    assert_eq!(r.value("a_model"), 0.0);
    assert_eq!(r.knob_frame(knob_at("forge_a", "GAIN")), 13);
}
