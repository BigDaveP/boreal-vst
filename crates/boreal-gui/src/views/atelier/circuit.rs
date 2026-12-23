//! The circuit of a pedal on its board: its parts, which can be picked,
//! moved and taken away, and the traces between them.

use super::super::browser::{INK_200, LINE_CONTROL, click, font, text, within};
use super::super::{Scene, settings::EMBER_500};
use super::plan::{Cell, Plan};
use super::ui;
use crate::app::{MEDIUM, SEMI_BOLD};
use crate::atelier::{Carried, Open};
use crate::i18n::Lang;
use crate::widgets::knob::EMBER_300;
use boreal_atelier::{Work, parts};
use egui::epaint::Mesh;
use egui::{
    Align2, Color32, CursorIcon, Id, Key, Modifiers, PointerButton, Rect, ScrollArea, Sense, Shape,
    Stroke, StrokeKind, WidgetInfo, accesskit::Role, vec2,
};
use serde_json::Value as Json;

const COPPER: Color32 = Color32::from_rgb(0x6b, 0x53, 0x32);
const PRINTED: Color32 = Color32::from_rgb(0xea, 0xdf, 0xc8);

/// Where a part goes when it lands before the place `before`, counted
/// without it.
fn landing(part: usize, before: usize) -> usize {
    if before > part { before - 1 } else { before }
}

