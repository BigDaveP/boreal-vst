//! The window's layers, painted in the order of `tools/art/window3.py`:
//! the floor and its pedals, the stage with FORGE and its cabinet, the
//! cables over them and the microphone, and the top bar over everything.

pub mod atelier;
pub mod audio;
pub mod browser;
pub mod cab;
pub mod cables;
pub mod floor;
pub mod glyphs;
pub mod live_tuner;
pub mod settings;
pub mod stage;
pub mod topbar;
pub mod tuner;
pub mod workshop_pedal;

use crate::assets::{self, Assets, Object};
use crate::board::{Board, Guest};
use crate::bridge::Bridge;
use crate::catalog::{self, Entry};
use crate::shared::Shared;
use crate::tuner_logic::Press;
use crate::vfd;
use crate::widgets::{ChannelButtons, EqSlider, Knob, Switch, is_on, model, set_once};
use egui::{
    Color32, CursorIcon, Id, Painter, PointerButton, Pos2, Rect, Sense, Stroke, Ui, Vec2,
    WidgetInfo, accesskit::Role, pos2, vec2,
};

/// Every object of the scene, in painting order. The TN-1 is on the floor,
/// at the head of the board; its big view ([`VIEWS`]) is not part of the
/// scene.
pub const OBJECTS: &[&str] = &[
    "floor",
    "tn1",
    "clamp",
    "ember",
    "stage",
    "cab_a",
    cab::OBJECT,
    "forge_a",
    cables::OBJECT,
    "topbar",
    live_tuner::OBJECT,
    "vu_in",
    "vu_out",
];

/// Objects drawn over the scene when they are open: the TN-1 in full, and
/// the settings panel with its displays.
pub const VIEWS: &[&str] = &[
    tuner::OBJECT,
    settings::OBJECT,
    settings::VFD_CAL,
    settings::VFD_A4,
    settings::VFD_VU,
];

/// The pedals that a new project's board does not have.
pub const PEDALS_OFF: &[&str] = &["rime", "whorl", "wake"];

/// The amps that a new project does not play: they take FORGE's place.
pub const AMPS_OFF: &[&str] = &["rampart_a", "regent_a", "sovereign_a"];

/// REGENT's knobs that pull out, by the word under them: a lamp shows them
/// out, a click on the word moves them.
const PULLS: [&str; 3] = ["bright", "shift", "deep"];

/// SOVEREIGN's two inputs: a click on one plugs the guitar in there.
const JACK_I: &str = "jack_1";
const JACK_II: &str = "jack_2";

/// Every object the window draws: [`OBJECTS`], [`VIEWS`], [`PEDALS_OFF`],
/// then [`AMPS_OFF`].
pub fn all_objects() -> impl Iterator<Item = &'static str> {
    OBJECTS
        .iter()
        .chain(VIEWS)
        .chain(PEDALS_OFF)
        .chain(AMPS_OFF)
        .copied()
}

/// What a frame of the scene is painted with.
pub struct Scene<'a> {
    /// Where the controls take their input.
    pub ui: &'a Ui,
    pub painter: &'a Painter,
    pub assets: &'a Assets,
    pub bridge: &'a dyn Bridge,
    /// The tuner's open flag lives here (`tuner_open`).
    pub shared: &'a Shared,
    /// The window's top left corner on screen.
    pub origin: Pos2,
    pub catalog: &'a [Entry],
    /// The board that is shown.
    pub board: &'a Board,
}

/// Positions of the VU needles, 0..1 of their travel.
#[derive(Clone, Copy, Debug)]
pub struct Meters {
    pub vu_in: f32,
    pub vu_out: f32,
}

/// What the scene took this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Painted {
    pub bar: topbar::Done,
    pub floor: floor::Done,
    pub browser: Option<browser::Action>,
    pub atelier: Option<atelier::Action>,
}

