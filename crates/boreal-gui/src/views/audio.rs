//! The choice of the sound card, in the application: a sheet that hangs
//! from its button on the floor.

use super::atelier::ui::{self, SIGNAL, button, choice, paragraph, words};
use super::browser::{BG_100, BG_300, INK_100, INK_200, LINE_CONTROL, cross, text};
use super::settings::METER_CLIP;
use super::{Scene, floor};
use crate::app::{BG_000, BOLD, SEMI_BOLD};
use crate::atelier::Popup;
use crate::audio::{AudioAsk, AudioState, AudioStatus, kilohertz, ms};
use crate::i18n::Lang;
use egui::{
    Align2, Color32, Id, Rect, Sense, Stroke, StrokeKind, WidgetInfo, accesskit::Role, pos2, vec2,
};

const WIDE: f32 = 470.0;
const PAD: f32 = 22.0;
/// The column of the labels.
const LABELS: f32 = 118.0;
const ROW: f32 = 42.0;
const FIELD: f32 = 32.0;

pub enum Action {
    Ask(AudioAsk),
    Close,
}

/// The sheet over the scene; the guitar's peak is `peak`, linear.
pub fn show(
    scene: &Scene,
    popup: &mut Option<Popup>,
    state: &AudioState,
    peak: f32,
    lang: Lang,
) -> Option<Action> {
    let l = ui::at(lang);
    let button_at = floor::AUDIO.translate(scene.origin.to_vec2());
    let window = scene.painter.clip_rect();
    let outside = scene
        .ui
        .interact(window, Id::unique("audio outside"), Sense::CLICK);

    let both = !state.one_card;
    let rows = 4
        + usize::from(state.systems.len() > 1)
        + usize::from(both)
        + usize::from(state.channels > 2);
    let trouble = matches!(state.status, AudioStatus::Trouble(_));
    // As high as what it says: a line, or up to three.
    let foot = match state.status {
        AudioStatus::Trouble(_) => 112.0,
        AudioStatus::NoInput => 84.0,
        _ => 56.0,
    };
    let high = 62.0 + rows as f32 * ROW + foot;
    let sheet = Rect::from_min_size(button_at.left_bottom() + vec2(0.0, 8.0), vec2(WIDE, high));
    scene
        .ui
        .interact(sheet, Id::unique("audio sheet"), Sense::CLICK);
    let p = scene.painter;
    p.rect_filled(
        sheet.translate(vec2(0.0, 10.0)).expand(4.0),
        12.0,
        Color32::from_black_alpha(110),
    );
    p.rect_filled(sheet, 8.0, BG_100);
    let edge = Stroke::new(1.0, BG_300);
    p.rect_stroke(sheet, 8.0, edge, StrokeKind::Inside);

    let left = sheet.left() + PAD;
    let title = ["Carte de son", "Sound card"][l];
    let at = pos2(left, sheet.top() + 32.0);
    text(scene, at, Align2::LEFT_CENTER, title, 19.0, BOLD, INK_100);
    let mut action = None;
    let close = pos2(sheet.right() - 28.0, sheet.top() + 32.0);
    if cross(scene, close, "audio", ["Fermer", "Close"][l], 5.5) {
        action = Some(Action::Close);
    }

    let mut top = sheet.top() + 62.0;
    // A row: its label, and the place of its control.
    let mut row = |label: &str| {
        let field = Rect::from_min_max(
            pos2(left + LABELS, top),
            pos2(sheet.right() - PAD, top + FIELD),
        );
        let at = pos2(left, field.center().y);
        text(
            scene,
            at,
            Align2::LEFT_CENTER,
            label,
            14.0,
            SEMI_BOLD,
            INK_200,
        );
        top += ROW;
        field
    };
    let mut ask = None;

    if state.systems.len() > 1 {
        let label = ["Pilote", "Driver"][l];
        let names: Vec<_> = state
            .systems
            .iter()
            .map(|s| [s.as_str(), s.as_str()])
            .collect();
        ask = words(scene, "audio system", row(label), &names, l, state.system)
            .map(AudioAsk::System)
            .or(ask);
    }

    // With one driver for both ways, the card is chosen once.
    let none = ["Aucune", "None"][l];
    let label = if both {
        ["Guitare", "Guitar"][l]
    } else {
        ["Carte", "Card"][l]
    };
    let inputs: Vec<&str> = std::iter::once(none)
        .chain(state.inputs.iter().map(String::as_str))
        .collect();
    let now = state.input.map_or(0, |i| i + 1);
    let field = row(label);
    ask = choice(scene, popup, "audio input", field, label, &inputs, now)
        .map(|i| AudioAsk::Input(i.checked_sub(1)))
        .or(ask);

    if state.channels > 2 {
        let label = ["Prises", "Jacks"][l];
        let pairs: Vec<String> = (0..state.channels / 2)
            .map(|i| {
                let (a, b) = (i * 2 + 1, i * 2 + 2);
                [format!("{a} et {b}"), format!("{a} and {b}")][l].clone()
            })
            .collect();
        let pairs: Vec<&str> = pairs.iter().map(String::as_str).collect();
        let field = row(label);
        let now = usize::from(state.channel / 2);
        ask = choice(scene, popup, "audio channel", field, label, &pairs, now)
            .map(|i| AudioAsk::Channel(i as u16 * 2))
            .or(ask);
    }

    meter(scene, row(["Niveau", "Level"][l]), peak, state, l);

    if both {
        let label = ["Sortie", "Output"][l];
        let outputs: Vec<&str> = state.outputs.iter().map(String::as_str).collect();
        let field = row(label);
        let now = state.output.unwrap_or(usize::MAX);
        ask = choice(scene, popup, "audio output", field, label, &outputs, now)
            .map(AudioAsk::Output)
            .or(ask);
    }

    let label = ["Fréquence", "Rate"][l];
    let rates: Vec<String> = state.rates.iter().map(|r| kilohertz(*r, lang)).collect();
    let rates: Vec<&str> = rates.iter().map(String::as_str).collect();
    let now = state.rates.iter().position(|r| *r == state.rate);
    let field = row(label);
    let now = now.unwrap_or(usize::MAX);
    ask = choice(scene, popup, "audio rate", field, label, &rates, now)
        .map(AudioAsk::Rate)
        .or(ask);

    let label = ["Tampon", "Buffer"][l];
    let one = 1000.0 / state.rate.max(1) as f32;
    let buffers = state.buffers.iter();
    let buffers: Vec<String> = buffers
        .map(|b| {
            let ms = ms(*b as f32 * one, lang);
            [
                format!("{b} échantillons, {ms}"),
                format!("{b} samples, {ms}"),
            ][l]
                .clone()
        })
        .collect();
    let buffers: Vec<&str> = buffers.iter().map(String::as_str).collect();
    let now = state.buffers.iter().position(|b| *b == state.buffer);
    let field = row(label);
    let now = now.unwrap_or(usize::MAX);
    ask = choice(scene, popup, "audio buffer", field, label, &buffers, now)
        .map(AudioAsk::Buffer)
        .or(ask);

    let says = state.sentence(lang);
    let ink = if trouble { METER_CLIP } else { INK_200 };
    let at = pos2(left, top + 10.0);
    let said = paragraph(scene, at, WIDE - 2.0 * PAD, &says, ink);
    let lines = Rect::from_min_size(at, vec2(WIDE - 2.0 * PAD, said));
    let r = scene
        .ui
        .interact(lines, Id::unique("audio says"), Sense::hover());
    r.widget_info(|| WidgetInfo::labeled(Role::Label, true, &says));
    if trouble {
        let rect = Rect::from_min_size(pos2(left, sheet.bottom() - 48.0), vec2(110.0, 32.0));
        if button(
            scene,
            "audio again",
            rect,
            ["Réessayer", "Try again"][l],
            false,
        ) {
            ask = Some(AudioAsk::Again);
        }
    }
    let elsewhere = outside.clicked() && popup.is_none();
    ask.map(Action::Ask)
        .or(action)
        .or(elsewhere.then_some(Action::Close))
}

