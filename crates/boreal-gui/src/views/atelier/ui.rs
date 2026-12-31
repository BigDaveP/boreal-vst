//! What the pages of the workshop are made of: a column that fills from the
//! top, sliders, choices and text fields.

use super::super::browser::{
    BG_300, BG_400, INK_100, INK_200, INK_300, LINE_CONTROL, click, font, text, within,
};
use super::super::{Scene, settings::EMBER_500};
use crate::app::{BG_000, BOLD, MEDIUM, SEMI_BOLD};
use crate::atelier::Popup;
use crate::i18n::Lang;
use crate::widgets::knob::EMBER_300;
use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align2, Area, Color32, CursorIcon, Event, EventFilter, FontId, Galley, Id, Key, Margin, Order,
    Pos2, Rect, Response, ScrollArea, Sense, Shape, Stroke, StrokeKind, TextEdit, WidgetInfo,
    accesskit::Role, pos2, vec2,
};
use std::collections::HashMap;
use std::sync::Arc;

/// What the sound does, on the screens and the sliders.
pub const SIGNAL: Color32 = Color32::from_rgb(0x5f, 0xf2, 0xc6);
const GLASS: Color32 = Color32::from_rgb(0x0a, 0x17, 0x14);

/// A line of a drawing.
pub type Line<'a> = &'a [(f32, f32)];

/// The place of `lang` in a [`Both`].
pub fn at(lang: Lang) -> usize {
    usize::from(lang == Lang::En)
}

/// `words` from `min` on screen, `wide` at most; how high they are.
pub fn paragraph(scene: &Scene, min: Pos2, wide: f32, words: &str, ink: Color32) -> f32 {
    let galley = (scene.painter).layout(words.to_owned(), font(14.0, MEDIUM), ink, wide);
    let high = galley.size().y;
    scene.painter.galley(min, galley, ink);
    high
}

/// A small button; one that is `on` is filled.
pub fn button(scene: &Scene, id: &str, rect: Rect, label: &str, on: bool) -> bool {
    let r = click(scene, rect, Id::unique(("atelier", id)), || {
        WidgetInfo::labeled(Role::Button, true, label)
    });
    let p = scene.painter;
    let (fill, ink) = match (on, r.hovered()) {
        (true, false) => (EMBER_500, Color32::from_rgb(0x1a, 0x0d, 0x02)),
        (true, true) => (EMBER_300, Color32::from_rgb(0x1a, 0x0d, 0x02)),
        (false, false) => (BG_300, INK_100),
        (false, true) => (BG_400, INK_100),
    };
    p.rect_filled(rect, 5.0, fill);
    if r.has_focus() {
        let ring = Stroke::new(1.5, INK_100);
        p.rect_stroke(rect, 5.0, ring, StrokeKind::Inside);
    }
    let center = rect.center();
    text(
        scene,
        center,
        Align2::CENTER_CENTER,
        label,
        14.0,
        SEMI_BOLD,
        ink,
    );
    r.clicked()
}

/// A square button with a drawing: `lines` in a frame of 20 by 20.
pub fn icon(
    scene: &Scene,
    id: &str,
    center: Pos2,
    label: &str,
    enabled: bool,
    lines: &[Line],
) -> bool {
    let rect = Rect::from_center_size(center, vec2(34.0, 34.0));
    let mut ink = INK_300.gamma_multiply(0.5);
    let mut clicked = false;
    if enabled {
        let r = click(scene, rect, Id::unique(("atelier icon", id)), || {
            WidgetInfo::labeled(Role::Button, true, label)
        });
        let r = r.on_hover_text(label);
        ink = INK_200;
        if r.hovered() {
            scene.painter.rect_filled(rect, 5.0, BG_300);
            ink = INK_100;
        }
        clicked = r.clicked();
    }
    draw(
        scene,
        center - vec2(10.0, 10.0),
        1.0,
        lines,
        Stroke::new(1.8, ink),
    );
    clicked
}

/// `lines` from `min`, `one` times their size.
pub fn draw(scene: &Scene, min: Pos2, one: f32, lines: &[Line], stroke: Stroke) {
    for line in lines {
        let points = line.iter().map(|(x, y)| min + vec2(*x, *y) * one).collect();
        scene.painter.add(Shape::line(points, stroke));
    }
}

