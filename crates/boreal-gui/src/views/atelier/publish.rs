//! The panel's pages about the marketplace: the sheet of a pedal that is
//! tried, and what the player's own needs before it goes there.

use super::super::browser::{BG_300, INK_100, INK_200, text};
use super::super::settings::EMBER_500;
use super::home::Column;
use super::panel::{kind, name, paint, title};
use super::ui::{self, Line, button, draw, paragraph, pick, sentence};
use super::{Action, Look};
use crate::app::{BOLD, MEDIUM};
use crate::atelier::{Open, Shown, starts};
use crate::widgets::knob::EMBER_300;
use boreal_atelier::market::{self, ABOUT, BOREAL, LICENCES};
use boreal_atelier::parts::KINDS;
use boreal_atelier::{PAINTS, Refusal, Sent, State};
use egui::{Align2, Id, Rect, Stroke, pos2, vec2};
use serde_json::Value as Json;

fn head(column: &Column, y: f32, name: &str) -> f32 {
    let at = pos2(column.x, y + 14.0);
    text(
        column.scene,
        at,
        Align2::LEFT_CENTER,
        name,
        20.0,
        BOLD,
        INK_100,
    );
    40.0
}

/// A button as wide as the column.
fn wide(column: &Column, y: f32, id: &str, label: &str, on: bool) -> bool {
    let rect = Rect::from_min_size(pos2(column.x, y), vec2(column.wide, 38.0));
    button(column.scene, id, rect, label, on)
}

/// Whose pedal it is, and the way to have it. Where the page ends.
pub fn sheet(
    column: &Column,
    open: &Open,
    shown: &Shown,
    mut y: f32,
    l: usize,
) -> (f32, Option<Action>) {
    y += head(column, y, open.work.name());
    let kind = KINDS.iter().find(|k| k.0 == open.work.category());
    let kind = kind.map_or("", |k| k.1[l]);
    let by = &shown.by;
    let says = [format!("{kind}, par {by}"), format!("{kind}, by {by}")];
    y += column.says(y, &says[l]) + 14.0;
    if !shown.about.is_empty() {
        let min = pos2(column.x, y);
        y += paragraph(column.scene, min, column.wide, &shown.about, INK_100) + 20.0;
    }
    let keep = ["Ajouter à mes pédales", "Add to my pedals"][l];
    let action = wide(column, y, "keep", keep, true).then_some(Action::Keep);
    y += 50.0;
    let says = [
        "Tourne ses boutons autant que tu veux. Si tu changes son circuit, elle s’ajoute à tes pédales.",
        "Turn its knobs as much as you like. If you change its circuit, it is added to your pedals.",
    ];
    y += column.says(y, says[l]) + 26.0;

    title(
        column.scene,
        pos2(column.x, y),
        ["Si tu la modifies", "If you change it"][l],
    );
    y += 24.0;
    let says = match shown.licence.as_str() {
        "CC-BY-4.0" => [
            format!("Tu peux publier ta version, en nommant {by}. Boréal l’écrit pour toi."),
            format!("You can publish your version, and name {by}. Boréal writes it for you."),
        ],
        "CC0-1.0" => [
            "Tu en fais ce que tu veux.".to_owned(),
            "Do what you want with it.".to_owned(),
        ],
        _ => [
            "Tu peux publier ta version, et elle reste libre pour les autres.".to_owned(),
            "You can publish your version, and it stays free for the others.".to_owned(),
        ],
    };
    y += column.says(y, &says[l]);
    if !shown.credits.is_empty() {
        y += 26.0;
        title(
            column.scene,
            pos2(column.x, y),
            ["Elle vient de", "It comes from"][l],
        );
        y += 24.0;
        for credit in &shown.credits {
            y += column.says(y, credit) + 4.0;
        }
    }
    (y, action)
}

/// What others may do with a copy of what `from` is, as places in
/// [`LICENCES`]; and what it was copied from, when a rule comes with it.
fn allowed(from: &str, look: &Look) -> (Vec<usize>, Option<String>) {
    if from == "vide" {
        return (market::licences(true, None), None);
    }
    if let Some((_, guest)) = starts().iter().find(|(id, _)| *id == from) {
        let own = guest.made.name.clone();
        return (market::licences(false, None), Some(own));
    }
    let Some(item) = look.market.items.iter().find(|i| i.id == from) else {
        return (market::licences(false, None), None);
    };
    let pseudo = look.account.pseudo.as_deref();
    let credits = item.pedal.get("credits").and_then(Json::as_array);
    let own = pseudo == Some(&*item.by) && item.by != BOREAL && credits.is_none_or(Vec::is_empty);
    let licence = item.pedal.get("licence").and_then(Json::as_str);
    let name = item.pedal.get("name").and_then(Json::as_str);
    (market::licences(own, licence), name.map(str::to_owned))
}

