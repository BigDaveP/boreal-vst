//! L'atelier in the window, in place of the floor and the amp: the
//! player's pedals, then the one on the bench, with its front, its circuit
//! and the part being looked at. What the player changes is heard at once.

pub mod circuit;
pub mod curves;
pub mod home;
pub mod panel;
pub mod plan;
pub mod ui;

use super::browser::{BG_100, INK_100, INK_200, LINE_100, text};
use super::workshop_pedal::{self, Stands};
use super::{Scene, settings::EMBER_500};
use crate::app::{BG_000, BOLD, MEDIUM, SEMI_BOLD};
use crate::atelier::{Atelier, Open};
use crate::board::Board;
use crate::catalog::Entry;
use crate::i18n::Lang;
use crate::layout::PEDAL;
use boreal_atelier::{Account, Seen};
use egui::{
    Align2, Color32, CursorIcon, Id, PointerButton, Rect, Sense, Stroke, StrokeKind, WidgetInfo,
    pos2, vec2,
};
use ui::{Line, button, icon, paragraph};

const W: f32 = 1200.0;
const H: f32 = 870.0;
/// Under the top bar, over the pages.
const TOP: f32 = 56.0;
const HEAD: f32 = 56.0;
const LEFT: f32 = 236.0;
const RIGHT: f32 = 352.0;

pub struct Look<'a> {
    /// The player's pedals.
    pub mine: &'a [&'a Entry],
    pub saved: &'a Board,
    pub account: &'a Account,
    /// The bench of the website.
    pub seen: Option<&'a Seen>,
    /// The window's clock.
    pub now: f64,
    pub lang: Lang,
}