/// What takes the place of the floor and the amp.
pub enum Page<'a> {
    Floor,
    Browser(&'a mut browser::Browser, &'a browser::Look<'a>),
    Atelier(&'a mut crate::atelier::Atelier, &'a atelier::Look<'a>),
}

/// The whole window, back to front: the board and the amp, or the `page`
/// in their place, then the top bar with `vfd_text` on its display.
pub fn paint(
    scene: &Scene,
    meters: Meters,
    vfd_text: &str,
    look: &floor::Look,
    page: Page,
) -> Painted {
    let mut painted = Painted::default();
    match page {
        Page::Browser(browser, look) => painted.browser = browser::show(scene, browser, look),
        Page::Atelier(atelier, look) => painted.atelier = atelier::show(scene, atelier, look),
        Page::Floor => {
            painted.floor = floor::paint_pedals(scene, look);
            stage::paint(scene, look.floor);
            floor::paint_cables(scene, look.floor);
            cab::paint_mic(scene);
        }
    }
    painted.bar = topbar::paint(scene, meters, vfd_text, look.lights.reading.as_ref());
    painted
}

/// The parameter behind a control: a knob or slider by its label, a lamp
/// or toggle by its name. FORGE's six large knobs show `channel` (1..3).
pub fn param(object: &str, control: &str, channel: usize) -> Option<&'static str> {
    let ch = channel.clamp(1, 3) - 1;
    Some(match (object, control) {
        ("topbar", "VOLUME") => "out_volume",
        ("clamp", "THRESH") => "clamp_thresh",
        ("clamp", "DECAY") => "clamp_decay",
        ("clamp", "led") => "clamp_on",
        ("clamp", "treadle") => "clamp_on",
        ("ember", "DRIVE") => "ember_drive",
        ("ember", "TONE") => "ember_tone",
        ("ember", "LEVEL") => "ember_level",
        ("ember", "led") => "ember_on",
        ("ember", "footswitch") => "ember_on",
        ("rime", "RATE") => "rime_rate",
        ("rime", "DEPTH") => "rime_depth",
        ("rime", "MIX") => "rime_mix",
        ("whorl", "RATE") => "whorl_rate",
        ("whorl", "DEPTH") => "whorl_depth",
        ("whorl", "FEEDBACK") => "whorl_feedback",
        ("wake", "RATE") => "wake_rate",
        ("wake", "DEPTH") => "wake_depth",
        ("wake", "REGEN") => "wake_regen",
        ("wake", "MIX") => "wake_mix",
        ("rime", "led" | "footswitch") => "rime_on",
        ("whorl", "led" | "footswitch") => "whorl_on",
        ("wake", "led" | "treadle") => "wake_on",
        ("forge_a", "GAIN") => ["a_forge_c1_gain", "a_forge_c2_gain", "a_forge_c3_gain"][ch],
        ("forge_a", "BASS") => ["a_forge_c1_bass", "a_forge_c2_bass", "a_forge_c3_bass"][ch],
        ("forge_a", "MID") => ["a_forge_c1_mid", "a_forge_c2_mid", "a_forge_c3_mid"][ch],
        ("forge_a", "TREBLE") => [
            "a_forge_c1_treble",
            "a_forge_c2_treble",
            "a_forge_c3_treble",
        ][ch],
        ("forge_a", "PRES") => [
            "a_forge_c1_presence",
            "a_forge_c2_presence",
            "a_forge_c3_presence",
        ][ch],
        ("forge_a", "MASTER") => [
            "a_forge_c1_master",
            "a_forge_c2_master",
            "a_forge_c3_master",
        ][ch],
        ("forge_a", "RES") => "a_forge_resonance",
        ("forge_a", "chan_1" | "chan_2" | "chan_3") => "a_forge_channel",
        ("forge_a", "eq") => "a_forge_geq_on",
        ("forge_a", "80") => "a_forge_geq_80",
        ("forge_a", "240") => "a_forge_geq_240",
        ("forge_a", "750") => "a_forge_geq_750",
        ("forge_a", "2.2K") => "a_forge_geq_2200",
        ("forge_a", "6.6K") => "a_forge_geq_6600",
        ("forge_a" | "rampart_a" | "regent_a" | "sovereign_a", "name") => model::PARAM,
        ("rampart_a", "channel") => "a_rampart_channel",
        ("rampart_a", "RHYTHM PRE") => "a_rampart_rhythm_pre",
        ("rampart_a", "RHYTHM POST") => "a_rampart_rhythm_post",
        ("rampart_a", "crunch") => "a_rampart_crunch",
        ("rampart_a", "bright") => "a_rampart_bright",
        ("rampart_a", "LEAD PRE") => "a_rampart_lead_pre",
        ("rampart_a", "LEAD POST") => "a_rampart_lead_post",
        ("rampart_a", "LOW") => "a_rampart_low",
        ("rampart_a", "MID") => "a_rampart_mid",
        ("rampart_a", "HIGH") => "a_rampart_high",
        ("rampart_a", "RES") => "a_rampart_resonance",
        ("rampart_a", "PRES") => "a_rampart_presence",
        ("regent_a", "mode") => "a_regent_lead_on",
        ("regent_a", "VOLUME") => "a_regent_volume",
        ("regent_a", "TREBLE") => "a_regent_treble",
        ("regent_a", "BASS") => "a_regent_bass",
        ("regent_a", "MIDDLE") => "a_regent_middle",
        ("regent_a", "MASTER") => "a_regent_master",
        ("regent_a", "LEAD DRIVE") => "a_regent_lead_drive",
        ("regent_a", "LEAD MASTER") => "a_regent_lead_master",
        ("regent_a", "PRES") => "a_regent_presence",
        ("regent_a", "bright") => "a_regent_bright",
        ("regent_a", "shift") => "a_regent_shift",
        ("regent_a", "deep") => "a_regent_deep",
        ("regent_a", "eq") => "a_regent_geq_on",
        ("regent_a", "80") => "a_regent_geq_80",
        ("regent_a", "240") => "a_regent_geq_240",
        ("regent_a", "750") => "a_regent_geq_750",
        ("regent_a", "2.2K") => "a_regent_geq_2200",
        ("regent_a", "6.6K") => "a_regent_geq_6600",
        ("sovereign_a", JACK_I | JACK_II) => "a_sovereign_input",
        ("sovereign_a", "GAIN") => "a_sovereign_gain",
        ("sovereign_a", "MASTER") => "a_sovereign_master",
        ("sovereign_a", "BASS") => "a_sovereign_bass",
        ("sovereign_a", "MIDDLE") => "a_sovereign_middle",
        ("sovereign_a", "TREBLE") => "a_sovereign_treble",
        ("sovereign_a", "PRESENCE") => "a_sovereign_presence",
        _ => return None,
    })
}