/// Everything before the pedal goes, then where it is. Where the page ends.
pub fn show(
    column: &Column,
    open: &mut Open,
    code: &mut String,
    mut y: f32,
    look: &Look,
) -> (f32, Option<Action>) {
    let l = ui::at(look.lang);
    let Column { scene, x, wide: w } = *column;
    let mut action = None;
    y += head(column, y, ["Publier", "Publish"][l]);

    let sent = look.sent(open.pedal);
    let same = sent.is_some_and(|s| !s.differs(&open.work));
    let sending = look.account.sending.as_ref();
    let sending = sending.filter(|s| s.draft == open.id());
    let busy = sending.is_some_and(|s| s.refused.is_none());
    if let Some(sent) = sent {
        y += where_it_is(column, y, sent, same, l, &mut action) + 24.0;
    } else {
        let says = [
            "Les autres musiciens pourront la jouer et en faire leur version. Quelqu’un de Boréal l’écoute d’abord et te répond en sept jours au plus.",
            "Other musicians will be able to play it and make their own version. Someone at Boréal listens to it first and answers within seven days.",
        ];
        y += column.says(y, says[l]) + 22.0;
    }

    let missing = market::missing(&open.work);
    let lacks = |what| open.asked && missing == Some(what);
    let bad = [
        market::Missing::Name,
        market::Missing::Paint,
        market::Missing::About,
    ]
    .map(lacks);
    let missed = |y: f32, bad: bool| match missing.filter(|_| bad) {
        Some(m) => column.trouble(y, m.says()[l]) + 12.0,
        None => 0.0,
    };
    y += name(scene, open, pos2(x, y), w, look.now, l);
    y += missed(y - 6.0, bad[0]);
    // Bare metal is for what is not done.
    y += paint(scene, open, pos2(x, y), &PAINTS[1..], look.now, l);
    y += missed(y - 6.0, bad[1]);

    let label = ["Comment elle sonne", "How it sounds"][l];
    title(scene, pos2(x, y), label);
    let rect = Rect::from_min_size(pos2(x, y + 24.0), vec2(w, 58.0));
    let hint = [
        "Épaisse et rugueuse, au bord de la panne.",
        "Thick and rough, about to break.",
    ][l];
    let mut words = market::about(&open.work).to_owned();
    if sentence(scene, "about", rect, label, hint, ABOUT, &mut words).changed() {
        open.put("about", look.now, |w| market::set_about(w, &words));
    }
    y += 96.0;
    y += missed(y - 6.0, bad[2]);
    y += kind(scene, open, pos2(x, y), w, look.now, l);

    title(
        scene,
        pos2(x, y),
        ["Les autres musiciens", "Other musicians"][l],
    );
    y += 26.0;
    let (allowed, from) = allowed(&open.from, look);
    let is = open.work.pedal.get("licence").and_then(Json::as_str);
    let chosen = allowed.iter().find(|i| Some(LICENCES[**i].0) == is);
    let mut chosen = *chosen.unwrap_or(&allowed[0]);
    if let [only] = allowed[..] {
        let mut says = LICENCES[only].1[l].to_owned();
        if let Some(from) = from {
            says += &[
                format!(" C’est la règle de {from}, d’où elle vient."),
                format!(" That is the rule of {from}, which it comes from."),
            ][l];
        }
        y += column.says(y, &says) + 20.0;
    } else {
        for i in allowed {
            let rect = Rect::from_min_size(pos2(x, y), vec2(w, 46.0));
            let says = LICENCES[i].1[l];
            let on = i == chosen;
            if pick(
                scene,
                Id::unique(("licence", i)),
                rect,
                says,
                on,
                |scene, ink| {
                    let c = rect.left_center() + vec2(18.0, 0.0);
                    scene.painter.circle_stroke(c, 6.5, Stroke::new(1.5, ink));
                    if on {
                        scene.painter.circle_filled(c, 3.5, EMBER_300);
                    }
                    let font = super::super::browser::font(14.0, MEDIUM);
                    let words = scene.painter.layout(says.to_owned(), font, ink, w - 44.0);
                    let min = rect.left_center() + vec2(36.0, -words.size().y / 2.0);
                    scene.painter.galley(min, words, ink);
                },
            ) {
                chosen = i;
                let id = LICENCES[i].0;
                open.put("licence", look.now, |w| w.pedal["licence"] = id.into());
            }
            y += 51.0;
        }
        y += 15.0;
    }

    if let Some(refused) = sending.and_then(|s| s.refused.as_ref()) {
        y += refusal(column, y, refused, l) + 18.0;
    }
    if same && sent.is_some_and(|s| s.state != State::Back) {
        // Nothing to send before something changes.
        return (y, action);
    }
    if look.account.pseudo.is_none() {
        let says = [
            "Il te faut un compte pour envoyer. Sur le site, ouvre L’atelier, puis ton compte, et choisis « Ajouter un appareil ». Tape le code ici.",
            "You need an account to send it. On the website, open the workshop, then your account, and choose “Add a device”. Type the code here.",
        ];
        y += column.says(y, says[l]) + 10.0;
        y += column.account(y, code, look, &mut action);
        if let Some(trouble) = look.account.trouble {
            y += 8.0;
            y += column.trouble(y, trouble[l]);
        }
        return (y, action);
    }
    if busy {
        let says = [
            "Boréal mesure ta pédale. Ça prend quelques secondes.",
            "Boréal is measuring your pedal. It takes a few seconds.",
        ];
        y += column.says(y, says[l]);
        return (y, action);
    }
    let label = if sent.is_some_and(|s| s.state != State::Back) {
        ["Envoyer cette version", "Send this version"]
    } else {
        ["Envoyer", "Send"]
    };
    if wide(column, y, "send", label[l], true) {
        open.asked = true;
        if missing.is_none() {
            let id = LICENCES[chosen].0;
            if open.put("licence", look.now, |w| w.pedal["licence"] = id.into()) {
                action = Some(Action::Send);
            }
        }
    }
    y += 38.0;
    if open.asked && missing.is_some() {
        y += 10.0;
        let says = [
            "Il manque quelque chose plus haut.",
            "Something is missing above.",
        ];
        y += column.trouble(y, says[l]);
    }
    (y, action)
}

