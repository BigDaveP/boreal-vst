//! The first page of the workshop: the player's pedals, what a new one
//! starts from, their account and a bench of the website.

use super::super::browser::{BG_100, INK_100, INK_200, LINE_100, click, shelf, spot, text, within};
use super::super::workshop_pedal::{Stands, paint};
use super::super::{Scene, settings::EMBER_500};
use super::ui::{self, button, edit, paragraph, tile};
use super::{Action, Look};
use crate::app::{BOLD, MEDIUM, SEMI_BOLD};
use crate::atelier::{Atelier, starts};
use crate::layout::PEDAL;
use crate::widgets::knob::EMBER_300;
use boreal_atelier::{Sent, State};
use egui::{
    Align2, Id, Key, Pos2, Rect, ScrollArea, Stroke, WidgetInfo, accesskit::Role, pos2, vec2,
};

const COLUMNS: usize = 5;
const OVER: f32 = 22.0;
const PLANK: f32 = 40.0;
const FRONT: f32 = 100.0;

/// The page over `area`, on screen.
pub fn show(scene: &Scene, atelier: &mut Atelier, look: &Look, area: Rect) -> Option<Action> {
    let side = Rect::from_min_max(pos2(area.right() - 352.0, area.top()), area.max);
    let left = Rect::from_min_max(area.min, pos2(side.left(), area.bottom()));
    let mine = mine(scene, atelier, look, left);
    let asked = aside(scene, atelier, look, side);
    mine.or(asked)
}

fn mine(scene: &Scene, atelier: &Atelier, look: &Look, area: Rect) -> Option<Action> {
    let l = ui::at(look.lang);
    let mut action = None;
    let mut wall = area;
    if let Some(thrown) = &atelier.thrown {
        let bar = Rect::from_min_size(area.min, vec2(area.width(), 48.0));
        scene.painter.rect_filled(bar, 0.0, BG_100);
        let name = thrown.work.name();
        let says = [
            format!("{name} est supprimée."),
            format!("{name} is deleted."),
        ];
        let at = bar.left_center() + vec2(24.0, 0.0);
        let said = text(
            scene,
            at,
            Align2::LEFT_CENTER,
            &says[l],
            14.0,
            MEDIUM,
            INK_100,
        );
        let rect =
            Rect::from_center_size(pos2(said.right() + 70.0, bar.center().y), vec2(100.0, 32.0));
        if button(scene, "put back", rect, ["Remettre", "Put back"][l], false) {
            action = Some(Action::PutBack);
        }
        wall.min.y = bar.bottom();
    }
    let high = FRONT * PEDAL.y / PEDAL.x;
    let pitch = OVER + high + PLANK;
    let rows = look.mine.len().div_ceil(COLUMNS);
    let mut pane = within(scene, "my pedals", wall);
    ScrollArea::vertical()
        .id_salt("my pedals")
        .auto_shrink(false)
        .show_viewport(&mut pane, |pane, view| {
            pane.set_height((rows as f32 * pitch).max(wall.height()));
            let top = pane.min_rect().top();
            let painter = pane
                .painter()
                .with_clip_rect(pane.clip_rect().intersect(wall));
            let scene = &Scene {
                ui: pane,
                painter: &painter,
                ..*scene
            };
            for row in (view.top() / pitch) as usize..=(view.bottom() / pitch) as usize {
                let y = top + row as f32 * pitch;
                shelf(&painter, wall, y, pitch);
                let entries = look.mine.iter().skip(row * COLUMNS).take(COLUMNS);
                for (column, entry) in entries.enumerate() {
                    let Some(guest) = &entry.guest else { continue };
                    let wide = (wall.width() - 24.0) / COLUMNS as f32;
                    let x = wall.left() + 12.0 + wide * column as f32;
                    let cell = Rect::from_min_size(pos2(x, y), vec2(wide, pitch));
                    let id = Id::unique(("mine", entry.id));
                    let r = click(scene, cell, id, || {
                        WidgetInfo::labeled(Role::Button, true, &*entry.name)
                    });
                    let foot = cell.bottom() - PLANK;
                    let min = pos2(cell.center().x - FRONT / 2.0, foot - high);
                    let front = Rect::from_min_size(min, vec2(FRONT, high));
                    let lit = r.hovered() || r.has_focus();
                    if lit {
                        spot(&painter, front.center(), front.size() * vec2(1.3, 0.76));
                    }
                    paint(scene, &Stands::kept(guest), front);
                    let used = look.saved.holds(entry.id);
                    let sent = look.sent(entry.id).map(|s| standing(s, l));
                    let ink = if lit { INK_100 } else { INK_200 };
                    let up = if sent.is_some() { 7.0 } else { 0.0 };
                    let at = pos2(cell.center().x, foot + 22.0 - up);
                    if let Some(says) = sent {
                        let at = at + vec2(0.0, 16.0);
                        text(
                            scene,
                            at,
                            Align2::CENTER_CENTER,
                            says,
                            12.0,
                            MEDIUM,
                            INK_200,
                        );
                    }
                    let named = text(
                        scene,
                        at,
                        Align2::CENTER_CENTER,
                        &entry.name,
                        14.0,
                        MEDIUM,
                        ink,
                    );
                    if used {
                        // It is on the board.
                        let c = named.left_center() - vec2(12.0, 0.0);
                        let tick = [vec2(-4.5, 0.0), vec2(-1.2, 3.4), vec2(4.6, -3.6)];
                        let line = Stroke::new(1.8, EMBER_300);
                        painter.add(egui::Shape::line(tick.map(|d| c + d).into(), line));
                    }
                    if r.clicked() {
                        action = Some(Action::Open(entry.id));
                    }
                }
            }
            if look.mine.is_empty() {
                let at = pos2(wall.center().x, wall.top() + 104.0);
                let title = ["Tes pédales iront ici", "Your pedals will go here"][l];
                text(scene, at, Align2::CENTER_CENTER, title, 20.0, BOLD, INK_100);
                let says = [
                    "Choisis un départ à droite, puis change le circuit pendant que tu joues.",
                    "Pick a start on the right, then change the circuit while you play.",
                ][l];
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
        });
    action
}

/// Where a pedal that went to the marketplace is.
fn standing(sent: &Sent, l: usize) -> &'static str {
    match sent.state {
        State::Sent => ["En écoute", "Being listened to"][l],
        State::Out => ["Publiée", "Published"][l],
        State::Back => ["À retravailler", "To work on"][l],
    }
}