/// A knob's grab zone is its filmstrip cell shrunk by this much on each
/// side, so that neighbouring knobs never overlap.
const KNOB_HIT_INSET: f32 = 2.0;

/// The grab zone of `knob`, whose filmstrip has cells of `cell` pixels:
/// relative to its object, like the manifest's.
pub fn knob_zone(knob: &assets::Knob, cell: Vec2) -> Rect {
    Rect::from_center_size(pos2(knob.cx, knob.cy), cell).shrink(KNOB_HIT_INSET)
}

/// The grab zone of `slider`, whose cap is `cap` pixels: the cap's whole
/// travel, relative to its object.
pub fn slider_zone(slider: &assets::Slider, cap: Vec2) -> Rect {
    Rect::from_x_y_ranges(slider.cx..=slider.cx, slider.top..=slider.bottom).expand2(cap / 2.0)
}

/// One object of the manifest, placed on screen.
pub struct Placed<'a> {
    pub scene: &'a Scene<'a>,
    name: &'static str,
    pub object: &'static Object,
    /// The object's top left corner on screen.
    pub at: Pos2,
    /// How large it is drawn; 1 is its own size.
    pub zoom: f32,
}

impl<'a> Scene<'a> {
    /// The pedal `id` of the catalogue.
    pub fn pedal(&self, id: &str) -> Option<&'a Entry> {
        catalog::entry(self.catalog, id)
    }

    /// The pedal `id` of L'atelier, and whether it is on its seat: its
    /// parameters turn it. The board's own version comes first.
    pub fn guest(&self, id: &str) -> Option<(&'a Guest, bool)> {
        let seated = self.board.guest(id).map(|g| (g, true));
        seated.or_else(|| Some((self.pedal(id)?.guest.as_ref()?, false)))
    }

    pub fn object(&'a self, name: &'static str) -> Placed<'a> {
        let object = self.assets.object(name);
        Placed {
            scene: self,
            name,
            object,
            at: self.origin + object.origin(),
            zoom: 1.0,
        }
    }

    /// The object `name` with its top left corner at `at` in the window,
    /// drawn `zoom` times its size.
    pub fn object_at(&'a self, name: &'static str, at: Pos2, zoom: f32) -> Placed<'a> {
        Placed {
            at: self.origin + at.to_vec2(),
            zoom,
            ..self.object(name)
        }
    }
}