/// What became of the version that was sent; how high that is.
fn where_it_is(
    column: &Column,
    top: f32,
    sent: &Sent,
    same: bool,
    l: usize,
    action: &mut Option<Action>,
) -> f32 {
    let mut y = top;
    let day = &market::answered_by(sent.sent)[l];
    let (name, says) = match sent.state {
        State::Sent => (
            ["En écoute", "Being listened to"][l],
            [
                format!("Quelqu’un de Boréal te répond d’ici le {day}."),
                format!("Someone at Boréal answers by {day}."),
            ][l]
                .clone(),
        ),
        State::Out => (
            ["Dans le marketplace", "In the marketplace"][l],
            [
                "Tout le monde peut la jouer et en faire sa version.",
                "Everyone can play it and make their own version.",
            ][l]
                .to_owned(),
        ),
        State::Back => (
            ["Réponse de Boréal", "Boréal’s answer"][l],
            sent.word.clone(),
        ),
    };
    title(column.scene, pos2(column.x, y), name);
    y += 24.0;
    let min = pos2(column.x, y);
    let ink = if sent.state == State::Back {
        INK_100
    } else {
        INK_200
    };
    y += paragraph(column.scene, min, column.wide, &says, ink);
    if sent.out && sent.state != State::Out {
        let says = [
            "La version d’avant reste dans le marketplace.",
            "The earlier version stays in the marketplace.",
        ];
        y += 8.0;
        y += column.says(y, says[l]);
    }
    if !same && sent.state != State::Back {
        let says = [
            "Tu l’as changée depuis. Tes changements restent ici tant que tu ne les envoies pas.",
            "You changed it since. Your changes stay here until you send them.",
        ];
        y += 8.0;
        y += column.says(y, says[l]);
    }
    if sent.state == State::Sent {
        y += 14.0;
        let rect = Rect::from_min_size(pos2(column.x, y), vec2(160.0, 34.0));
        let label = ["Annuler l’envoi", "Take it back"][l];
        if button(column.scene, "withdraw", rect, label, false) {
            *action = Some(Action::Withdraw(sent.id.clone()));
        }
        y += 34.0;
    }
    y - top
}

const TICK: &[Line] = &[&[(3.0, 8.5), (6.5, 12.0), (13.0, 4.5)]];
const CROSS: &[Line] = &[&[(4.0, 4.0), (12.0, 12.0)], &[(12.0, 4.0), (4.0, 12.0)]];

/// Why the server did not take it, and what it measured.
fn refusal(column: &Column, top: f32, refused: &Refusal, l: usize) -> f32 {
    let mut y = top;
    y += column.trouble(y, &refused.says[l]);
    for v in &refused.verdicts {
        y += 10.0;
        let (lines, ink) = if v.good {
            (TICK, INK_200)
        } else {
            (CROSS, EMBER_500)
        };
        let min = pos2(column.x, y + 1.0);
        draw(column.scene, min, 1.0, lines, Stroke::new(1.8, ink));
        let mut says = v.says[l].clone();
        if let Some(more) = &v.more {
            says = format!("{says}. {}", more[l]);
        }
        let ink = if v.good { INK_200 } else { INK_100 };
        let min = pos2(column.x + 24.0, y);
        y += paragraph(column.scene, min, column.wide - 24.0, &says, ink);
    }
    let line = Stroke::new(1.0, BG_300);
    let across = column.x..=column.x + column.wide;
    column.scene.painter.hline(across, y + 12.0, line);
    y + 12.0 - top
}