fn aside(scene: &Scene, atelier: &mut Atelier, look: &Look, area: Rect) -> Option<Action> {
    let l = ui::at(look.lang);
    let p = scene.painter;
    p.rect_filled(area, 0.0, BG_100);
    p.vline(
        area.left() + 0.5,
        area.y_range(),
        Stroke::new(1.0, LINE_100),
    );
    let wide = area.width() - 40.0;
    let x = area.left() + 20.0;
    let mut y = area.top() + 18.0;
    let title = |y: f32, name: &str| {
        text(
            scene,
            pos2(x, y + 12.0),
            Align2::LEFT_CENTER,
            name,
            18.0,
            BOLD,
            INK_100,
        );
    };
    let mut action = None;

    title(y, ["Nouvelle pédale", "New pedal"][l]);
    y += 34.0;
    for (k, (id, guest)) in starts().iter().enumerate() {
        let place = tile(pos2(x, y), wide, 5, k, 122.0, 4.0);
        let name = if *id == "vide" {
            ["Vide", "Empty"][l]
        } else {
            &guest.made.name
        };
        let r = click(scene, place, Id::unique(("start", *id)), || {
            let says = [format!("Partir de {name}"), format!("Start from {name}")];
            WidgetInfo::labeled(Role::Button, true, &says[l])
        });
        let lit = r.hovered() || r.has_focus();
        let front = vec2(50.0, 50.0 * PEDAL.y / PEDAL.x);
        let min = pos2(place.center().x - 25.0, place.top() + 4.0);
        let front = Rect::from_min_size(min, front);
        if lit {
            spot(p, front.center(), front.size() * vec2(1.1, 0.76));
        }
        paint(scene, &Stands::kept(guest), front);
        let ink = if lit { INK_100 } else { INK_200 };
        let at = pos2(place.center().x, place.bottom() - 13.0);
        text(scene, at, Align2::CENTER_CENTER, name, 13.0, SEMI_BOLD, ink);
        if r.clicked() {
            action = Some(Action::Start(id));
        }
    }
    y += 2.0 * 126.0 + 18.0;
    let line = Stroke::new(1.0, LINE_100);
    p.hline(area.x_range(), y - 8.0, line);
    y += 8.0;

    title(y, ["Ton compte", "Your account"][l]);
    y += 34.0;
    let column = Column { scene, x, wide };
    if let Some(pseudo) = &look.account.pseudo {
        let says = [
            format!("Tes pédales suivent celles de {pseudo} sur le site."),
            format!("Your pedals follow those of {pseudo} on the website."),
        ];
        y += column.says(y, &says[l]) + 10.0;
        let rect = Rect::from_min_size(pos2(x, y), vec2(150.0, 34.0));
        if button(
            scene,
            "leave",
            rect,
            ["Se déconnecter", "Sign out"][l],
            false,
        ) {
            action = Some(Action::Leave);
        }
        y += 34.0;
    } else {
        let says = [
            "Pour retrouver ici les pédales du site : ouvre ton compte là-bas, choisis « Ajouter un appareil », puis tape le code.",
            "To find the website’s pedals here: open your account there, choose “Add a device”, then type the code.",
        ];
        y += column.says(y, says[l]) + 10.0;
        y += column.account(y, &mut atelier.code, look, &mut action);
    }
    if let Some(trouble) = look.account.trouble {
        y += 8.0;
        y += column.trouble(y, trouble[l]);
    }
    y += 26.0;
    p.hline(area.x_range(), y - 8.0, line);
    y += 8.0;

    title(y, ["Établi du site", "Website bench"][l]);
    y += 34.0;
    if let Some(bench) = &atelier.link {
        let says = [
            format!("Branché sur l’établi {}.", bench.key),
            format!("Connected to bench {}.", bench.key),
        ];
        y += column.says(y, &says[l]) + 10.0;
        let rect = Rect::from_min_size(pos2(x, y), vec2(150.0, 34.0));
        if button(
            scene,
            "unlink",
            rect,
            ["Débrancher", "Disconnect"][l],
            false,
        ) {
            action = Some(Action::Unlink);
        }
        y += 34.0;
        if let Some(trouble) = look.seen.and_then(|s| s.trouble) {
            y += 8.0;
            column.trouble(y, trouble[l]);
        }
    } else {
        let says = [
            "Colle la clé ou l’adresse d’un établi : la pédale change ici et sur le site en même temps, avec ton IA aussi.",
            "Paste a bench’s key or address: the pedal changes here and on the website at once, with your AI too.",
        ];
        y += column.says(y, says[l]) + 10.0;
        let names = [
            ["Clé de l’établi", "Bench key"][l],
            ["Brancher", "Connect"][l],
        ];
        if column.entry(y, "key", names, &mut atelier.key) {
            match boreal_atelier::key_in(&atelier.key) {
                Some(key) => {
                    atelier.bad_key = false;
                    action = Some(Action::Link(key));
                }
                None => atelier.bad_key = !atelier.key.trim().is_empty(),
            }
        }
        y += 42.0;
        if atelier.bad_key {
            let says = [
                "Une clé a 12 lettres et chiffres, comme 7QKD-3MZX-R0WE.",
                "A key has 12 letters and digits, like 7QKD-3MZX-R0WE.",
            ];
            column.trouble(y, says[l]);
        } else if let Some(over) = atelier.over {
            column.trouble(y, over[l]);
        }
    }
    action
}