/// The guitar's level, so that the player sees they chose the right input.
fn meter(scene: &Scene, field: Rect, peak: f32, state: &AudioState, l: usize) {
    const DB: (f32, f32) = (-60.0, 0.0);
    let bar = Rect::from_x_y_ranges(
        field.x_range(),
        field.center().y - 5.0..=field.center().y + 5.0,
    );
    let p = scene.painter;
    p.rect_filled(bar, 3.0, BG_000);
    p.rect_stroke(
        bar,
        3.0,
        Stroke::new(1.0, LINE_CONTROL.gamma_multiply(0.5)),
        StrokeKind::Inside,
    );
    let db = (20.0 * peak.log10()).clamp(DB.0, DB.1);
    let playing = matches!(state.status, AudioStatus::Playing { .. });
    let heard = playing && db.is_finite();
    let share = if heard {
        (db - DB.0) / (DB.1 - DB.0)
    } else {
        0.0
    };
    if share > 0.0 {
        let ink = if db > -3.0 { METER_CLIP } else { SIGNAL };
        let inside = bar.shrink(2.0);
        let lit = inside.with_max_x(inside.left() + inside.width() * share);
        p.rect_filled(lit, 1.5, ink);
    }
    let r = scene
        .ui
        .interact(bar, Id::unique("audio level"), Sense::hover());
    r.widget_info(|| WidgetInfo {
        value: Some(f64::from(share)),
        ..WidgetInfo::labeled(
            Role::Meter,
            true,
            ["Niveau de la guitare", "Guitar level"][l],
        )
    });
}
