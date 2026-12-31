//! The right side of the bench: the part being looked at, the parts to add,
//! or the pedal itself.

use super::super::browser::{BG_100, INK_100, INK_200, INK_300, LINE_100, text, within};
use super::super::{Scene, settings::EMBER_500};
use super::home::Column;
use super::ui::{
    self, Handle, Line, Scale, button, choice, field, icon, paragraph, pick, tile, track,
};
use super::{Action, Look, curves, publish};
use crate::app::{BOLD, MEDIUM, SEMI_BOLD};
use crate::atelier::Open;
use boreal_atelier::parts::{self, KINDS, Param, Unit};
use boreal_atelier::{Both, KNOBS, PAINTS, Paint, TRIMS, Taper, Work, sources};
use egui::{Align2, Color32, Id, Pos2, Rect, ScrollArea, Stroke, pos2, vec2};
use serde_json::{Value as Json, json};

const MARGIN: f32 = 20.0;
/// The buttons at the foot.
const FOOT: f32 = 62.0;

/// A kind of part in the drawer, and what it starts with.
fn drawer() -> [(&'static str, Both, Json); 10] {
    [
        (
            "clip",
            ["Saturation", "Saturation"],
            json!({ "curve": "soft" }),
        ),
        ("clip", ["Lampe", "Tube"], json!({ "curve": "tube" })),
        ("filter", ["Filtre", "Filter"], json!({})),
        ("gain", ["Gain", "Gain"], json!({ "db": 6 })),
        (
            "blend",
            ["Dosage avec la guitare", "Blend with the guitar"],
            json!({}),
        ),
        (
            "mix",
            ["Mélange avec la guitare", "Mix with the guitar"],
            json!({}),
        ),
        ("octave", ["Octave basse", "Octave down"], json!({})),
        ("delay", ["Retard", "Delay"], json!({})),
        ("phaser", ["Déphaseur", "Phase shifter"], json!({})),
        (
            "filter",
            ["Égaliseur", "Equalizer"],
            json!({ "shape": "peak", "freq": 800, "db": 6 }),
        ),
    ]
}

/// The panel over `area`, on screen.
pub fn show(
    scene: &Scene,
    open: &mut Open,
    code: &mut String,
    area: Rect,
    look: &Look,
) -> Option<Action> {
    let (l, now) = (ui::at(look.lang), look.now);
    let p = scene.painter;
    p.rect_filled(area, 0.0, BG_100);
    p.vline(
        area.left() + 0.5,
        area.y_range(),
        Stroke::new(1.0, LINE_100),
    );
    let part = open.part();
    let footed = part.is_some();
    let mut body = area;
    if footed {
        body.max.y -= FOOT;
    }
    // Each page starts from its top.
    let page = match (part, open.adding) {
        (Some(_), _) => open.picked.clone().unwrap_or_default(),
        (None, Some(_)) => "+".to_owned(),
        (None, None) if open.publishing => "publish".to_owned(),
        (None, None) => String::new(),
    };
    let mut action = None;
    let mut pane = within(scene, "panel", body);
    ScrollArea::vertical()
        .id_salt(("panel", page))
        .auto_shrink(false)
        .show(&mut pane, |pane| {
            let min = pane.min_rect().min + vec2(MARGIN, 18.0);
            let painter = pane
                .painter()
                .with_clip_rect(pane.clip_rect().intersect(body));
            let wide = body.width() - 2.0 * MARGIN;
            let end = {
                let scene = &Scene {
                    ui: pane,
                    painter: &painter,
                    ..*scene
                };
                match (part, open.adding) {
                    (Some(i), _) => editor(scene, open, i, min, wide, now, l),
                    (None, Some(before)) => tray(scene, open, before, min, wide, now, l),
                    (None, None) => {
                        let column = Column {
                            scene,
                            x: min.x,
                            wide,
                        };
                        let (end, asked) = if let Some(shown) = &open.shown {
                            publish::sheet(&column, open, shown, min.y, l)
                        } else if open.publishing {
                            publish::show(&column, open, code, min.y, look)
                        } else {
                            identity(scene, open, min, wide, now, l)
                        };
                        action = asked;
                        end
                    }
                }
            };
            pane.set_height((end + 16.0 - pane.min_rect().top()).max(body.height()));
        });
    if let Some(i) = open.part().filter(|_| footed) {
        let foot = Rect::from_min_max(pos2(area.left(), body.bottom()), area.max);
        footer(scene, open, i, foot, now, l);
    }
    action
}

fn part_name(open: &Open, i: usize) -> String {
    let name = open.work.circuit()[i].get("id").and_then(Json::as_str);
    name.unwrap_or_default().to_owned()
}

/// Under a part: heard or not, as it was, away.
fn footer(scene: &Scene, open: &mut Open, i: usize, rect: Rect, now: f64, l: usize) {
    let line = Stroke::new(1.0, LINE_100);
    scene.painter.hline(rect.x_range(), rect.top() + 0.5, line);
    let part = &open.work.circuit()[i];
    let mutes = !parts::is_control(part) && !parts::takes_two(part);
    let name = part_name(open, i);
    let muted = open.work.is_muted(&name);
    let restores = open.was.find(&name).is_some() && open.differs(i);
    let all = [
        (mutes, "mute", ["Écouter sans", "Hear without"], muted),
        (restores, "restore", ["Comme avant", "As it was"], false),
        (true, "remove", ["Retirer", "Remove"], false),
    ];
    let shown: Vec<_> = all.into_iter().filter(|b| b.0).collect();
    let min = rect.min + vec2(MARGIN, 13.0);
    let wide = rect.width() - 2.0 * MARGIN;
    for (k, (_, id, label, on)) in shown.into_iter().enumerate() {
        let place = tile(min, wide, 3, k, 36.0, 6.0);
        if button(scene, id, place, label[l], on) {
            match id {
                "mute" => open.put("mute", now, |w| w.mute(&name)),
                "restore" => {
                    let was = open.was.clone();
                    open.put("restore", now, |w| w.restore_part(i, &was))
                }
                _ => open.put("remove", now, |w| w.remove_part(i)),
            };
        }
    }
}

/// The title of a page of the panel, and a cross to leave it.
fn head(scene: &Scene, open: &mut Open, min: Pos2, wide: f32, name: &str, l: usize) {
    let at = min + vec2(0.0, 14.0);
    text(scene, at, Align2::LEFT_CENTER, name, 20.0, BOLD, INK_100);
    let at = pos2(min.x + wide - 10.0, min.y + 14.0);
    let cross: &[Line] = &[&[(4.0, 4.0), (16.0, 16.0)], &[(16.0, 4.0), (4.0, 16.0)]];
    if icon(scene, "leave", at, ["Fermer", "Close"][l], true, cross) {
        open.pick(None);
    }
}

/// Everything about the part `i`; where it ends.
fn editor(
    scene: &Scene,
    open: &mut Open,
    i: usize,
    min: Pos2,
    wide: f32,
    now: f64,
    l: usize,
) -> f32 {
    let part = open.work.circuit()[i].clone();
    let id = part_name(open, i);
    head(scene, open, min, wide, parts::name(&part)[l], l);
    if !parts::is_control(&part) {
        let ways: [(bool, &str, Both, Line); 2] = [
            (
                false,
                "earlier",
                ["Plus tôt dans le son", "Earlier in the sound"],
                &[(12.0, 4.0), (6.0, 10.0), (12.0, 16.0)],
            ),
            (
                true,
                "later",
                ["Plus tard dans le son", "Later in the sound"],
                &[(8.0, 4.0), (14.0, 10.0), (8.0, 16.0)],
            ),
        ];
        for (k, (later, key, label, line)) in ways.into_iter().enumerate() {
            let to = open.work.neighbour(i, later);
            let at = pos2(min.x + wide - 78.0 + 32.0 * k as f32, min.y + 14.0);
            if icon(scene, key, at, label[l], to.is_some(), &[line])
                && let Some(to) = to
            {
                open.put("move", now, |w| w.move_part(i, to));
                return min.y + 400.0;
            }
        }
    }
    let kind = parts::part(&part);
    let mut y = min.y + 32.0;
    y += paragraph(scene, pos2(min.x, y), wide, kind.says[l], INK_200) + 14.0;
    match kind.block {
        "clip" => y += curves::curve(scene, open, i, pos2(min.x, y), wide, now, l) + 14.0,
        "filter" => y += curves::response(scene, open, i, pos2(min.x, y), wide, now, l) + 18.0,
        _ => {}
    }
    for q in parts::params(&part) {
        y += value(
            scene,
            open,
            i,
            q,
            q.key,
            q.name[l],
            pos2(min.x, y),
            wide,
            now,
            l,
        ) + 12.0;
    }
    let circuit = open.work.circuit().to_vec();
    let inputs = sources(&circuit).swap_remove(i);
    let named = |id: &String| {
        let part = circuit
            .iter()
            .find(|b| b.get("id").and_then(Json::as_str) == Some(id));
        part.map_or(["Guitare", "Guitar"][l], |b| parts::name(b)[l])
    };
    if kind.block == "mix" {
        static LEVEL: Param = Param {
            key: "levels",
            name: ["Niveau", "Level"],
            unit: Unit::Percent,
            min: -1.5,
            max: 1.5,
            default: 1.0,
            log: false,
        };
        for (k, input) in inputs.iter().enumerate() {
            let at = pos2(min.x, y);
            let key = format!("levels.{k}");
            y += value(scene, open, i, &LEVEL, &key, named(input), at, wide, now, l) + 12.0;
        }
    }
    if let ("blend", [a, b, ..]) = (kind.block, &inputs[..]) {
        let (a, b) = (named(a), named(b));
        let says = [
            format!("De « {a} » à « {b} »."),
            format!("From “{a}” to “{b}”."),
        ];
        y += paragraph(scene, pos2(min.x, y), wide, &says[l], INK_200) + 12.0;
    }
    let text_of = |key: &str| part.get(key).and_then(Json::as_str).map(str::to_owned);
    let cuts = matches!(parts::shape(&part), "lowpass" | "highpass");
    match kind.block {
        "filter" if cuts => {
            let gentle = parts::gentle(&part);
            let names = [["Douce", "Gentle"], ["Raide", "Steep"]];
            let at = usize::from(!gentle);
            if let Some(k) = few(
                scene,
                "slope",
                ["Pente", "Slope"],
                &names,
                at,
                &mut y,
                min.x,
                wide,
                l,
            ) {
                open.put(&format!("{id} slope"), now, |w| {
                    w.choose(i, "slope", [6, 12][k].into())
                });
            }
        }
        "phaser" => {
            const STAGES: [i64; 5] = [2, 4, 6, 8, 12];
            let is = part.get("stages");
            let is = is.and_then(|v| v.as_f64().or_else(|| v.as_str()?.parse().ok()));
            let is = is.unwrap_or(4.0) as i64;
            let at = STAGES.iter().position(|s| *s == is).unwrap_or(1);
            let names = [["2", "2"], ["4", "4"], ["6", "6"], ["8", "8"], ["12", "12"]];
            if let Some(k) = few(
                scene,
                "stages",
                ["Étages", "Stages"],
                &names,
                at,
                &mut y,
                min.x,
                wide,
                l,
            ) {
                open.put(&format!("{id} stages"), now, |w| {
                    w.choose(i, "stages", STAGES[k].into())
                });
            }
        }
        "lfo" => {
            const WAVES: [&str; 3] = ["sine", "triangle", "square"];
            let is = text_of("wave").unwrap_or_default();
            let at = WAVES.iter().position(|w| *w == is).unwrap_or(0);
            let names = [
                ["Ronde", "Round"],
                ["Triangle", "Triangle"],
                ["Carrée", "Square"],
            ];
            if let Some(k) = few(
                scene,
                "wave",
                ["Forme", "Shape"],
                &names,
                at,
                &mut y,
                min.x,
                wide,
                l,
            ) {
                open.put(&format!("{id} wave"), now, |w| {
                    w.choose(i, "wave", WAVES[k].into())
                });
            }
        }
        _ => {}
    }
    y
}

/// A named choice among a few words, at `y`, which goes past it.
#[allow(clippy::too_many_arguments)]
fn few(
    scene: &Scene,
    key: &str,
    name: Both,
    options: &[Both],
    now: usize,
    y: &mut f32,
    x: f32,
    wide: f32,
    l: usize,
) -> Option<usize> {
    let at = pos2(x, *y + 9.0);
    text(
        scene,
        at,
        Align2::LEFT_CENTER,
        name[l],
        14.0,
        SEMI_BOLD,
        INK_100,
    );
    let rect = Rect::from_min_size(pos2(x, *y + 24.0), vec2(wide, 34.0));
    *y += 70.0;
    ui::words(scene, key, rect, options, l, now).filter(|k| *k != now)
}

/// The label of a knob or a screw, in the player's language.
pub fn label(work: &Work, control: &str, l: usize) -> String {
    let find = |list: &str| {
        let list = work.pedal.pointer(list)?.as_array()?;
        list.iter()
            .find(|k| k.get("id").and_then(Json::as_str) == Some(control))
    };
    let text = |v: Option<&Json>| match v? {
        Json::String(s) => Some(s.clone()),
        v => Some(v.get(["fr", "en"][l])?.as_str()?.to_owned()),
    };
    let knob = find("/knobs").and_then(|k| text(k.get("label")));
    let screw = || find("/sound/trims").and_then(|k| text(k.get("label")));
    knob.or_else(screw).unwrap_or_else(|| control.to_owned())
}

/// One value of the part `i`: fixed, or taken by a knob from one end to the
/// other; how high it is.
#[allow(clippy::too_many_arguments)]
fn value(
    scene: &Scene,
    open: &mut Open,
    i: usize,
    q: &'static Param,
    key: &str,
    name: &str,
    min: Pos2,
    wide: f32,
    now: f64,
    l: usize,
) -> f32 {
    const LIST: f32 = 116.0;
    let is = open.work.at(i, key, q.default);
    let bound = open.work.bound(i, key);
    let part = part_name(open, i);
    let tag = |what: &str| format!("{part} {key} {what}");
    let middle = min.y + 15.0;
    let right = min.x + wide;
    let said = parts::say(is, q.unit, l);
    text(
        scene,
        pos2(right, middle),
        Align2::RIGHT_CENTER,
        &said,
        14.0,
        SEMI_BOLD,
        INK_100,
    );
    let list = Rect::from_min_size(pos2(right - 74.0 - LIST, min.y), vec2(LIST, 30.0));
    let room = list.left() - 8.0 - min.x;
    let galley = scene.painter.layout(
        name.to_owned(),
        super::super::browser::font(14.0, MEDIUM),
        INK_100,
        room,
    );
    let at = pos2(min.x, middle - galley.size().y / 2.0);
    scene.painter.galley(at, galley, INK_100);

    // What turns it.
    let controls: Vec<(String, bool)> = open
        .work
        .controls()
        .map(|(c, screw)| (c.to_owned(), screw))
        .collect();
    let mut options = vec![["Fixe", "Fixed"][l].to_owned()];
    options.extend(controls.iter().map(|(c, _)| label(&open.work, c, l)));
    let count = |of: bool| controls.iter().filter(|(_, screw)| *screw == of).count();
    let mut new = Vec::new();
    if count(false) < KNOBS {
        options.push(["Nouveau bouton", "New knob"][l].to_owned());
        new.push(false);
    }
    if count(true) < TRIMS {
        options.push(["Nouvelle vis", "New screw"][l].to_owned());
        new.push(true);
    }
    let by = bound
        .as_ref()
        .and_then(|b| controls.iter().position(|(c, _)| *c == b.knob));
    let shown: Vec<&str> = options.iter().map(String::as_str).collect();
    let set_by = [format!("{name}, réglé par"), format!("{name}, set by")];
    let popup = format!("{part} {key}");
    let at = by.map_or(0, |k| k + 1);
    if let Some(k) = choice(scene, &mut open.popup, &popup, list, &set_by[l], &shown, at)
        && k != at
    {
        open.put(&tag("by"), now, |w| {
            let knob = match k.checked_sub(1) {
                None => None,
                Some(k) if k < controls.len() => Some(controls[k].0.clone()),
                Some(k) => w.add_control(new[k - controls.len()], name),
            };
            w.bind(i, q, key, knob.as_deref());
        });
        return 60.0;
    }

    let scale = Scale {
        min: q.min,
        max: q.max,
        log: q.log,
    };
    let handles = match &bound {
        Some(b) => {
            let ends = [
                ("bouton à 0", "knob at 0", b.from),
                ("bouton à 10", "knob at 10", b.to),
            ];
            let handle = |(fr, en, value)| Handle {
                label: format!("{name}, {}", [fr, en][l]),
                value,
            };
            ends.map(handle).into()
        }
        None => vec![Handle {
            label: name.to_owned(),
            value: is,
        }],
    };
    let rect = Rect::from_min_size(pos2(min.x, min.y + 34.0), vec2(wide, 24.0));
    let id = Id::unique(("track", &part, key));
    if let Some((k, to)) = track(scene, id, rect, scale, is, &handles) {
        if bound.is_some() {
            open.put(&tag(["from", "to"][k]), now, |w| {
                w.set_end(i, q, key, k == 1, to)
            });
        } else {
            open.put(&tag("value"), now, |w| w.slide(i, q, key, to));
        }
    }
    let Some(b) = bound else { return 60.0 };
    let say = |v: f64| parts::say(v, q.unit, l);
    let ends = [
        format!("À 0 : {}   À 10 : {}", say(b.from), say(b.to)),
        format!("At 0: {}   At 10: {}", say(b.from), say(b.to)),
    ];
    let at = pos2(min.x, min.y + 74.0);
    text(
        scene,
        at,
        Align2::LEFT_CENTER,
        &ends[l],
        13.0,
        MEDIUM,
        INK_300,
    );
    // A progression by ratio needs both ends on the same side of zero.
    if b.from * b.to > 0.0 {
        let ways: [(Taper, Both, Line); 3] = [
            (
                Taper::Lin,
                ["Régulière", "Even"],
                &[(2.0, 16.0), (18.0, 2.0)],
            ),
            (
                Taper::Exp,
                ["Lente puis rapide", "Slow then fast"],
                &[
                    (2.0, 16.0),
                    (9.0, 14.5),
                    (14.0, 11.0),
                    (16.8, 6.5),
                    (18.0, 2.0),
                ],
            ),
            (
                Taper::Inv,
                ["Rapide puis lente", "Fast then slow"],
                &[
                    (2.0, 16.0),
                    (3.2, 11.5),
                    (6.0, 7.0),
                    (11.0, 3.5),
                    (18.0, 2.0),
                ],
            ),
        ];
        for (k, (taper, label, line)) in ways.into_iter().enumerate() {
            let place = Rect::from_min_size(
                pos2(right - 118.0 + 40.0 * k as f32, min.y + 61.0),
                vec2(38.0, 26.0),
            );
            let id = Id::unique(("taper", &part, key, k));
            if pick(
                scene,
                id,
                place,
                label[l],
                b.taper == taper,
                |scene, ink| {
                    let min = place.center() - vec2(10.0, 9.0);
                    ui::draw(scene, min, 1.0, &[line], Stroke::new(1.8, ink));
                },
            ) {
                open.put(&tag("taper"), now, |w| w.set_taper(i, key, taper));
            }
        }
    }
    88.0
}

/// The parts to add before the place `before`.
fn tray(
    scene: &Scene,
    open: &mut Open,
    before: usize,
    min: Pos2,
    wide: f32,
    now: f64,
    l: usize,
) -> f32 {
    let title = ["Ajouter une pièce", "Add a part"][l];
    head(scene, open, min, wide, title, l);
    let top = min.y + 42.0;
    for (k, (block, name, more)) in drawer().into_iter().enumerate() {
        let place = tile(pos2(min.x, top), wide, 2, k, 116.0, 8.0);
        let mut like = json!({ "block": block });
        for (key, v) in more.as_object().into_iter().flatten() {
            like[key] = v.clone();
        }
        let id = Id::unique(("drawer", k));
        if pick(scene, id, place, name[l], false, |scene, ink| {
            let art = &scene.assets.art;
            let picture = parts::picture(&like);
            let ratio = art.ratio(picture);
            let high = 72.0_f32.min((place.width() - 16.0) / ratio);
            let c = pos2(place.center().x, place.top() + 46.0);
            let rect = Rect::from_center_size(c, vec2(high * ratio, high));
            art.paint(scene.painter, picture, rect, Color32::WHITE);
            let at = pos2(c.x, place.bottom() - 18.0);
            text(scene, at, Align2::CENTER_CENTER, name[l], 14.0, MEDIUM, ink);
        }) {
            let mut made = String::new();
            if open.put("add", now, |w| made = w.insert_part(before, block, &more)) {
                open.pick(Some(made));
            }
        }
    }
    top + 5.0 * 124.0
}

/// The name on the front, over `wide`; how high it is.
pub fn name(scene: &Scene, open: &mut Open, min: Pos2, wide: f32, now: f64, l: usize) -> f32 {
    let name = ["Nom", "Name"];
    title(scene, min, name[l]);
    let rect = Rect::from_min_size(min + vec2(0.0, 24.0), vec2(wide, 34.0));
    let is = open.work.name().to_owned();
    if let Some(words) = field(scene, &mut open.typed, "name", rect, name[l], &is)
        && !boreal_atelier::printed(&words, 1).trim().is_empty()
    {
        open.put("name", now, |w| w.set_name(&words));
    }
    72.0
}

/// The kind of effect.
pub fn kind(scene: &Scene, open: &mut Open, min: Pos2, wide: f32, now: f64, l: usize) -> f32 {
    let name = ["Sorte", "Kind"];
    title(scene, min, name[l]);
    let rect = Rect::from_min_size(min + vec2(0.0, 24.0), vec2(wide, 34.0));
    let kinds: Vec<&str> = KINDS.iter().map(|(_, name)| name[l]).collect();
    let at = KINDS.iter().position(|(k, _)| *k == open.work.category());
    let at = at.unwrap_or(0);
    if let Some(k) = choice(scene, &mut open.popup, "kind", rect, name[l], &kinds, at)
        && k != at
    {
        open.put("kind", now, |w| w.set_category(KINDS[k].0));
    }
    72.0
}

/// The paint of its box, among `paints`.
pub fn paint(
    scene: &Scene,
    open: &mut Open,
    min: Pos2,
    paints: &[Paint],
    now: f64,
    l: usize,
) -> f32 {
    title(scene, min, ["Peinture", "Paint"][l]);
    let paint = open
        .work
        .pedal
        .pointer("/face/paint")
        .and_then(Json::as_str);
    let paint = paint.unwrap_or_default().to_owned();
    for (k, one) in paints.iter().enumerate() {
        let c = pos2(
            min.x + 20.0 + 52.0 * (k % 6) as f32,
            min.y + 48.0 + 46.0 * (k / 6) as f32,
        );
        let on = one.hex.eq_ignore_ascii_case(&paint);
        let place = Rect::from_center_size(c, vec2(38.0, 38.0));
        let id = Id::unique(("paint", k));
        let r = super::super::browser::click(scene, place, id, || {
            egui::WidgetInfo::selected(egui::accesskit::Role::RadioButton, true, on, one.name[l])
        });
        let r = r.on_hover_text(one.name[l]);
        let color = Color32::from_hex(one.hex).unwrap_or(Color32::GRAY);
        scene.painter.circle_filled(c, 14.0, color);
        let edge = Stroke::new(1.0, super::super::browser::LINE_CONTROL);
        scene.painter.circle_stroke(c, 14.0, edge);
        let ring = if on {
            Some((EMBER_500, 2.5))
        } else {
            r.hovered().then_some((INK_200, 1.5))
        };
        if let Some((ink, width)) = ring {
            scene
                .painter
                .circle_stroke(c, 17.5, Stroke::new(width, ink));
        }
        if r.clicked() {
            open.put("paint", now, |w| w.set_paint(one.hex));
        }
    }
    126.0
}

/// What a field is, over it.
pub fn title(scene: &Scene, min: Pos2, name: &str) {
    let at = min + vec2(0.0, 9.0);
    text(
        scene,
        at,
        Align2::LEFT_CENTER,
        name,
        14.0,
        SEMI_BOLD,
        INK_100,
    );
}

/// The pedal itself: its name, its kind, its paint, what is written beside
/// its knobs and screws.
fn identity(
    scene: &Scene,
    open: &mut Open,
    min: Pos2,
    wide: f32,
    now: f64,
    l: usize,
) -> (f32, Option<Action>) {
    let mut y = min.y;
    let title = |y: f32, name: Both| title(scene, pos2(min.x, y), name[l]);
    let at = min + vec2(0.0, 14.0);
    let head = ["Nom et apparence", "Name and look"];
    text(scene, at, Align2::LEFT_CENTER, head[l], 20.0, BOLD, INK_100);
    y += 44.0;

    y += name(scene, open, pos2(min.x, y), wide, now, l);
    y += kind(scene, open, pos2(min.x, y), wide, now, l);
    y += paint(scene, open, pos2(min.x, y), &PAINTS, now, l);

    let controls: Vec<(String, bool)> = open
        .work
        .controls()
        .map(|(c, screw)| (c.to_owned(), screw))
        .collect();
    for (screws, name, most) in [
        (false, ["Boutons", "Knobs"], KNOBS),
        (true, ["Vis à l’intérieur", "Screws inside"], TRIMS),
    ] {
        let all: Vec<&String> = controls
            .iter()
            .filter(|(_, s)| *s == screws)
            .map(|(c, _)| c)
            .collect();
        title(y, name);
        y += 24.0;
        for control in &all {
            let rect = Rect::from_min_size(pos2(min.x, y), vec2(wide - 40.0, 32.0));
            let is = label(&open.work, control, l);
            let id = format!("label {control}");
            let says = [format!("Nom de {is}"), format!("Name of {is}")];
            if let Some(words) = field(scene, &mut open.typed, &id, rect, &says[l], &is)
                && !boreal_atelier::printed(&words, 1).trim().is_empty()
            {
                open.put(&id, now, |w| w.set_label(control, &words));
            }
            let at = pos2(min.x + wide - 17.0, y + 16.0);
            let says = [format!("Enlever {is}"), format!("Remove {is}")];
            let cross: &[Line] = &[&[(5.0, 5.0), (15.0, 15.0)], &[(15.0, 5.0), (5.0, 15.0)]];
            if icon(scene, &format!("drop {control}"), at, &says[l], true, cross) {
                open.put("drop", now, |w| w.drop_control(control));
            }
            y += 38.0;
        }
        if all.len() < most {
            let (label, new) = if screws {
                (["Ajouter une vis", "Add a screw"], ["Vis", "Screw"])
            } else {
                (["Ajouter un bouton", "Add a knob"], ["BOUTON", "KNOB"])
            };
            let rect = Rect::from_min_size(pos2(min.x, y), vec2(150.0, 32.0));
            if button(
                scene,
                if screws { "add screw" } else { "add knob" },
                rect,
                label[l],
                false,
            ) {
                open.put("add control", now, |w| {
                    let _ = w.add_control(screws, new[l]);
                });
            }
            y += 38.0;
        }
        y += 14.0;
    }

    let rect = Rect::from_min_size(pos2(min.x, y), vec2(wide, 36.0));
    let label = ["Supprimer cette pédale", "Delete this pedal"][l];
    let action = button(scene, "delete", rect, label, false).then_some(Action::Delete);
    (y + 36.0, action)
}