/// A field to type in, `now` its text while nobody types; what the player
/// just typed. `typed` keeps it while they do.
pub fn field(
    scene: &Scene,
    typed: &mut HashMap<String, String>,
    id: &str,
    rect: Rect,
    label: &str,
    now: &str,
) -> Option<String> {
    let name = format!("field {id}");
    let key = Id::unique(&name);
    let focused = scene.ui.memory(|m| m.has_focus(key));
    if !focused {
        typed.remove(id);
    }
    let mut words = typed.get(id).cloned().unwrap_or_else(|| now.to_owned());
    let r = edit(scene, &name, rect, label, "", &mut words);
    let changed = r.changed();
    if r.has_focus() || changed {
        typed.insert(id.to_owned(), words.clone());
    }
    changed.then_some(words)
}

/// A line of text that the player edits in place.
pub fn edit(
    scene: &Scene,
    name: &str,
    rect: Rect,
    label: &str,
    hint: &str,
    words: &mut String,
) -> Response {
    let p = scene.painter;
    p.rect_filled(rect, 4.0, BG_000);
    let inner = rect.shrink2(vec2(10.0, 0.0));
    let mut ui = within(scene, &format!("{name} box"), inner);
    ui.set_clip_rect(p.clip_rect().intersect(rect));
    let r = ui.add(
        TextEdit::singleline(words)
            .id(Id::unique(name))
            .frame(egui::Frame::NONE)
            .margin(Margin::ZERO)
            .min_size(inner.size())
            .align(Align2::LEFT_CENTER)
            .desired_width(inner.width())
            .font(font(14.0, MEDIUM))
            .text_color(INK_100)
            .hint_text(egui::RichText::new(hint).color(INK_300)),
    );
    r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, label));
    let edge = if r.has_focus() {
        EMBER_500
    } else {
        LINE_CONTROL
    };
    p.rect_stroke(rect, 4.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    r
}

