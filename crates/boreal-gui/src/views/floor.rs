//! The floor: the rails, and the pedals of the board in the order of the
//! signal, wherever [`Floor`] puts them. The TN-1's cable leaves from its
//! OUTPUT or its BYPASS jack (rule R42): a click on a jack moves it there.
//! A pedal is moved by its box.

use super::browser::{INK_200, LINE_CONTROL, either, text};
use super::workshop_pedal::{self, Stands};
use super::{Placed, Scene, cables, tuner};
use crate::app::{MEDIUM, SEMI_BOLD};
use crate::board::{Part, TN1};
use crate::catalog::Entry;
use crate::i18n::{Lang, Text, tr};
use crate::layout::{Floor, PEDAL, Spot};
use crate::tuner_logic::{Lights, TunerOutput};
use crate::widgets::{is_on, set_once};
use egui::{
    Align2, Color32, CursorIcon, Id, Pos2, Rect, Sense, Stroke, StrokeKind, WidgetInfo,
    accesskit::Role, pos2,
};
use std::sync::atomic::Ordering;

/// The TN-1's output jacks, by zone.
const JACKS: [(&str, TunerOutput); 2] = [
    ("jack_output", TunerOutput::Output),
    ("jack_bypass", TunerOutput::Bypass),
];

/// The button that opens the browser, in the window.
pub const ADD: Rect = Rect {
    min: pos2(1026.0, 66.0),
    max: pos2(1182.0, 96.0),
};

/// The button that opens L'atelier, on its left.
pub const WORKSHOP: Rect = Rect {
    min: pos2(930.0, 66.0),
    max: pos2(1014.0, 96.0),
};

/// Where the pedals after the amp are plugged in, beside it.
pub const ROUTING: Rect = Rect {
    min: pos2(638.0, 66.0),
    max: pos2(918.0, 96.0),
};

/// The board as this frame shows it.
pub struct Look<'a> {
    pub floor: &'a Floor,
    /// The pedal the player holds, wherever the pointer is.
    pub held: Option<&'a str>,
    pub lights: &'a Lights,
    pub lang: Lang,
}

/// What the player did on the floor.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Done {
    /// A TN-1 output jack was clicked.
    pub jack: Option<TunerOutput>,
    /// This pedal was picked up.
    pub grab: Option<&'static str>,
    pub browse: bool,
    /// L'atelier, please.
    pub workshop: bool,
}

/// The floor, the cables on it, then the pedals. A click on the TN-1's
/// pedal opens the tuner.
pub fn paint_pedals(scene: &Scene, look: &Look) -> Done {
    scene.object("floor").body();
    let Floor {
        ref spots, zoom, ..
    } = *look.floor;
    let bypass = scene.shared.tuner_bypass.load(Ordering::Relaxed);
    cables::on_floor(scene, spots, zoom, bypass);
    let mut done = Done::default();
    for spot in spots {
        if look.held == Some(spot.pedal.as_str()) {
            empty_place(scene, spot.rect, zoom);
            continue;
        }
        let Some(entry) = scene.pedal(&spot.pedal) else {
            unknown(scene, spot, zoom);
            continue;
        };
        if entry.id == TN1 {
            let pedal = scene.object_at(entry.object, spot.rect.min, zoom);
            done.jack = tuner_pedal(scene, &pedal).or(done.jack);
        } else if grabbed(scene, spot.rect, Id::unique(("floor", entry.id))) {
            done.grab = Some(entry.id);
        }
        paint(scene, entry, spot.rect.min, zoom, look.lights, true);
    }
    cables::plugs(scene, spots, zoom, bypass);
    routing(scene, look);
    done.browse = corner_button(scene, ADD, "add_pedal", tr(Text::AddPedal, look.lang));
    done.workshop = corner_button(scene, WORKSHOP, "workshop", tr(Text::Workshop, look.lang));
    done
}

/// The cables over the stage.
pub fn paint_cables(scene: &Scene, floor: &Floor) {
    let bypass = scene.shared.tuner_bypass.load(Ordering::Relaxed);
    cables::over_stage(scene, floor, bypass);
}

/// A drag of the box at `rect` started. Run before the pedal's controls,
/// which are over it.
fn grabbed(scene: &Scene, rect: Rect, id: Id) -> bool {
    scene
        .ui
        .interact(rect.translate(scene.origin.to_vec2()), id, Sense::drag())
        .on_hover_cursor(CursorIcon::Grab)
        .drag_started_by(egui::PointerButton::Primary)
}