/// What the workshop asks of the window.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Close,
    /// Back to the first page.
    Home,
    Open(&'static str),
    /// A new pedal, from this one.
    Start(&'static str),
    Delete,
    PutBack,
    /// The pedal on the bench goes on the board, or off it.
    Board(bool),
    /// The player's own version, in place of the project's.
    Mine,
    Join(String),
    Leave,
    Link(String),
    Unlink,
}

pub fn show(scene: &Scene, atelier: &mut Atelier, look: &Look) -> Option<Action> {
    let o = scene.origin;
    let page = Rect::from_min_max(o + vec2(0.0, TOP + HEAD), o + vec2(W, H));
    scene.painter.rect_filled(page, 0.0, BG_000);
    let action = match &mut atelier.open {
        Some(open) => bench(scene, open, look, page),
        None => home::show(scene, atelier, look, page),
    };
    head(scene, atelier, look).or(action)
}

const BACK: &[Line] = &[&[(12.0, 4.0), (6.0, 10.0), (12.0, 16.0)]];
const CROSS: &[Line] = &[&[(4.0, 4.0), (16.0, 16.0)], &[(16.0, 4.0), (4.0, 16.0)]];
const UNDO: &[Line] = &[
    &[(7.0, 3.5), (3.0, 7.5), (7.0, 11.5)],
    &[
        (3.0, 7.5),
        (12.0, 7.5),
        (15.0, 8.7),
        (16.6, 11.5),
        (15.4, 14.6),
        (12.0, 16.0),
        (8.0, 16.0),
    ],
];
const REDO: &[Line] = &[
    &[(13.0, 3.5), (17.0, 7.5), (13.0, 11.5)],
    &[
        (17.0, 7.5),
        (8.0, 7.5),
        (5.0, 8.7),
        (3.4, 11.5),
        (4.6, 14.6),
        (8.0, 16.0),
        (12.0, 16.0),
    ],
];

/// The bar over the page.
fn head(scene: &Scene, atelier: &mut Atelier, look: &Look) -> Option<Action> {
    let l = ui::at(look.lang);
    let bar = Rect::from_min_size(scene.origin + vec2(0.0, TOP), vec2(W, HEAD));
    let p = scene.painter;
    p.rect_filled(bar, 0.0, BG_100);
    p.hline(
        bar.x_range(),
        bar.bottom() - 0.5,
        Stroke::new(1.0, LINE_100),
    );
    let y = bar.center().y;
    let x = |x: f32| bar.left() + x;
    let mut action = None;
    if icon(
        scene,
        "close",
        pos2(x(W - 28.0), y),
        ["Fermer", "Close"][l],
        true,
        CROSS,
    ) {
        action = Some(Action::Close);
    }
    let Some(open) = &mut atelier.open else {
        let at = pos2(x(24.0), y);
        let name = ["L’atelier", "The workshop"][l];
        text(scene, at, Align2::LEFT_CENTER, name, 22.0, BOLD, INK_100);
        return action;
    };
    let mine = ["Mes pédales", "My pedals"][l];
    if icon(scene, "home", pos2(x(28.0), y), mine, true, BACK) {
        action = Some(Action::Home);
    }
    let at = pos2(x(52.0), y);
    text(
        scene,
        at,
        Align2::LEFT_CENTER,
        open.work.name(),
        22.0,
        BOLD,
        INK_100,
    );
    for (k, (back, id, label, lines)) in [
        (true, "undo", ["Annuler", "Undo"], UNDO),
        (false, "redo", ["Refaire", "Redo"], REDO),
    ]
    .into_iter()
    .enumerate()
    {
        let at = pos2(x(LEFT + 24.0 + 38.0 * k as f32), y);
        if icon(scene, id, at, label[l], open.can(back), lines) {
            open.step(back, look.now);
        }
    }

    let on = look.saved.holds(open.pedal);
    let full = look.saved.free_seat().is_none();
    let rect = Rect::from_min_max(
        pos2(x(W - RIGHT + 20.0), y - 18.0),
        pos2(x(W - 62.0), y + 18.0),
    );
    let label = if on {
        ["Enlever du pédalier", "Take off the board"]
    } else {
        ["Mettre sur le pédalier", "Put on the board"]
    };
    if (on || !full) && button(scene, "board", rect, label[l], !on) {
        action = Some(Action::Board(!on));
    }

    // One thing to say at a time, the one that needs the player first.
    let room = Rect::from_min_max(
        pos2(x(LEFT + 92.0), bar.top()),
        pos2(rect.left() - 32.0, bar.bottom()),
    );
    let mut says = None;
    if let Some(why) = &open.refused {
        says = Some((
            [
                format!("Ça ne peut pas jouer comme ça : {why}"),
                format!("It cannot play like that: {why}"),
            ][l]
                .clone(),
            true,
        ));
    } else if let Some(why) = &open.lost {
        says = Some((
            [
                format!("Pas enregistrée sur l’ordinateur : {why}"),
                format!("Not saved on the computer: {why}"),
            ][l]
                .clone(),
            true,
        ));
    } else if open.mine.is_some() {
        let rect = Rect::from_min_size(pos2(room.right() - 132.0, y - 16.0), vec2(132.0, 32.0));
        if button(
            scene,
            "mine",
            rect,
            ["Prendre la mienne", "Use mine"][l],
            false,
        ) {
            action = Some(Action::Mine);
        }
        says = Some((
            [
                "Ce projet a sa propre version. La changer en fera une copie.",
                "This project has its own version. Changing it makes a copy.",
            ][l]
                .to_owned(),
            false,
        ));
    } else if !on && full {
        says = Some((
            [
                "Le pédalier a déjà huit pédales de L’atelier. Enlève-en une pour entendre celle-ci.",
                "The board already has eight workshop pedals. Take one off to hear this one.",
            ][l]
                .to_owned(),
            true,
        ));
    } else if let Some(seen) = look.seen {
        says = Some(match (seen.trouble, &seen.said) {
            (Some(trouble), _) => (trouble[l].to_owned(), true),
            (None, Some((by, why))) => {
                let by = if by.is_empty() || by == "assistant" {
                    ["Ton assistant", "Your assistant"][l]
                } else {
                    by
                };
                (format!("{by} : {why}"), false)
            }
            (None, None) => (
                [
                    "Branché sur l’établi du site",
                    "Connected to the website bench",
                ][l]
                    .to_owned(),
                false,
            ),
        });
    }
    if let Some((says, bad)) = says {
        let mut left = room.left();
        if bad {
            p.circle_filled(pos2(left + 4.0, y), 3.5, EMBER_500);
            left += 16.0;
        }
        let right = if open.mine.is_some() && open.refused.is_none() {
            room.right() - 144.0
        } else {
            room.right()
        };
        let mut job = egui::text::LayoutJob::simple(
            says,
            super::browser::font(14.0, MEDIUM),
            if bad { INK_100 } else { INK_200 },
            right - left,
        );
        job.wrap.max_rows = 2;
        let galley = p.layout_job(job);
        let at = pos2(left, y - galley.size().y / 2.0);
        p.galley(at, galley, INK_200);
    }
    action
}

/// The pedal on the bench.
fn bench(scene: &Scene, open: &mut Open, look: &Look, page: Rect) -> Option<Action> {
    let left = Rect::from_min_size(page.min, vec2(LEFT, page.height()));
    let right = Rect::from_min_max(pos2(page.right() - RIGHT, page.top()), page.max);
    let middle = Rect::from_min_max(left.right_top(), right.left_bottom());
    scene.painter.rect_filled(left, 0.0, BG_100);
    let held = front(scene, open, look, left);
    circuit::show(scene, open, middle, held.as_deref(), look.now, look.lang);
    panel::show(scene, open, right, look.now, look.lang)
}

/// The front of the pedal, which plays, then the screws inside. The knob or
/// the screw that the player touches.
fn front(scene: &Scene, open: &mut Open, look: &Look, area: Rect) -> Option<String> {
    let l = ui::at(look.lang);
    let size = vec2(176.0, 176.0 * PEDAL.y / PEDAL.x);
    let rect = Rect::from_min_size(area.min + vec2((LEFT - size.x) / 2.0, 20.0), size);
    let mut held = None;
    let stands = if open.seated {
        let touched = workshop_pedal::play(scene, &open.guest, rect);
        held = touched.map(|i| open.guest.made.knobs[i].id.clone());
        Stands::seated(scene, &open.guest)
    } else {
        Stands::kept(&open.guest)
    };
    workshop_pedal::paint(scene, &stands, rect);
    let turning = open.part().map(|i| open.work.knobs_of(i));
    let turning = turning.unwrap_or_default();
    for (i, knob) in open.guest.made.knobs.iter().enumerate() {
        if turning.contains(&knob.id) {
            workshop_pedal::ring(scene, &open.guest.made, i, rect);
        }
    }
    let y = rect.bottom() + 16.0;
    let place = Rect::from_min_size(pos2(area.left() + 20.0, y), vec2(LEFT - 40.0, 34.0));
    let label = ["Nom et apparence", "Name and look"][l];
    if button(scene, "identity", place, label, false) {
        open.pick(None);
    }

    let y = y + 52.0;
    let at = pos2(area.left() + 20.0, y + 8.0);
    let title = ["Vis à l’intérieur", "Screws inside"][l];
    text(
        scene,
        at,
        Align2::LEFT_CENTER,
        title,
        14.0,
        SEMI_BOLD,
        INK_100,
    );
    let trims = open.guest.made.trims.clone();
    if trims.is_empty() {
        let says = [
            "Aucune. Une vis règle une valeur du circuit sans prendre de place sur la façade.",
            "None. A screw sets a value of the circuit without taking room on the front.",
        ][l];
        paragraph(scene, pos2(at.x, y + 24.0), LEFT - 40.0, says, INK_200);
        return held;
    }
    let step = ((area.bottom() - 8.0 - y - 24.0) / trims.len() as f32).min(42.0);
    for (i, trim) in trims.iter().enumerate() {
        let row = Rect::from_min_size(
            pos2(area.left() + 12.0, y + 22.0 + step * i as f32),
            vec2(LEFT - 24.0, step),
        );
        let value = open.guest.value(open.guest.made.knobs.len() + i);
        let lit = turning.contains(&trim.id);
        if let Some(to) = screw(
            scene,
            row,
            &trim.id,
            &trim.label[l],
            value,
            trim.default,
            lit,
            l,
        ) {
            open.turned(&trim.id, to, look.now);
        }
        let r = scene
            .ui
            .ctx()
            .read_response(Id::unique(("screw", &trim.id)));
        if r.is_some_and(|r| r.hovered() || r.dragged()) {
            held = Some(trim.id.clone());
        }
    }
    held
}

/// A screw with its name and its value: a drag up or down turns it, a
/// double click puts it back. Where it goes.
#[allow(clippy::too_many_arguments)]
fn screw(
    scene: &Scene,
    row: Rect,
    id: &str,
    name: &str,
    value: f64,
    default: f64,
    lit: bool,
    l: usize,
) -> Option<f64> {
    let key = Id::unique(("screw", id));
    let r = (scene.ui)
        .interact(row, key, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::ResizeVertical);
    r.widget_info(|| WidgetInfo::slider(true, value, name));
    let p = scene.painter;
    if lit || r.hovered() || r.dragged() {
        p.rect_filled(row, 5.0, super::browser::BG_300);
    }
    if r.has_focus() {
        p.rect_stroke(row, 5.0, Stroke::new(1.5, EMBER_500), StrokeKind::Inside);
    }
    let art = &scene.assets.art;
    let side = (row.height() - 4.0).min(36.0);
    let c = pos2(row.left() + 24.0, row.center().y);
    let pot = Rect::from_center_size(c, vec2(side, side));
    art.paint(p, "trimmer", pot, Color32::WHITE);
    let angle = (-135.0 + 27.0 * value as f32).to_radians();
    art.paint_turned(p, "screw", c, side * 0.572, angle, Color32::WHITE);
    let at = row.left_center() + vec2(50.0, 0.0);
    let room = Rect::from_min_max(
        pos2(at.x, row.top()),
        pos2(row.right() - 36.0, row.bottom()),
    );
    let clipped = p.with_clip_rect(p.clip_rect().intersect(room));
    let ink = if lit { INK_100 } else { INK_200 };
    let font = super::browser::font(14.0, MEDIUM);
    clipped.text(at, Align2::LEFT_CENTER, name, font, ink);
    let said = boreal_atelier::parts::say(value, boreal_atelier::parts::Unit::None, l);
    let said = &said[..said.len() - 1];
    let at = row.right_center() - vec2(8.0, 0.0);
    text(
        scene,
        at,
        Align2::RIGHT_CENTER,
        said,
        14.0,
        SEMI_BOLD,
        INK_100,
    );

    if r.double_clicked() {
        return Some(default);
    }
    let mut to = value;
    if r.dragged_by(PointerButton::Primary) {
        let fine = scene.ui.input(|i| i.modifiers.shift);
        let start = (value / 10.0) as f32;
        let dy = r.drag_delta().y;
        to = 10.0 * f64::from(crate::widgets::drag_to_normalized(start, dy, fine));
    }
    if r.has_focus() {
        ui::keep_arrows(scene.ui, key);
        to = (to + 0.1 * ui::arrows(scene.ui)).clamp(0.0, 10.0);
    }
    ((to - value).abs() > 1e-6).then_some(to)
}