/// A short text of `most` letters at most, on as many lines as `rect` holds.
pub fn sentence(
    scene: &Scene,
    name: &str,
    rect: Rect,
    label: &str,
    hint: &str,
    most: usize,
    words: &mut String,
) -> Response {
    let p = scene.painter;
    p.rect_filled(rect, 4.0, BG_000);
    let inner = rect.shrink2(vec2(10.0, 8.0));
    let mut ui = within(scene, &format!("{name} box"), inner);
    ui.set_clip_rect(p.clip_rect().intersect(rect));
    let r = ui.add(
        TextEdit::multiline(words)
            .id(Id::unique(name))
            .frame(egui::Frame::NONE)
            .margin(Margin::ZERO)
            .min_size(inner.size())
            .desired_width(inner.width())
            .desired_rows(1)
            .char_limit(most)
            .return_key(None)
            .font(font(14.0, MEDIUM))
            .text_color(INK_100)
            .hint_text(egui::RichText::new(hint).color(INK_300)),
    );
    r.widget_info(|| WidgetInfo::labeled(Role::MultilineTextInput, true, label));
    let edge = if r.has_focus() {
        EMBER_500
    } else {
        LINE_CONTROL
    };
    p.rect_stroke(rect, 4.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    r
}

/// `words` on one line of `wide` at most, cut with an ellipsis.
fn shortened(scene: &Scene, words: &str, font: FontId, wide: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(words.to_owned(), font, Color32::PLACEHOLDER);
    job.wrap = TextWrapping::truncate_at_width(wide);
    scene.painter.layout_job(job)
}

/// `words` centered on `at`, cut to `wide`.
pub fn centered(scene: &Scene, at: Pos2, wide: f32, words: &str, size: f32, ink: Color32) {
    let cut = shortened(scene, words, font(size, MEDIUM), wide);
    scene.painter.galley(at - cut.size() / 2.0, cut, ink);
}

/// A list to choose from: a button with the current one on it, and the
/// list under it while it is open. The one chosen.
pub fn choice(
    scene: &Scene,
    popup: &mut Option<Popup>,
    key: &str,
    rect: Rect,
    label: &str,
    options: &[&str],
    now: usize,
) -> Option<usize> {
    const ROW: f32 = 28.0;
    let shown = options.get(now).copied().unwrap_or("");
    let id = Id::unique(("choice", key));
    let r = click(scene, rect, id, || {
        WidgetInfo::labeled(Role::ComboBox, true, format!("{label}: {shown}"))
    });
    let p = scene.painter;
    let lit = r.hovered() || r.has_focus();
    p.rect_filled(rect, 4.0, BG_000);
    let edge = if lit { LINE_CONTROL } else { BG_300 };
    p.rect_stroke(rect, 4.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    let ink = if lit { INK_100 } else { INK_200 };
    let inside = rect.shrink2(vec2(9.0, 0.0));
    let words = shortened(scene, shown, font(14.0, MEDIUM), inside.width() - 14.0);
    let at = inside.left_center() - vec2(0.0, words.size().y / 2.0);
    p.galley(at, words, ink);
    let tip = inside.right_center() - vec2(4.0, 0.0);
    let arrow = [vec2(-4.0, -2.0), vec2(0.0, 2.0), vec2(4.0, -2.0)].map(|d| tip + d);
    p.add(Shape::line(arrow.into(), Stroke::new(1.5, ink)));

    let open = popup.as_ref().is_some_and(|p| p.key == key);
    if r.clicked() {
        *popup = (!open).then(|| Popup {
            key: key.to_owned(),
            under: rect,
        });
        return None;
    }
    if !open {
        return None;
    }
    let ctx = scene.ui.ctx();
    let window = ctx.content_rect();
    let high = (options.len() as f32 * ROW + 10.0).min(330.0);
    let wide = rect.width().max(190.0);
    let left = rect.left().min(window.right() - wide - 8.0);
    let below = rect.bottom() + 4.0;
    let top = if below + high > window.bottom() - 8.0 {
        (rect.top() - 4.0 - high).max(window.top() + 8.0)
    } else {
        below
    };
    let place = Rect::from_min_size(pos2(left, top), vec2(wide, high));
    let mut chosen = None;
    let list = id.with("list");
    // A click on what it hangs from may have put that in front of it.
    ctx.move_to_top(egui::LayerId::new(Order::Foreground, list));
    Area::new(list)
        .order(Order::Foreground)
        .fixed_pos(place.min)
        .constrain(false)
        .show(ctx, |ui| {
            ui.expand_to_include_rect(place);
            let painter = ui.painter().with_clip_rect(window);
            painter.rect_filled(
                place.translate(vec2(0.0, 6.0)).expand(2.0),
                7.0,
                Color32::from_black_alpha(120),
            );
            painter.rect_filled(place, 6.0, Color32::from_rgb(0x15, 0x1b, 0x24));
            let edge = Stroke::new(1.0, LINE_CONTROL);
            painter.rect_stroke(place, 6.0, edge, StrokeKind::Inside);
            let inner = place.shrink(5.0);
            let mut list = ui.new_child(egui::UiBuilder::new().max_rect(inner));
            ScrollArea::vertical()
                .id_salt((key, "scroll"))
                .auto_shrink(false)
                .show(&mut list, |ui| {
                    ui.set_height(options.len() as f32 * ROW);
                    let top = ui.min_rect().top();
                    let painter = ui.painter().with_clip_rect(ui.clip_rect());
                    let scene = &Scene {
                        ui,
                        painter: &painter,
                        ..*scene
                    };
                    for (i, option) in options.iter().enumerate() {
                        let row = Rect::from_min_size(
                            pos2(inner.left(), top + i as f32 * ROW),
                            vec2(inner.width(), ROW),
                        );
                        let r = click(scene, row, id.with(i), || {
                            WidgetInfo::selected(Role::ListBoxOption, true, i == now, *option)
                        });
                        if r.hovered() || i == now {
                            let fill = if i == now { BG_400 } else { BG_300 };
                            painter.rect_filled(row, 4.0, fill);
                        }
                        let (ink, family) = if i == now {
                            (INK_100, BOLD)
                        } else {
                            (INK_200, MEDIUM)
                        };
                        let words =
                            shortened(scene, option, font(14.0, family), row.width() - 16.0);
                        let at = row.left_center() + vec2(8.0, -words.size().y / 2.0);
                        painter.galley(at, words, ink);
                        if r.clicked() {
                            chosen = Some(i);
                        }
                    }
                });
        });
    // A click elsewhere closes it.
    let away = ctx.input(|i| {
        let at = i.pointer.interact_pos();
        i.pointer.any_pressed() && at.is_some_and(|at| !place.contains(at) && !rect.contains(at))
    });
    if chosen.is_some() || away {
        *popup = None;
    }
    chosen
}

/// The scale of a slider.
#[derive(Clone, Copy)]
pub struct Scale {
    pub min: f64,
    pub max: f64,
    /// By ratio.
    pub log: bool,
}

impl Scale {
    /// The place of `v`, from 0 to 1.
    pub fn place(self, v: f64) -> f64 {
        let v = v.clamp(self.min, self.max);
        if self.log {
            (v / self.min).ln() / (self.max / self.min).ln()
        } else {
            (v - self.min) / (self.max - self.min)
        }
    }

    pub fn value(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        if self.log {
            self.min * (self.max / self.min).powf(t)
        } else {
            self.min + (self.max - self.min) * t
        }
    }
}

/// One of a slider's handles: what it is, its value, and that value in
/// words.
pub struct Handle {
    pub label: String,
    pub value: f64,
}

/// A slider with one handle, or two for a value that a knob takes from one
/// end to the other, `now` being where it is. The handle moved, and where
/// to.
pub fn track(
    scene: &Scene,
    id: Id,
    rect: Rect,
    scale: Scale,
    now: f64,
    handles: &[Handle],
) -> Option<(usize, f64)> {
    let line = rect.shrink2(vec2(9.0, 0.0));
    let x = |v: f64| line.left() + line.width() * scale.place(v) as f32;
    let under = |at: Pos2| scale.value(f64::from((at.x - line.left()) / line.width()));
    let y = rect.center().y;
    let ui = scene.ui;
    let mut moved = None;

    let r = ui
        .interact(rect, id, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand);
    let holding = id.with("held");
    if let Some(at) = r.interact_pointer_pos() {
        let pressed = r.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed());
        if pressed {
            let far = |h: &Handle| (x(h.value) - at.x).abs();
            let all = handles.iter().enumerate();
            let near = all.min_by(|a, b| far(a.1).total_cmp(&far(b.1)));
            // Two in the same place: the one on the side of the pointer.
            let near = near.map_or(0, |(i, h)| {
                let same = handles.len() == 2 && far(&handles[0]) == far(&handles[1]);
                if same {
                    usize::from(at.x > x(h.value))
                } else {
                    i
                }
            });
            ui.data_mut(|d| d.insert_temp(holding, near));
        }
        let held: Option<usize> = ui.data(|d| d.get_temp(holding));
        if let Some(held) = held
            && ui.input(|i| i.pointer.primary_down())
            && handles
                .get(held)
                .is_some_and(|h| (x(h.value) - at.x).abs() > 0.25)
        {
            moved = Some((held, under(at)));
        }
    }

    let p = scene.painter;
    let slot = Rect::from_min_max(pos2(rect.left(), y - 3.0), pos2(rect.right(), y + 3.0));
    p.rect_filled(slot, 3.0, Color32::from_rgb(0x05, 0x07, 0x0a));
    let ends = match handles {
        [one] => {
            let zero = if scale.min < 0.0 { x(0.0) } else { rect.left() };
            (zero, x(one.value))
        }
        [a, b, ..] => (x(a.value), x(b.value)),
        [] => return None,
    };
    let fill = Rect::from_x_y_ranges(ends.0.min(ends.1)..=ends.0.max(ends.1), y - 3.0..=y + 3.0);
    p.rect_filled(fill, 3.0, LINE_CONTROL);
    if handles.len() > 1 {
        p.vline(x(now), y - 9.0..=y + 9.0, Stroke::new(2.0, SIGNAL));
    }
    for (i, handle) in handles.iter().enumerate() {
        let c = pos2(x(handle.value), y);
        let key = id.with(i);
        // For the keyboard only: the pointer goes through the track.
        let r = ui.interact(
            Rect::from_center_size(c, vec2(18.0, 18.0)),
            key,
            Sense::focusable_noninteractive(),
        );
        r.widget_info(|| WidgetInfo::slider(true, handle.value, &handle.label));
        if r.has_focus() {
            keep_arrows(ui, key);
            let steps = arrows(ui);
            if steps != 0.0 {
                let to = scale.value(scale.place(handle.value) + 0.01 * steps);
                moved = Some((i, to));
            }
        }
        p.circle_filled(c + vec2(0.0, 1.5), 9.0, Color32::from_black_alpha(120));
        let last = i == 1;
        p.circle_filled(c, 8.5, if last { EMBER_500 } else { INK_200 });
        p.circle_filled(
            c - vec2(0.0, 1.5),
            6.0,
            if last { EMBER_300 } else { INK_100 },
        );
        if r.has_focus() {
            p.circle_stroke(c, 11.5, Stroke::new(1.5, EMBER_500));
        }
    }
    moved
}

/// The arrow keys turn the control `key`, which has the focus: they do not
/// go to the next one.
pub fn keep_arrows(ui: &egui::Ui, key: Id) {
    let filter = EventFilter {
        horizontal_arrows: true,
        vertical_arrows: true,
        ..EventFilter::default()
    };
    ui.memory_mut(|m| m.set_focus_lock_filter(key, filter));
}

/// The arrow keys pressed in this frame: up and right count for one, a
/// tenth with Shift.
pub fn arrows(ui: &egui::Ui) -> f64 {
    ui.input(|i| {
        let steps = i.events.iter().map(|e| match e {
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => {
                let way = match key {
                    Key::ArrowUp | Key::ArrowRight => 1.0,
                    Key::ArrowDown | Key::ArrowLeft => -1.0,
                    _ => 0.0,
                };
                way * if modifiers.shift { 0.1 } else { 1.0 }
            }
            _ => 0.0,
        });
        steps.sum()
    })
}

/// The glass that a curve is drawn on.
pub fn screen(scene: &Scene, rect: Rect) {
    scene.painter.rect_filled(rect, 4.0, GLASS);
    let edge = Stroke::new(1.0, Color32::BLACK);
    scene
        .painter
        .rect_stroke(rect, 4.0, edge, StrokeKind::Outside);
}

/// Things side by side in a column, all as wide: the place of the `i`th of
/// `n` on lines of `across`.
pub fn tile(min: Pos2, wide: f32, across: usize, i: usize, high: f32, gap: f32) -> Rect {
    let one = (wide - gap * (across - 1) as f32) / across as f32;
    let (row, column) = ((i / across) as f32, (i % across) as f32);
    let at = min + vec2(column * (one + gap), row * (high + gap));
    Rect::from_min_size(at, vec2(one, high))
}

/// A choice among a few, drawn by `show` with its ink; whether it was
/// clicked.
pub fn pick(
    scene: &Scene,
    id: Id,
    rect: Rect,
    label: &str,
    on: bool,
    show: impl FnOnce(&Scene, Color32),
) -> bool {
    let r = click(scene, rect, id, || {
        WidgetInfo::selected(Role::RadioButton, true, on, label)
    });
    let p = scene.painter;
    if on {
        p.rect_filled(rect, 5.0, BG_400);
    } else {
        let edge = if r.hovered() { LINE_CONTROL } else { BG_300 };
        p.rect_stroke(rect, 5.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    }
    show(scene, if on || r.hovered() { INK_100 } else { INK_200 });
    r.clicked()
}

/// Words side by side, one of them chosen; the one clicked.
pub fn words(
    scene: &Scene,
    key: &str,
    rect: Rect,
    options: &[[&str; 2]],
    l: usize,
    now: usize,
) -> Option<usize> {
    let mut chosen = None;
    for (i, name) in options.iter().enumerate() {
        let tile = tile(rect.min, rect.width(), options.len(), i, rect.height(), 5.0);
        let id = Id::unique(("words", key, i));
        if pick(scene, id, tile, name[l], i == now, |scene, ink| {
            let family = if i == now { SEMI_BOLD } else { MEDIUM };
            text(
                scene,
                tile.center(),
                Align2::CENTER_CENTER,
                name[l],
                14.0,
                family,
                ink,
            );
        }) {
            chosen = Some(i);
        }
    }
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slider_goes_there_and_back() {
        for scale in [
            Scale {
                min: -24.0,
                max: 24.0,
                log: false,
            },
            Scale {
                min: 20.0,
                max: 20_000.0,
                log: true,
            },
        ] {
            for t in [0.0, 0.3, 1.0] {
                assert!((scale.place(scale.value(t)) - t).abs() < 1e-9);
            }
            assert_eq!(scale.value(7.0), scale.max);
        }
    }
}