/// The board over `area`, on screen; `held` is the knob being turned.
pub fn show(scene: &Scene, open: &mut Open, area: Rect, held: Option<&str>, now: f64, lang: Lang) {
    let l = ui::at(lang);
    let work = open.work.clone();
    let circuit = work.circuit();
    let mut plan = Plan::new(circuit, area.size());
    plan.lower((area.height() - plan.height).max(0.0) * 0.4);
    let p = scene.painter;
    let mut mesh = Mesh::default();
    let rgb = Color32::from_rgb;
    for (at, color) in [
        (area.left_top(), rgb(0x2b, 0x2f, 0x33)),
        (area.right_top(), rgb(0x1f, 0x23, 0x27)),
        (area.right_bottom(), rgb(0x17, 0x19, 0x1c)),
        (area.left_bottom(), rgb(0x1f, 0x23, 0x27)),
    ] {
        mesh.colored_vertex(at, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(Shape::mesh(mesh));

    let mut pane = within(scene, "circuit", area);
    ScrollArea::vertical()
        .id_salt(("circuit", open.pedal))
        .auto_shrink(false)
        .show(&mut pane, |pane| {
            pane.set_height(plan.height.max(area.height()));
            let origin = pane.min_rect().min.to_vec2();
            let painter = pane
                .painter()
                .with_clip_rect(pane.clip_rect().intersect(area));
            let scene = &Scene {
                ui: pane,
                painter: &painter,
                ..*scene
            };
            for (lines, wide) in [(&plan.links, 2.5), (&plan.wires, 5.0)] {
                for line in lines {
                    let points = line.iter().map(|at| *at + origin).collect();
                    painter.add(Shape::line(points, Stroke::new(wide, COPPER)));
                }
            }
            let landing = open.carried.and_then(|c| {
                let cell = plan.cells.iter().find(|k| k.part == c.part as isize)?;
                Some(plan.nearest(cell.at + c.by))
            });
            gaps(scene, open, &plan, landing, l);
            ends(scene, &plan, &work, l);
            let carried = open.carried.map(|c| c.part as isize);
            let parts = plan.cells[1..plan.cells.len() - 1].iter();
            let mut last = None;
            for cell in parts.chain(&plan.drivers) {
                if carried == Some(cell.part) {
                    last = Some(cell);
                    continue;
                }
                part(scene, open, &plan, &work, cell, held, now, l);
            }
            // Over the others.
            if let Some(cell) = last {
                part(scene, open, &plan, &work, cell, held, now, l);
            }
        });
}

/// The guitar, and where the sound goes next.
fn ends(scene: &Scene, plan: &Plan, work: &Work, l: usize) {
    let after = parts::goes_after(work.category());
    let out = if after {
        ["Sortie", "Output"]
    } else {
        ["Ampli", "Amp"]
    };
    let ends = [
        (plan.cells.first(), ["Guitare", "Guitar"]),
        (plan.cells.last(), out),
    ];
    let origin = scene.ui.min_rect().min.to_vec2();
    let p = scene.painter;
    for (cell, name) in ends {
        let Some(cell) = cell else { continue };
        let c = cell.at + origin;
        let r = plan.art * 0.3;
        p.circle_filled(c + vec2(3.0, 5.0), r, Color32::from_black_alpha(110));
        for (k, gray) in [
            (1.0, 0x3a),
            (0.94, 0xaa),
            (0.78, 0x78),
            (0.62, 0xc9),
            (0.5, 0x2b),
        ] {
            p.circle_filled(c, r * k, Color32::from_gray(gray));
        }
        p.circle_filled(c, r * 0.38, Color32::BLACK);
        let at = c + vec2(0.0, plan.art / 2.0 + 2.0);
        text(
            scene,
            at,
            Align2::CENTER_TOP,
            name[l],
            14.0,
            SEMI_BOLD,
            PRINTED,
        );
    }
}

/// Between the parts: where one can be added, or land.
fn gaps(scene: &Scene, open: &mut Open, plan: &Plan, landing: Option<usize>, l: usize) {
    let origin = scene.ui.min_rect().min.to_vec2();
    let p = scene.painter;
    for (i, gap) in plan.gaps.iter().enumerate() {
        let c = gap.at + origin;
        let rect = Rect::from_center_size(c, vec2(32.0, 32.0));
        let label = [
            format!("Ajouter une pièce ici, position {}", i + 1),
            format!("Add a part here, position {}", i + 1),
        ];
        let r = click(scene, rect, Id::unique(("gap", i)), || {
            WidgetInfo::labeled(Role::Button, true, &label[l])
        });
        let on = open.adding == Some(gap.before) || landing == Some(i);
        let lit = on || r.hovered();
        let (ring, middle, ink) = if lit {
            (EMBER_500, EMBER_500, Color32::from_rgb(0x1a, 0x0d, 0x02))
        } else {
            let copper = Color32::from_rgb(0xb9, 0x8d, 0x4a);
            (copper, Color32::from_rgb(0x17, 0x19, 0x1c), PRINTED)
        };
        p.circle_filled(c, 10.5, ring);
        p.circle_filled(c, 7.5, middle);
        let line = Stroke::new(1.6, ink);
        for d in [vec2(4.0, 0.0), vec2(0.0, 4.0)] {
            p.line_segment([c - d, c + d], line);
        }
        if r.clicked() {
            let same = open.adding == Some(gap.before);
            open.pick(None);
            open.adding = (!same).then_some(gap.before);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn part(
    scene: &Scene,
    open: &mut Open,
    plan: &Plan,
    work: &Work,
    cell: &Cell,
    held: Option<&str>,
    now: f64,
    l: usize,
) {
    let i = cell.part as usize;
    let b = &work.circuit()[i];
    let name = b.get("id").and_then(Json::as_str).unwrap_or_default();
    let said = parts::name(b)[l];
    let picked = open.picked.as_deref() == Some(name);
    let origin = scene.ui.min_rect().min.to_vec2();
    let carried = open.carried.filter(|c| c.part == i);
    let c = cell.at + origin + carried.map_or(egui::Vec2::ZERO, |c| c.by);
    let top = c.y - plan.art / 2.0;
    let body = Rect::from_min_size(
        egui::pos2(c.x - plan.cell / 2.0 + 14.0, top - 2.0),
        vec2(plan.cell - 28.0, plan.art + 54.0),
    );

    let id = Id::unique(("part", name));
    let sense = if parts::is_control(b) {
        Sense::click()
    } else {
        Sense::click_and_drag()
    };
    let at_rest = body.translate(-carried.map_or(egui::Vec2::ZERO, |c| c.by));
    let r = scene.ui.interact(at_rest, id, sense);
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, picked, said));
    let r = r.on_hover_cursor(if carried.is_some() {
        CursorIcon::Grabbing
    } else {
        CursorIcon::PointingHand
    });
    if r.clicked() {
        open.pick((!picked).then(|| name.to_owned()));
    }
    if r.drag_started_by(PointerButton::Primary) {
        open.carried = Some(Carried {
            part: i,
            by: egui::Vec2::ZERO,
        });
    }
    if let Some(carried) = &mut open.carried
        && carried.part == i
    {
        carried.by += r.drag_delta();
        if !scene.ui.input(|i| i.pointer.primary_down()) {
            let gap = plan.gaps[plan.nearest(cell.at + carried.by)];
            open.carried = None;
            let to = landing(i, gap.before);
            if to != i {
                open.put("move", now, |w| w.move_part(i, to));
            }
        }
    }
    if r.has_focus() {
        let (gone, earlier, later) = scene.ui.input_mut(|input| {
            (
                input.consume_key(Modifiers::NONE, Key::Delete)
                    || input.consume_key(Modifiers::NONE, Key::Backspace),
                input.consume_key(Modifiers::ALT, Key::ArrowLeft),
                input.consume_key(Modifiers::ALT, Key::ArrowRight),
            )
        });
        if gone {
            open.put("remove", now, |w| w.remove_part(i));
        } else if earlier || later {
            let to = work.neighbour(i, later);
            if let Some(to) = to.filter(|_| !parts::is_control(b)) {
                open.put("move", now, |w| w.move_part(i, to));
            }
        }
    }

    let picture = parts::picture(b);
    let size = plan.picture(scene.assets.art.ratio(picture));
    let muted = work.is_muted(name);
    let tint = if muted {
        Color32::from_white_alpha(64)
    } else {
        Color32::WHITE
    };
    let p = scene.painter;
    let art = Rect::from_center_size(c, size);
    scene.assets.art.paint(p, picture, art, tint);
    if carried.is_some() {
        return;
    }
    let turned = held.is_some_and(|k| work.knobs_of(i).iter().any(|n| n == k));
    let ring = if picked {
        Some(EMBER_500)
    } else if turned {
        Some(EMBER_300)
    } else if r.hovered() || r.has_focus() {
        Some(LINE_CONTROL)
    } else {
        None
    };
    if let Some(ring) = ring {
        let edge = Stroke::new(2.0, ring);
        p.rect_stroke(body, 6.0, edge, StrokeKind::Outside);
    }
    let wide = plan.cell - 30.0;
    let mut job =
        egui::text::LayoutJob::simple(said.to_owned(), font(14.0, SEMI_BOLD), PRINTED, wide);
    job.halign = egui::Align::Center;
    if muted {
        for s in &mut job.sections {
            s.format.strikethrough = Stroke::new(1.5, PRINTED);
        }
    }
    let galley = p.layout_job(job);
    let y = top + plan.art + 2.0;
    let high = galley.size().y;
    p.galley(egui::pos2(c.x, y), galley, PRINTED);
    let changed = open.differs(i);
    let gist = parts::gist(b, &work.values, l);
    let ink = if changed { EMBER_300 } else { INK_200 };
    let at = egui::pos2(c.x, y + high);
    text(scene, at, Align2::CENTER_TOP, &gist, 14.0, MEDIUM, ink);
}

#[cfg(test)]
mod tests {
    use super::landing;

    #[test]
    fn a_part_lands_where_it_is_let_go() {
        // Before itself, or just after: it stays.
        assert_eq!((landing(2, 2), landing(2, 3)), (2, 2));
        assert_eq!((landing(2, 0), landing(2, 5)), (0, 4));
    }
}