/// A column of the page.
pub struct Column<'a, 'b> {
    pub scene: &'a Scene<'b>,
    pub x: f32,
    pub wide: f32,
}

impl Column<'_, '_> {
    pub fn says(&self, y: f32, words: &str) -> f32 {
        paragraph(self.scene, pos2(self.x, y), self.wide, words, INK_200)
    }

    pub fn trouble(&self, y: f32, words: &str) -> f32 {
        let c: Pos2 = pos2(self.x + 4.0, y + 9.0);
        self.scene.painter.circle_filled(c, 3.5, EMBER_500);
        let min = pos2(self.x + 16.0, y);
        paragraph(self.scene, min, self.wide - 16.0, words, INK_100)
    }

    /// Where the code of the account goes; how high it is.
    pub fn account(
        &self,
        y: f32,
        code: &mut String,
        look: &Look,
        action: &mut Option<Action>,
    ) -> f32 {
        let l = ui::at(look.lang);
        let names = [
            ["Code du compte", "Account code"][l],
            ["Connecter", "Sign in"][l],
        ];
        let busy = look.account.joining;
        let entered = self.entry(y, "code", names, code);
        if entered && !busy && !code.trim().is_empty() {
            *action = Some(Action::Join(code.trim().to_owned()));
        }
        if !busy {
            return 34.0;
        }
        42.0 + self.says(y + 42.0, ["Connexion en cours", "Signing in"][l])
    }

    /// A field and its button: whether the player is done.
    pub fn entry(&self, y: f32, id: &str, [name, does]: [&str; 2], words: &mut String) -> bool {
        let scene = self.scene;
        let rect = Rect::from_min_size(pos2(self.x, y), vec2(self.wide - 110.0, 34.0));
        let r = edit(scene, id, rect, name, name, words);
        let enter = r.lost_focus() && scene.ui.input(|i| i.key_pressed(Key::Enter));
        let rect = Rect::from_min_size(pos2(self.x + self.wide - 102.0, y), vec2(102.0, 34.0));
        button(scene, id, rect, does, false) || enter
    }
}