impl Placed<'_> {
    fn point(&self, x: f32, y: f32) -> Pos2 {
        self.at + vec2(x, y) * self.zoom
    }

    /// The value of a control's parameter; 0 for a control without one.
    fn value(&self, control: &str, channel: usize) -> f32 {
        param(self.name, control, channel).map_or(0.0, |id| self.scene.bridge.normalized(id))
    }

    /// The click zone `name` of the object, on screen.
    fn hit(&self, name: &str) -> Option<Rect> {
        let hit = self.object.hits.iter().find(|h| h.name == name)?;
        let [x, y, w, h] = hit.rect;
        Some(Rect::from_min_size(
            self.point(x, y),
            vec2(w, h) * self.zoom,
        ))
    }

    fn id(&self, kind: &str, name: &str) -> Id {
        Id::unique((self.name, kind, name))
    }

    /// The primary button's press on the click zone `name` this frame.
    pub fn press(&self, name: &str) -> Press {
        let Some(rect) = self.hit(name) else {
            return Press::default();
        };
        let ui = self.scene.ui;
        let r = ui
            .interact(rect, self.id("zone", name), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::PointingHand);
        let (down, released) = ui.input(|i| {
            (
                i.pointer.button_down(PointerButton::Primary),
                i.pointer.button_released(PointerButton::Primary),
            )
        });
        Press {
            down: down && r.is_pointer_button_down_on(),
            over: r.contains_pointer(),
            released_over: released && r.contains_pointer(),
            clicked: r.clicked(),
        }
    }

    /// A click (primary button) in the click zone `name` this frame.
    pub fn clicked(&self, name: &str) -> bool {
        self.hit(name).is_some_and(|rect| {
            self.scene
                .ui
                .interact(rect, self.id("zone", name), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
        })
    }

    /// A click on the amp's name this frame.
    pub fn name_clicked(&self) -> bool {
        let Some(rect) = self.hit("name") else {
            return false;
        };
        let name = model::AMPS.iter().find(|(o, _)| *o == self.name);
        let r = (self.scene.ui).interact(rect, self.id("zone", "name"), Sense::click());
        r.widget_info(|| {
            WidgetInfo::labeled(Role::Button, true, name.map_or(self.name, |(_, n)| n))
        });
        r.on_hover_cursor(CursorIcon::PointingHand).clicked()
    }

    /// The pedal's footswitch or treadle: a click flips its on/off
    /// parameter. Run it before the LED is drawn.
    pub fn pedal_switch(&self) {
        for hit in &self.object.hits {
            if !matches!(hit.name.as_str(), "footswitch" | "treadle") {
                continue;
            }
            let (Some(param), Some(rect)) = (param(self.name, &hit.name, 1), self.hit(&hit.name))
            else {
                continue;
            };
            let id = self.id("switch", &hit.name);
            Switch { id, param, rect }.show(self.scene.ui, self.scene.bridge);
        }
    }

    /// FORGE's I / II / III.
    pub fn channel_buttons(&self) {
        let buttons = (1..=3)
            .filter_map(|n| {
                let name = format!("chan_{n}");
                Some((self.id("channel", &name), self.hit(&name)?, n))
            })
            .collect();
        ChannelButtons { buttons }.show(self.scene.ui, self.scene.bridge);
    }

    /// The knobs that pull out: a click on the word under one moves it.
    pub fn pulls(&self) {
        for lamp in &self.object.lamps {
            let name = lamp.name.as_str();
            if !PULLS.contains(&name) {
                continue;
            }
            if let (Some(param), Some(rect)) = (param(self.name, name, 1), self.hit(name)) {
                let id = self.id("pull", name);
                Switch { id, param, rect }.show(self.scene.ui, self.scene.bridge);
            }
        }
    }

    /// The inputs of an amp that has two: a click on the free one moves the
    /// guitar's cable there.
    pub fn inputs(&self) {
        for (name, value) in [(JACK_I, 1.0), (JACK_II, 0.0)] {
            if let Some(param) = param(self.name, name, 1).filter(|_| self.clicked(name)) {
                set_once(self.scene.bridge, param, value);
            }
        }
    }

    /// The centre of the input the guitar is plugged in, on screen, and
    /// whether that is the second one.
    pub fn input(&self) -> (Pos2, bool) {
        let second = self.hit(JACK_II).filter(|_| !is_on(self.value(JACK_II, 1)));
        if let Some(rect) = second {
            return (rect.center(), true);
        }
        let [x, y] = self.object.input.unwrap_or_default();
        (self.point(x, y), false)
    }

    /// Shadow, then body.
    pub fn body(&self) {
        self.shadow();
        self.image(&self.object.image, self.at);
    }

    pub fn shadow(&self) {
        if let Some(shadow) = &self.object.shadow {
            self.image(&shadow.image, self.point(shadow.dx, shadow.dy));
        }
    }

    /// Image `name`, its top left corner at `at` on screen.
    fn image(&self, name: &str, at: Pos2) {
        if let Some(image) = self.scene.assets.image(name) {
            self.centred(name, at + image.size * self.zoom / 2.0);
        } else {
            debug_assert!(false, "image {name:?} not loaded");
        }
    }

    /// Image `name` centred on `center` on screen.
    fn centred(&self, name: &str, center: Pos2) {
        let Scene {
            assets, painter, ..
        } = self.scene;
        if self.zoom == 1.0 {
            assets.paint_centred(painter, name, center);
        } else {
            assets.paint_centred_with(painter, name, center, self.zoom, Color32::WHITE);
        }
    }

    /// Each lamp lit or dark as `on(name)` says.
    pub fn lamps(&self, on: impl Fn(&str) -> bool) {
        for lamp in &self.object.lamps {
            let image = if on(&lamp.name) {
                Some(&lamp.on)
            } else {
                lamp.off.as_ref()
            };
            if let Some(image) = image {
                let center = self.point(lamp.cx, lamp.cy);
                self.centred(image, center);
            }
        }
    }

    /// Lamps that show their parameter (a pedal's LED).
    pub fn lamps_from_params(&self) {
        self.lamps(|name| is_on(self.value(name, 1)));
    }

    /// Each knob, turned by the user, then at its parameter's value.
    pub fn knobs(&self, channel: usize) {
        for knob in &self.object.knobs {
            if let (Some(param), Some(strip)) = (
                param(self.name, &knob.label, channel),
                self.scene.assets.filmstrip(&knob.filmstrip),
            ) {
                let zone = knob_zone(knob, strip.cell);
                let rect = Rect::from_min_size(
                    self.point(zone.left(), zone.top()),
                    zone.size() * self.zoom,
                );
                let id = self.id("knob", &knob.label);
                Knob { id, param, rect }.show(self.scene.ui, self.scene.bridge);
            }
        }
        self.knobs_at_rest(channel);
    }

    /// Each knob at its parameter's value; none can be turned.
    pub fn knobs_at_rest(&self, channel: usize) {
        for knob in &self.object.knobs {
            let center = self.point(knob.cx, knob.cy);
            let v = self.value(&knob.label, channel);
            self.scene.assets.paint_frame(
                self.scene.painter,
                &knob.filmstrip,
                center,
                v,
                self.zoom,
            );
        }
    }

    /// Each toggle, flipped by a click in its zone, up when its parameter
    /// is on.
    pub fn toggles(&self) {
        for toggle in &self.object.toggles {
            if let (Some(param), Some(rect)) =
                (param(self.name, &toggle.name, 1), self.hit(&toggle.name))
            {
                let id = self.id("toggle", &toggle.name);
                Switch { id, param, rect }.show(self.scene.ui, self.scene.bridge);
            }
        }
        self.toggles_at_rest();
    }

    /// Each toggle as its parameter says; none can be flipped.
    pub fn toggles_at_rest(&self) {
        for toggle in &self.object.toggles {
            let up = is_on(self.value(&toggle.name, 1));
            let image = if up { &toggle.up } else { &toggle.down };
            self.centred(image, self.point(toggle.cx, toggle.cy));
        }
    }

    /// Each slider, dragged by its cap, then the cap at its parameter's
    /// height.
    pub fn sliders(&self) {
        for slider in &self.object.sliders {
            if let (Some(param), Some(cap)) = (
                param(self.name, &slider.label, 1),
                self.scene.assets.image(&slider.cap),
            ) {
                let bottom = self.at.y + slider.bottom;
                let top = self.at.y + slider.top;
                let rect = slider_zone(slider, cap.size).translate(self.at.to_vec2());
                let id = self.id("slider", &slider.label);
                EqSlider {
                    id,
                    param,
                    rect,
                    bottom,
                    top,
                }
                .show(self.scene.ui, self.scene.bridge);
            }
            let v = self.value(&slider.label, 1).clamp(0.0, 1.0);
            let y = slider.bottom + (slider.top - slider.bottom) * v;
            let center = self.point(slider.cx, y);
            self.scene
                .assets
                .paint_centred(self.scene.painter, &slider.cap, center);
        }
    }

    /// The needle at `pos` (0..1 of its travel), clipped to its window.
    pub fn needle(&self, pos: f32) {
        let Some(n) = &self.object.needle else {
            debug_assert!(false, "{} has no needle", self.name);
            return;
        };
        let deg = n.from_deg + (n.to_deg - n.from_deg) * pos;
        let (sin, cos) = deg.to_radians().sin_cos();
        let pivot = self.point(n.cx, n.cy);
        let tip = pivot + n.length * vec2(sin, -cos);
        let [x, y, w, h] = n.clip;
        let clip = Rect::from_min_size(self.point(x, y), vec2(w, h));
        let painter = self
            .scene
            .painter
            .with_clip_rect(clip.intersect(self.scene.painter.clip_rect()));
        painter.line_segment([pivot, tip], Stroke::new(n.width, n.color));
    }

    /// `text` on the object's dot-matrix display, if it has one.
    pub fn display(&self, text: &str) {
        if let Some(layout) = &self.object.vfd {
            let glow = self.scene.assets.vfd_glow(layout);
            vfd::draw(self.scene.painter, self.at, layout, glow, text);
        }
    }

    /// The images laid over the live content.
    pub fn overlays(&self) {
        for overlay in &self.object.overlays {
            let at = self.point(overlay.x, overlay.y);
            self.scene
                .assets
                .paint(self.scene.painter, &overlay.image, at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::Manifest;

    /// Every knob, slider, toggle and pedal LED of the scene shows a
    /// parameter, on each FORGE channel.
    #[test]
    fn every_control_has_a_parameter() {
        let manifest = Manifest::embedded();
        for name in all_objects() {
            let o = &manifest.objects[name];
            let controls = o
                .knobs
                .iter()
                .map(|k| k.label.as_str())
                .chain(o.sliders.iter().map(|s| s.label.as_str()))
                .chain(o.toggles.iter().map(|t| t.name.as_str()))
                .chain(
                    o.lamps
                        .iter()
                        .filter(|l| l.name == "led")
                        .map(|l| l.name.as_str()),
                );
            for control in controls {
                for channel in 1..=3 {
                    assert!(param(name, control, channel).is_some(), "{name}: {control}");
                }
            }
        }
        // Every zone that acts has a parameter.
        for (name, hit) in [
            ("clamp", "treadle"),
            ("ember", "footswitch"),
            ("rime", "footswitch"),
            ("whorl", "footswitch"),
            ("wake", "treadle"),
            ("forge_a", "eq"),
            ("forge_a", "chan_1"),
            ("forge_a", "chan_3"),
            ("forge_a", "name"),
            ("rampart_a", "name"),
            ("rampart_a", "channel"),
            ("rampart_a", "crunch"),
            ("rampart_a", "bright"),
            ("regent_a", "name"),
            ("regent_a", "mode"),
            ("regent_a", "eq"),
            ("regent_a", "bright"),
            ("regent_a", "shift"),
            ("regent_a", "deep"),
            ("sovereign_a", "name"),
            ("sovereign_a", JACK_I),
            ("sovereign_a", JACK_II),
        ] {
            assert!(param(name, hit, 1).is_some(), "{name}: {hit}");
            assert!(manifest.objects[name].hits.iter().any(|h| h.name == hit));
        }
        assert_eq!(param("forge_a", "GAIN", 3), Some("a_forge_c3_gain"));
        assert_eq!(param("forge_a", "PRES", 2), Some("a_forge_c2_presence"));
        assert_eq!(param("forge_a", "RES", 2), Some("a_forge_resonance"));
    }

    /// The knobs' grab zones never overlap, so a press always picks one knob.
    #[test]
    fn knob_zones_are_apart() {
        let manifest = Manifest::embedded();
        for name in all_objects() {
            let o = &manifest.objects[name];
            let zones: Vec<Rect> = o
                .knobs
                .iter()
                .map(|k| {
                    let [w, h] = manifest.filmstrips[&k.filmstrip].cell;
                    knob_zone(k, vec2(w as f32, h as f32))
                })
                .collect();
            for (i, a) in zones.iter().enumerate() {
                for b in &zones[i + 1..] {
                    assert!(!a.intersects(*b), "{name}: {a:?} and {b:?}");
                }
            }
        }
    }

    #[test]
    fn objects_exist() {
        let manifest = Manifest::embedded();
        for name in all_objects() {
            assert!(manifest.objects.contains_key(name), "{name}");
        }
        assert!(!OBJECTS.contains(&"tuner"));
        assert!(!OBJECTS.contains(&tuner::OBJECT), "drawn only when open");
        assert!(!OBJECTS.contains(&settings::OBJECT), "drawn only when open");
        assert_eq!(
            all_objects().count(),
            OBJECTS.len() + VIEWS.len() + PEDALS_OFF.len() + AMPS_OFF.len()
        );
    }
}