/// The TN-1's clicks: its box opens the tuner, its jacks take the cable.
fn tuner_pedal(scene: &Scene, tn1: &Placed) -> Option<TunerOutput> {
    if tn1.clicked("pedal") {
        scene.shared.tuner_open.store(true, Ordering::Relaxed);
    }
    let mut jack = None;
    for (zone, output) in JACKS {
        if tn1.clicked(zone) {
            jack = Some(output);
        }
    }
    jack
}

/// The pedal `entry` as it is now, its top left corner at `at` in the
/// window; its knobs and its switch work if `live`.
/// The TN-1 shows `lights`, as its big view does, while there is a reading
/// or the tuner is open, and is dark otherwise.
pub fn paint(scene: &Scene, entry: &Entry, at: Pos2, zoom: f32, lights: &Lights, live: bool) {
    let id = entry.id;
    if let Some((guest, seated)) = scene.guest(id) {
        let rect = Rect::from_min_size(at + scene.origin.to_vec2(), PEDAL * zoom);
        if live && seated {
            workshop_pedal::play(scene, guest, rect);
        }
        let stands = if seated {
            Stands::seated(scene, guest)
        } else {
            Stands::kept(guest)
        };
        workshop_pedal::paint(scene, &stands, rect);
        return;
    }
    let pedal = scene.object_at(entry.object, at, zoom);
    if live && id != TN1 {
        pedal.pedal_switch();
    }
    pedal.body();
    if id == TN1 {
        let open = pedal.scene.shared.tuner_open.load(Ordering::Relaxed);
        let on = open || lights.reading.is_some();
        pedal.lamps(|name| on && tuner::lit(name, lights));
    } else {
        pedal.lamps_from_params();
        if live {
            pedal.knobs(1);
        } else {
            pedal.knobs_at_rest(1);
        }
    }
}

/// Where the held pedal would land.
pub fn empty_place(scene: &Scene, rect: Rect, zoom: f32) {
    let rect = rect.translate(scene.origin.to_vec2());
    let radius = 8.0 * zoom;
    let fill = Color32::from_black_alpha(110);
    scene.painter.rect_filled(rect, radius, fill);
    let edge = Stroke::new(1.5, super::settings::EMBER_500);
    let kind = StrokeKind::Inside;
    scene.painter.rect_stroke(rect, radius, edge, kind);
}

/// A pedal of a later version: it keeps its place and lets the sound
/// through.
pub fn unknown(scene: &Scene, spot: &Spot, zoom: f32) {
    let rect = spot.rect.translate(scene.origin.to_vec2());
    let fill = Color32::from_rgb(0x2a, 0x2f, 0x37);
    scene.painter.rect_filled(rect, 8.0 * zoom, fill);
    let at = rect.center();
    text(
        scene,
        at,
        Align2::CENTER_CENTER,
        "?",
        48.0 * zoom,
        MEDIUM,
        INK_200,
    );
}

/// The amp's effects loop, or the microphone's cable: a choice there is once
/// a pedal is after the amp.
fn routing(scene: &Scene, look: &Look) {
    if !look.floor.spots.iter().any(|s| s.place.part == Part::After) {
        return;
    }
    let rect = ROUTING.translate(scene.origin.to_vec2());
    let labels = [Text::InLoop, Text::AfterMic].map(|t| tr(t, look.lang));
    let looped = is_on(scene.bridge.normalized(cables::LOOP));
    let now = usize::from(!looped);
    if let Some(i) = either(scene, "routing", rect, labels, now, 14.0)
        && i != now
    {
        set_once(scene.bridge, cables::LOOP, if i == 0 { 1.0 } else { 0.0 });
    }
}

fn corner_button(scene: &Scene, rect: Rect, id: &str, label: &str) -> bool {
    let rect = rect.translate(scene.origin.to_vec2());
    let r = scene
        .ui
        .interact(rect, Id::unique(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    let lit = r.hovered() || r.has_focus();
    let fill = if lit {
        Color32::from_rgb(0x28, 0x30, 0x3c)
    } else {
        Color32::from_rgb(0x15, 0x1b, 0x24)
    };
    let p = scene.painter;
    p.rect_filled(rect, 5.0, fill);
    let edge = if r.has_focus() {
        super::settings::EMBER_500
    } else {
        LINE_CONTROL
    };
    p.rect_stroke(rect, 5.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    let ink = super::browser::INK_100;
    let at = rect.center();
    text(
        scene,
        at,
        Align2::CENTER_CENTER,
        label,
        14.0,
        SEMI_BOLD,
        ink,
    );
    r.clicked()
}
