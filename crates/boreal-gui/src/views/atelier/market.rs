//! The marketplace: the pedals of other players and of Boréal, on shelves
//! over the whole window. One click and it is on the bench, to be played.

use super::super::browser::{INK_100, INK_200, click, shelf, spot, text, within};
use super::super::workshop_pedal::{Stands, paint};
use super::super::{Scene, settings::EMBER_500};
use super::ui::{self, button, centered, choice, edit};
use super::{Action, Look};
use crate::app::{BOLD, MEDIUM};
use crate::atelier::{Offer, Stall};
use crate::layout::PEDAL;
use boreal_atelier::parts::KINDS;
use egui::{Align2, Id, Rect, ScrollArea, WidgetInfo, accesskit::Role, pos2, vec2};

const COLUMNS: usize = 8;
const BAR: f32 = 60.0;
const OVER: f32 = 22.0;
const PLANK: f32 = 40.0;
const FRONT: f32 = 100.0;

/// The page over `area`, on screen.
pub fn show(scene: &Scene, stall: &mut Stall, look: &Look, area: Rect) -> Option<Action> {
    let l = ui::at(look.lang);
    let wall = Rect::from_min_max(area.min + vec2(0.0, BAR), area.max);
    let mut action = bar(
        scene,
        stall,
        look,
        Rect::from_min_max(area.min, wall.right_top()),
    );
    let found = stall.found();
    if let Some(id) = shelves(scene, &found, wall, look) {
        action = Some(Action::Try(id));
    }
    if found.is_empty() {
        let market = look.market;
        let (title, says) = match (market.trouble, market.turn) {
            (Some(trouble), 0) => (["Pas de réponse", "No answer"][l], trouble[l]),
            (None, 0) => (["On va voir", "Having a look"][l], ""),
            _ => (
                ["Aucune pédale ne répond à ça", "No pedal answers to that"][l],
                [
                    "Essaie un autre mot, ou toutes les sortes.",
                    "Try another word, or all kinds.",
                ][l],
            ),
        };
        let at = pos2(wall.center().x, wall.top() + 104.0);
        text(scene, at, Align2::CENTER_CENTER, title, 20.0, BOLD, INK_100);
        let at = at + vec2(0.0, 32.0);
        text(
            scene,
            at,
            Align2::CENTER_CENTER,
            says,
            15.0,
            MEDIUM,
            INK_200,
        );
    }
    action
}

/// What is looked for, over the shelves.
fn bar(scene: &Scene, stall: &mut Stall, look: &Look, area: Rect) -> Option<Action> {
    let l = ui::at(look.lang);
    let y = area.center().y;
    let left = area.left() + 24.0;
    let search = Rect::from_min_size(pos2(left, y - 17.0), vec2(280.0, 34.0));
    let hint = ["Un nom, un son, un musicien", "A name, a sound, a musician"][l];
    edit(scene, "market search", search, hint, hint, &mut stall.query);

    let there = |k: &&(&str, boreal_atelier::Both)| stall.offers.iter().any(|o| o.kind == k.0);
    let kinds: Vec<_> = KINDS.iter().filter(there).collect();
    let all = ["Toutes les sortes", "All kinds"][l];
    let names: Vec<&str> = std::iter::once(all)
        .chain(kinds.iter().map(|k| k.1[l]))
        .collect();
    let now = kinds
        .iter()
        .position(|k| stall.kind.as_deref() == Some(k.0));
    let now = now.map_or(0, |i| i + 1);
    let rect = Rect::from_min_size(pos2(search.right() + 12.0, y - 17.0), vec2(190.0, 34.0));
    let label = ["Sorte", "Kind"][l];
    if let Some(k) = choice(scene, &mut stall.popup, "kinds", rect, label, &names, now) {
        stall.kind = k.checked_sub(1).map(|k| kinds[k].0.to_owned());
    }

    let right = area.right() - 24.0;
    let Some(trouble) = look.market.trouble else {
        let says = [
            "Clique une pédale pour la jouer tout de suite.",
            "Click a pedal to play it right away.",
        ][l];
        let at = pos2(right, y);
        text(scene, at, Align2::RIGHT_CENTER, says, 14.0, MEDIUM, INK_200);
        return None;
    };
    let rect = Rect::from_min_max(pos2(right - 110.0, y - 17.0), pos2(right, y + 17.0));
    let again = button(scene, "again", rect, ["Réessayer", "Try again"][l], false);
    if look.market.turn > 0 {
        let at = pos2(rect.left() - 16.0, y);
        let said = text(
            scene,
            at,
            Align2::RIGHT_CENTER,
            trouble[l],
            14.0,
            MEDIUM,
            INK_100,
        );
        let c = said.left_center() - vec2(12.0, 0.0);
        scene.painter.circle_filled(c, 3.5, EMBER_500);
    }
    again.then_some(Action::Browse)
}

/// The pedals; the one that was clicked.
fn shelves(scene: &Scene, found: &[&Offer], wall: Rect, look: &Look) -> Option<String> {
    let l = ui::at(look.lang);
    let mut clicked = None;
    let high = FRONT * PEDAL.y / PEDAL.x;
    let pitch = OVER + high + PLANK;
    let rows = found.len().div_ceil(COLUMNS);
    let mut pane = within(scene, "marketplace", wall);
    ScrollArea::vertical()
        .id_salt("marketplace")
        .auto_shrink(false)
        .show_viewport(&mut pane, |pane, view| {
            pane.set_height((rows as f32 * pitch).max(wall.height()));
            let top = pane.min_rect().top();
            let clip = pane.clip_rect().intersect(wall);
            let painter = pane.painter().with_clip_rect(clip);
            let scene = &Scene {
                ui: pane,
                painter: &painter,
                ..*scene
            };
            for row in (view.top() / pitch) as usize..=(view.bottom() / pitch) as usize {
                let y = top + row as f32 * pitch;
                shelf(&painter, wall, y, pitch);
                let offers = found.iter().skip(row * COLUMNS).take(COLUMNS);
                for (column, offer) in offers.enumerate() {
                    let wide = (wall.width() - 24.0) / COLUMNS as f32;
                    let x = wall.left() + 12.0 + wide * column as f32;
                    let cell = Rect::from_min_size(pos2(x, y), vec2(wide, pitch));
                    let name = &offer.guest.made.name;
                    let by = [format!("par {}", offer.by), format!("by {}", offer.by)];
                    let r = click(scene, cell, Id::unique(("offer", &offer.id)), || {
                        WidgetInfo::labeled(Role::Button, true, format!("{name} {}", by[l]))
                    });
                    let foot = cell.bottom() - PLANK;
                    let min = pos2(cell.center().x - FRONT / 2.0, foot - high);
                    let front = Rect::from_min_size(min, vec2(FRONT, high));
                    let lit = r.hovered() || r.has_focus();
                    if lit {
                        spot(&painter, front.center(), front.size() * vec2(1.3, 0.76));
                    }
                    paint(scene, &Stands::kept(&offer.guest), front);
                    let ink = if lit { INK_100 } else { INK_200 };
                    let at = pos2(cell.center().x, foot + 15.0);
                    text(
                        scene,
                        at,
                        Align2::CENTER_CENTER,
                        name,
                        14.0,
                        MEDIUM,
                        INK_100,
                    );
                    let at = at + vec2(0.0, 16.0);
                    centered(scene, at, wide - 12.0, &by[l], 12.0, ink);
                    if r.clicked() {
                        clicked = Some(offer.id.clone());
                    }
                }
            }
        });
    clicked
}
