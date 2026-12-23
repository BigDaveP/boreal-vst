//! The pedal browser, in place of the floor and the amp: the whole signal
//! on one line, then the categories, the pedals on their shelves, and the
//! chosen one close up. The chosen one is heard in its place, with or
//! without, before it is kept. A pedal can also be dragged from its shelf
//! to the line, along the line, or off it.

use super::settings::EMBER_500;
use super::{Scene, cables, floor, glyphs, stage};
use crate::app::{BG_000, BOLD, MEDIUM, SEMI_BOLD};
use crate::board::{Board, Guest, TN1};
use crate::catalog::{self, Entry, Shelf, Sort};
use crate::favorites::Favorites;
use crate::i18n::{Lang, Text, tr};
use crate::layout::{AMP, LINE_ZONE, Line, PEDAL};
use crate::tuner_logic::Lights;
use crate::widgets::knob::EMBER_300;
use crate::widgets::model;
use egui::epaint::{Mesh, Shape};
use egui::{
    Align2, Color32, CursorIcon, FontFamily, FontId, Id, Margin, Painter, Pos2, Rect, Response,
    ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, WidgetInfo, accesskit::Role,
    pos2, vec2,
};
use std::sync::atomic::Ordering;

// Design-system tokens (`design/project/tokens.json`, Stage theme).
pub const INK_100: Color32 = Color32::from_rgb(0xee, 0xf1, 0xf4);
pub const INK_200: Color32 = Color32::from_rgb(0xa7, 0xb0, 0xbc);
pub(super) const INK_300: Color32 = Color32::from_rgb(0x85, 0x90, 0xa0);
pub(super) const BG_100: Color32 = Color32::from_rgb(0x0e, 0x13, 0x1a);
pub(super) const BG_300: Color32 = Color32::from_rgb(0x1e, 0x25, 0x30);
pub(super) const BG_400: Color32 = Color32::from_rgb(0x28, 0x30, 0x3c);
pub(super) const LINE_100: Color32 = Color32::from_rgb(0x1f, 0x27, 0x31);
pub const LINE_CONTROL: Color32 = Color32::from_rgb(0x6c, 0x78, 0x88);

const W: f32 = 1200.0;
const H: f32 = 870.0;
const TOP: f32 = LINE_ZONE.max.y;
/// The widths of the list on the left and of the chosen pedal on the right.
const LIST_W: f32 = 206.0;
const DETAIL_W: f32 = 286.0;
/// The bar over the shelves.
const HEAD: f32 = 58.0;
const GRID: Rect = Rect {
    min: pos2(LIST_W, TOP + HEAD),
    max: pos2(W - DETAIL_W, H),
};
const COLUMNS: usize = 5;
/// A pedal on its shelf.
const SHELF_ZOOM: f32 = 98.0 / PEDAL.x;
/// The shelf's edge, which carries the names; the room over a pedal.
const PLANK: f32 = 40.0;
const OVER: f32 = 21.0;

/// What the browser remembers while it is open.
#[derive(Clone, Debug, Default)]
pub struct Browser {
    pub shelf: Shelf,
    pub sort: Sort,
    pub query: String,
    /// The pedal close up, by its identifier.
    pub chosen: Option<&'static str>,
    /// The chosen pedal itself, when it comes from L'atelier.
    pub guest: Option<Guest>,
    /// It is heard without the chosen pedal.
    pub without: bool,
}

impl Browser {
    /// The board with the chosen pedal at its place, whether it is kept or
    /// not: what the line shows.
    pub fn shown(&self, saved: &Board) -> Board {
        let mut board = saved.clone();
        if let Some(id) = self.chosen.filter(|id| !saved.holds(id)) {
            match &self.guest {
                Some(guest) => {
                    board.put_guest(id, guest.clone(), saved.usual_place_of(guest));
                }
                None => board.put(id, saved.usual_place(id)),
            }
        }
        board
    }

    /// What is heard when it is not the saved board.
    pub fn trial(&self, saved: &Board) -> Option<Board> {
        let id = self.chosen.filter(|id| *id != TN1)?;
        match (saved.holds(id), self.without) {
            // No seat is left for it.
            (false, false) if !self.shown(saved).holds(id) => None,
            (false, false) => Some(self.shown(saved)),
            (true, true) => {
                let mut board = saved.clone();
                board.take(id);
                Some(board)
            }
            _ => None,
        }
    }
}

pub struct Look<'a> {
    pub line: &'a Line,
    pub saved: &'a Board,
    /// The pedal the player holds.
    pub held: Option<&'a str>,
    pub favorites: &'a Favorites,
    pub lights: &'a Lights,
    pub lang: Lang,
}

/// What a click or a drag in the browser asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Close,
    Choose(&'static str),
    Keep(&'static str),
    Remove(&'static str),
    Star(&'static str, bool),
    Grab(&'static str),
    /// To L'atelier with it, or to its first page.
    Workshop(Option<&'static str>),
}

pub(super) fn font(size: f32, family: &str) -> FontId {
    FontId::new(size, FontFamily::Name(family.into()))
}

/// `text` painted at `at`, on screen. Returns its place.
pub fn text(
    scene: &Scene,
    at: Pos2,
    align: Align2,
    text: &str,
    size: f32,
    family: &str,
    ink: Color32,
) -> Rect {
    scene.painter.text(at, align, text, font(size, family), ink)
}

/// `rect` from `top` to `bottom`.
fn gradient(painter: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    for (at, color) in [
        (rect.left_top(), top),
        (rect.right_top(), top),
        (rect.right_bottom(), bottom),
        (rect.left_bottom(), bottom),
    ] {
        mesh.colored_vertex(at, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

/// The warm light behind a pedal, `reach` wide and high from its middle.
pub(super) fn spot(painter: &Painter, at: Pos2, reach: egui::Vec2) {
    const SIDES: u32 = 48;
    // From the middle outwards.
    const RINGS: [(f32, u8); 4] = [(0.0, 66), (0.35, 44), (0.6, 18), (1.0, 0)];
    let mut mesh = Mesh::default();
    for (r, alpha) in RINGS {
        for i in 0..SIDES {
            let a = std::f32::consts::TAU * i as f32 / SIDES as f32;
            let color = Color32::from_rgba_unmultiplied(0xff, 0xc4, 0x88, alpha);
            mesh.colored_vertex(at + r * vec2(a.cos() * reach.x, a.sin() * reach.y), color);
        }
    }
    for ring in 0..RINGS.len() as u32 - 1 {
        for i in 0..SIDES {
            let (a, b) = (ring * SIDES + i, ring * SIDES + (i + 1) % SIDES);
            mesh.add_triangle(a, b, a + SIDES);
            mesh.add_triangle(b, b + SIDES, a + SIDES);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// A click in `rect`, on screen.
pub(super) fn click(scene: &Scene, rect: Rect, id: Id, info: impl Fn() -> WidgetInfo) -> Response {
    let r = scene
        .ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    r.widget_info(info);
    if r.has_focus() {
        let ring = Stroke::new(1.5, EMBER_500);
        scene
            .painter
            .rect_stroke(rect, 4.0, ring, StrokeKind::Inside);
    }
    r
}

/// A part of the window, `rect` on screen, for egui's own widgets.
pub(super) fn within(scene: &Scene, name: &str, rect: Rect) -> Ui {
    let builder = UiBuilder::new()
        .layer_id(scene.ui.layer_id())
        .max_rect(rect);
    Ui::new(scene.ui.ctx().clone(), Id::unique(name), builder)
}

/// Runs `show` with a scene whose painter is `opacity` strong.
pub(super) fn faded(scene: &Scene, opacity: f32, show: impl FnOnce(&Scene)) {
    let mut painter = scene.painter.clone();
    painter.multiply_opacity(opacity);
    show(&Scene {
        painter: &painter,
        ..*scene
    });
}

/// The browser for this frame. What the list, the sort and the search
/// choose changes `browser` at once; the rest is asked for.
pub fn show(scene: &Scene, browser: &mut Browser, look: &Look) -> Option<Action> {
    let window = Rect::from_min_size(scene.origin, vec2(W, H));
    let o = scene.origin.to_vec2();
    let mut action = line(scene, browser, look);
    let fill = |rect: Rect, color| scene.painter.rect_filled(rect.translate(o), 0.0, color);
    fill(Rect::from_x_y_ranges(0.0..=W, TOP..=H), BG_100);
    action = shelves(scene, browser, look).or(action);
    head(scene, browser, look.lang);
    list(scene, browser, look);
    action = detail(scene, browser, look).or(action);
    let edge = Stroke::new(1.0, LINE_100);
    let p = scene.painter;
    p.hline(window.x_range(), o.y + TOP + 0.5, edge);
    for x in [LIST_W - 0.5, W - DETAIL_W + 0.5] {
        p.vline(o.x + x, o.y + TOP..=window.bottom(), edge);
    }
    action
}

// ---------------------------------------------------------------- the line

fn line(scene: &Scene, browser: &Browser, look: &Look) -> Option<Action> {
    let o = scene.origin.to_vec2();
    let painter = scene.painter.with_clip_rect(LINE_ZONE.translate(o));
    let scene = &Scene {
        painter: &painter,
        ..*scene
    };
    scene.object("floor").body();
    let bypass = scene.shared.tuner_bypass.load(Ordering::Relaxed);
    cables::on_line(scene, look.line, bypass);
    let zoom = look.line.amp.width() / AMP.x;
    let amp = scene.object_at(model::object(scene.bridge), look.line.amp.min, zoom);
    let shade = look.line.amp.expand(1.0).translate(o + vec2(0.0, 3.0));
    painter.rect_filled(shade, 5.0, Color32::from_black_alpha(120));
    stage::head(&amp, false);

    let mut action = None;
    let zoom = look.line.zoom;
    for spot in &look.line.spots {
        let rect = spot.rect.translate(o);
        if look.held == Some(spot.pedal.as_str()) {
            floor::empty_place(scene, spot.rect, zoom);
            continue;
        }
        let Some(entry) = scene.pedal(&spot.pedal) else {
            floor::unknown(scene, spot, zoom);
            continue;
        };
        let chosen = browser.chosen == Some(entry.id);
        let sense = if entry.id == TN1 {
            Sense::click()
        } else {
            Sense::click_and_drag()
        };
        let id = Id::unique(("line", entry.id));
        let r = scene.ui.interact(rect, id, sense);
        r.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen, &*entry.name));
        let r = r.on_hover_cursor(CursorIcon::PointingHand);
        if r.clicked() {
            action = Some(Action::Choose(entry.id));
        }
        if entry.id != TN1 && r.drag_started_by(egui::PointerButton::Primary) {
            action = Some(Action::Grab(entry.id));
        }
        let strength = if chosen && browser.without { 0.4 } else { 1.0 };
        faded(scene, strength, |scene| {
            floor::paint(scene, entry, spot.rect.min, zoom, look.lights, false);
        });
        if chosen || r.has_focus() {
            let ring = Stroke::new(2.0, EMBER_500);
            let kind = StrokeKind::Outside;
            painter.rect_stroke(rect.expand(3.0), 7.0, ring, kind);
        }
    }
    action
}

// ------------------------------------------------------------ the shelves

/// The title of what is on the shelves, the order they are in, the search.
fn head(scene: &Scene, browser: &mut Browser, lang: Lang) {
    let o = scene.origin.to_vec2();
    let bar = Rect::from_min_max(pos2(LIST_W, TOP), pos2(W - DETAIL_W, TOP + HEAD));
    scene.painter.rect_filled(bar.translate(o), 0.0, BG_100);
    let searching = !browser.query.trim().is_empty();
    let title = match browser.shelf {
        _ if searching => tr(Text::Results, lang),
        Shelf::All => tr(Text::AllPedals, lang),
        Shelf::Favorites => tr(Text::Favorites, lang),
        Shelf::Mine => tr(Text::MyPedals, lang),
        Shelf::Of(category) => category.name(lang),
    };
    let middle = TOP + HEAD / 2.0;
    let at = pos2(LIST_W + 24.0, middle) + o;
    text(scene, at, Align2::LEFT_CENTER, title, 22.0, BOLD, INK_100);

    let search = Rect::from_min_size(pos2(GRID.right() - 264.0, TOP + 13.0), vec2(240.0, 32.0));
    let one_kind = matches!(browser.shelf, Shelf::Of(_)) && !searching;
    let name = match browser.sort {
        Sort::Bite if one_kind => Text::SortBite,
        Sort::Bite => Text::SortCategory,
        Sort::Name => Text::SortName,
    };
    let name = tr(name, lang);
    let galley = scene
        .painter
        .layout_no_wrap(name.to_owned(), font(14.0, MEDIUM), INK_200);
    let right = search.left() - 24.0;
    let size = galley.size() + vec2(30.0, 12.0);
    let rect = Rect::from_min_size(pos2(right - size.x, middle - size.y / 2.0), size);
    let rect = rect.translate(o);
    let r = click(scene, rect, Id::unique("sort"), || {
        WidgetInfo::labeled(Role::Button, true, name)
    });
    let ink = if r.hovered() { INK_100 } else { INK_200 };
    let at = rect.left_center() + vec2(6.0, -galley.size().y / 2.0);
    scene
        .painter
        .galley_with_override_text_color(at, galley, ink);
    // Two ways to sort: a click goes to the other.
    let c = rect.right_center() - vec2(9.0, 0.0);
    for (x, up) in [(-3.0, -1.0), (3.0, 1.0)] {
        let tip = c + vec2(x, 5.0 * up);
        let line = Stroke::new(1.4, ink);
        let p = scene.painter;
        p.line_segment([tip, tip - vec2(0.0, 10.0 * up)], line);
        p.line_segment([tip, tip + vec2(-2.6, -2.8 * up)], line);
        p.line_segment([tip, tip + vec2(2.6, -2.8 * up)], line);
    }
    if r.clicked() {
        browser.sort = match browser.sort {
            Sort::Bite => Sort::Name,
            Sort::Name => Sort::Bite,
        };
    }
    search_field(scene, browser, search.translate(o), lang);
}

fn search_field(scene: &Scene, browser: &mut Browser, rect: Rect, lang: Lang) {
    let p = scene.painter;
    p.rect_filled(rect, 4.0, BG_000);
    let hint = tr(Text::SearchPedal, lang);
    let field = Rect::from_min_max(rect.min + vec2(32.0, 0.0), rect.max - vec2(30.0, 0.0));
    let mut ui = within(scene, "search", field);
    let edit = TextEdit::singleline(&mut browser.query)
        .id(Id::unique("search_field"))
        .frame(egui::Frame::NONE)
        .margin(Margin::ZERO)
        .min_size(field.size())
        .align(Align2::LEFT_CENTER)
        .desired_width(field.width())
        .font(font(14.0, MEDIUM))
        .text_color(INK_100)
        .hint_text(egui::RichText::new(hint).color(INK_300));
    let r = ui.add(edit);
    r.widget_info(|| WidgetInfo::labeled(Role::SearchInput, true, hint));
    let edge = if r.has_focus() {
        EMBER_500
    } else {
        LINE_CONTROL
    };
    p.rect_stroke(rect, 4.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    let lens = rect.left_center() + vec2(17.0, -1.5);
    let line = Stroke::new(1.5, INK_200);
    p.circle_stroke(lens, 5.0, line);
    p.line_segment([lens + vec2(3.7, 3.7), lens + vec2(8.0, 8.0)], line);
    if !browser.query.is_empty() {
        let at = rect.right_center() - vec2(16.0, 0.0);
        if cross(scene, at, "clear", tr(Text::Close, lang), 4.0) {
            browser.query.clear();
        }
    }
}

/// A × at `at`, `size` from its middle to a corner.
pub(super) fn cross(scene: &Scene, at: Pos2, id: &str, label: &str, size: f32) -> bool {
    let rect = Rect::from_center_size(at, vec2(26.0, 26.0));
    let r = click(scene, rect, Id::unique(("cross", id)), || {
        WidgetInfo::labeled(Role::Button, true, label)
    });
    let line = Stroke::new(1.6, if r.hovered() { INK_100 } else { INK_200 });
    for d in [vec2(size, size), vec2(size, -size)] {
        scene.painter.line_segment([at - d, at + d], line);
    }
    r.clicked()
}

fn shelves(scene: &Scene, browser: &Browser, look: &Look) -> Option<Action> {
    let o = scene.origin.to_vec2();
    let found = catalog::on_shelves(
        scene.catalog,
        browser.shelf,
        &browser.query,
        browser.sort,
        look.favorites,
        look.lang,
    );
    let grid = GRID.translate(o);
    let pitch = OVER + PEDAL.y * SHELF_ZOOM + PLANK;
    let rows = found.len().div_ceil(COLUMNS);
    let height = (rows as f32 * pitch).max(grid.height());
    let mut action = None;
    let mut ui = within(scene, "shelves", grid);
    // Another category or another search starts from the top.
    let salt = (browser.shelf, browser.sort, browser.query.trim());
    ScrollArea::vertical()
        .id_salt(salt)
        .auto_shrink(false)
        .show_viewport(&mut ui, |ui, view| {
            ui.set_height(height);
            let top = ui.min_rect().top();
            let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(grid));
            let scene = &Scene {
                ui,
                painter: &painter,
                ..*scene
            };
            // The wall and its shelves go down to the window's edge.
            let seen = (view.top() / pitch) as usize..=(view.bottom() / pitch) as usize;
            for row in seen {
                let y = top + row as f32 * pitch;
                shelf(&painter, grid, y, pitch);
                let entries = found.iter().skip(row * COLUMNS).take(COLUMNS);
                for (column, entry) in entries.enumerate() {
                    let step = (grid.width() - 24.0) / COLUMNS as f32;
                    let x = grid.left() + 12.0 + step * column as f32;
                    let cell = Rect::from_min_size(pos2(x, y), vec2(step, pitch));
                    action = on_shelf(scene, browser, look, entry, cell).or(action);
                }
            }
            if found.is_empty() {
                let searching = !browser.query.trim().is_empty();
                let why = if searching {
                    Text::NoMatch
                } else if browser.shelf == Shelf::Mine {
                    Text::NothingMade
                } else {
                    Text::NoFavorite
                };
                let at = pos2(grid.center().x, grid.top() + 96.0);
                let why = tr(why, look.lang);
                text(scene, at, Align2::CENTER_CENTER, why, 16.0, MEDIUM, INK_200);
            }
        });
    action
}

/// A shelf across `grid`, its wall from `y` down.
pub(super) fn shelf(painter: &Painter, grid: Rect, y: f32, pitch: f32) {
    let floor = y + pitch - PLANK;
    let across = |from: f32, to: f32| Rect::from_x_y_ranges(grid.x_range(), from..=to);
    let rgb = Color32::from_rgb;
    let wall = (rgb(0x0c, 0x10, 0x16), rgb(0x1b, 0x22, 0x2c));
    gradient(painter, across(y, floor), wall.0, wall.1);
    painter.rect_filled(across(floor - 5.0, floor + 4.0), 0.0, rgb(0x2a, 0x32, 0x3d));
    let edge = across(floor + 4.0, y + pitch);
    let lip = Rect::from_min_max(edge.min, pos2(edge.right(), edge.top() + 5.0));
    gradient(painter, lip, rgb(0x39, 0x42, 0x4e), rgb(0x25, 0x2c, 0x36));
    let face = Rect::from_min_max(pos2(edge.left(), lip.bottom()), edge.max);
    gradient(painter, face, rgb(0x25, 0x2c, 0x36), rgb(0x12, 0x16, 0x1c));
}

/// A pedal in its `cell`: standing on the shelf, its name under it. One
/// that is on the board is dimmed and ticked.
fn on_shelf(
    scene: &Scene,
    browser: &Browser,
    look: &Look,
    entry: &Entry,
    cell: Rect,
) -> Option<Action> {
    let used = look.saved.holds(entry.id);
    let chosen = browser.chosen == Some(entry.id);
    let (id, name) = (entry.id, &*entry.name);
    let sense = if used {
        Sense::click()
    } else {
        Sense::click_and_drag()
    };
    let r = scene.ui.interact(cell, Id::unique(("shelf", id)), sense);
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen, name));
    let r = r.on_hover_cursor(CursorIcon::PointingHand);

    let size = PEDAL * SHELF_ZOOM;
    let floor = cell.bottom() - PLANK;
    let at = pos2(cell.center().x - size.x / 2.0, floor - size.y);
    let body = Rect::from_min_size(at, size);
    if chosen {
        spot(scene.painter, body.center(), size * vec2(1.35, 0.78));
    }
    if look.held != Some(id) {
        faded(scene, if used { 0.38 } else { 1.0 }, |scene| {
            let at = at - scene.origin.to_vec2();
            floor::paint(scene, entry, at, SHELF_ZOOM, &Lights::default(), false);
        });
    }
    let lit = chosen || r.hovered() || r.has_focus();
    let ink = if lit { INK_100 } else { INK_200 };
    let family = if chosen { BOLD } else { MEDIUM };
    let at = pos2(cell.center().x, floor + 22.0);
    let named = text(scene, at, Align2::CENTER_CENTER, name, 14.0, family, ink);
    if used {
        let c = named.left_center() - vec2(12.0, 0.0);
        let tick = [vec2(-4.5, 0.0), vec2(-1.2, 3.4), vec2(4.6, -3.6)].map(|d| c + d);
        let line = Shape::line(tick.into(), Stroke::new(1.8, EMBER_300));
        scene.painter.add(line);
    }
    if look.favorites.holds(id) {
        let at = body.left_top() + vec2(1.0, -3.0);
        glyphs::star(scene.painter, at, 7.0, true, EMBER_500);
    }
    if !used && r.drag_started_by(egui::PointerButton::Primary) {
        return Some(Action::Grab(id));
    }
    r.clicked().then_some(Action::Choose(id))
}

// --------------------------------------------------------------- the list

fn list(scene: &Scene, browser: &mut Browser, look: &Look) {
    let groups = catalog::groups(scene.catalog);
    let rows = 3 + groups.iter().map(Vec::len).sum::<usize>();
    let gap = 11.0;
    let room = H - TOP - 24.0 - gap * groups.len() as f32;
    let step = (room / rows as f32).min(28.0);
    let mut y = TOP + 13.0;
    let all = [Shelf::All, Shelf::Favorites, Shelf::Mine];
    let kinds = groups
        .iter()
        .map(|g| g.iter().map(|c| Shelf::Of(*c)).collect());
    let blocks: Vec<Vec<Shelf>> = std::iter::once(all.to_vec()).chain(kinds).collect();
    // Counts say something once there is a choice within a category.
    let counted = scene.catalog.len() > 20;
    let count = |shelf| {
        let of = scene.catalog.iter().filter(|e| match shelf {
            Shelf::All => true,
            Shelf::Favorites => look.favorites.holds(e.id),
            Shelf::Mine => e.guest.is_some(),
            Shelf::Of(c) => e.category == c,
        });
        of.count()
    };
    let searching = !browser.query.trim().is_empty();
    for block in blocks {
        for shelf in block {
            let on = browser.shelf == shelf && !searching;
            let rect = Rect::from_min_size(pos2(10.0, y), vec2(LIST_W - 20.0, step));
            let n = counted.then(|| count(shelf));
            if list_row(scene, rect, shelf, on, n, look.lang) {
                browser.shelf = shelf;
                browser.query.clear();
            }
            y += step;
        }
        y += gap;
    }
}

/// A row of the list; `true` when it is clicked.
fn list_row(
    scene: &Scene,
    rect: Rect,
    shelf: Shelf,
    on: bool,
    count: Option<usize>,
    lang: Lang,
) -> bool {
    let name = match shelf {
        Shelf::All => tr(Text::AllPedals, lang),
        Shelf::Favorites => tr(Text::Favorites, lang),
        Shelf::Mine => tr(Text::MyPedals, lang),
        Shelf::Of(category) => category.name(lang),
    };
    let rect = rect.translate(scene.origin.to_vec2());
    let r = click(scene, rect, Id::unique(("list", shelf)), || {
        WidgetInfo::selected(Role::RadioButton, true, on, name)
    });
    let p = scene.painter;
    if on || r.hovered() {
        p.rect_filled(rect, 4.0, if on { BG_400 } else { BG_300 });
    }
    let (ink, family) = if on {
        (INK_100, BOLD)
    } else {
        (INK_200, MEDIUM)
    };
    let mark = if on { EMBER_500 } else { INK_300 };
    let left = rect.left_center() + vec2(12.0, 0.0);
    match shelf {
        Shelf::Of(category) => glyphs::paint(p, category, left, mark),
        Shelf::Favorites => glyphs::star(p, left + vec2(15.0, 0.0), 7.0, false, mark),
        Shelf::Mine => glyphs::pedal(p, left + vec2(15.0, 0.0), mark),
        Shelf::All => {
            for x in [10.5, 19.5] {
                for y in [-4.5, 4.5] {
                    let tile = Rect::from_center_size(left + vec2(x, y), vec2(5.5, 5.5));
                    let line = Stroke::new(1.4, mark);
                    p.rect_stroke(tile, 1.0, line, StrokeKind::Middle);
                }
            }
        }
    }
    let at = rect.left_center() + vec2(56.0, 0.0);
    text(scene, at, Align2::LEFT_CENTER, name, 14.0, family, ink);
    if let Some(n) = count {
        let at = rect.right_center() - vec2(12.0, 0.0);
        let n = n.to_string();
        text(scene, at, Align2::RIGHT_CENTER, &n, 13.0, MEDIUM, ink);
    }
    r.clicked()
}

// ------------------------------------------------------- the chosen pedal

fn detail(scene: &Scene, browser: &mut Browser, look: &Look) -> Option<Action> {
    let o = scene.origin.to_vec2();
    let left = W - DETAIL_W;
    let middle = left + DETAIL_W / 2.0;
    let lang = look.lang;
    let close = pos2(W - 24.0, TOP + 24.0) + o;
    let mut action =
        cross(scene, close, "browser", tr(Text::Close, lang), 6.0).then_some(Action::Close);
    let Some(entry) = browser.chosen.and_then(|id| scene.pedal(id)) else {
        paragraph(
            scene,
            tr(Text::PickPedal, lang),
            pos2(left + 26.0, TOP + 64.0),
            INK_200,
        );
        return action;
    };

    let at = pos2(middle - PEDAL.x / 2.0, TOP + 28.0);
    spot(
        scene.painter,
        Rect::from_min_size(at, PEDAL).center() + o,
        vec2(142.0, 178.0),
    );
    floor::paint(scene, entry, at, 1.0, look.lights, true);

    let y = TOP + 28.0 + PEDAL.y + 44.0;
    let at = pos2(left + 26.0, y) + o;
    text(
        scene,
        at,
        Align2::LEFT_BOTTOM,
        &entry.name,
        24.0,
        BOLD,
        INK_100,
    );
    let kind = entry.category.name(lang);
    let at = at + vec2(0.0, 4.0);
    text(scene, at, Align2::LEFT_TOP, kind, 15.0, MEDIUM, INK_200);
    paragraph(
        scene,
        entry.about(lang),
        pos2(left + 26.0, y + 36.0),
        INK_100,
    );

    let starred = look.favorites.holds(entry.id);
    let at = pos2(W - 38.0, y - 14.0) + o;
    let rect = Rect::from_center_size(at, vec2(30.0, 30.0));
    let r = click(scene, rect, Id::unique("star"), || {
        WidgetInfo::selected(Role::CheckBox, true, starred, tr(Text::Favorites, lang))
    });
    let ink = match (starred, r.hovered()) {
        (true, _) => EMBER_500,
        (false, true) => INK_100,
        (false, false) => INK_200,
    };
    glyphs::star(scene.painter, at, 9.0, starred, ink);
    if r.clicked() {
        action = Some(Action::Star(entry.id, !starred));
    }

    // The TN-1 is always there, and first.
    if entry.id == TN1 {
        return action;
    }
    let wide = DETAIL_W - 52.0;
    let kept = look.saved.holds(entry.id);
    if entry.guest.is_some() {
        let rect = Rect::from_min_size(pos2(left + 26.0, H - 168.0), vec2(wide, 38.0));
        let label = tr(Text::OpenInWorkshop, lang);
        if button(scene, "workshop", rect.translate(o), label, false) {
            action = Some(Action::Workshop(Some(entry.id)));
        }
        if !kept && look.saved.free_seat().is_none() {
            let at = pos2(left + 26.0, H - 112.0);
            paragraph(scene, tr(Text::BoardFull, lang), at, INK_200);
            return action;
        }
    }
    let both = Rect::from_min_size(pos2(left + 26.0, H - 118.0), vec2(wide, 38.0));
    with_or_without(scene, browser, both.translate(o), lang);
    let rect = Rect::from_min_size(pos2(left + 26.0, H - 68.0), vec2(wide, 42.0));
    let label = if kept {
        Text::RemovePedal
    } else {
        Text::KeepPedal
    };
    if button(scene, "keep", rect.translate(o), tr(label, lang), !kept) {
        action = Some(if kept {
            Action::Remove(entry.id)
        } else {
            Action::Keep(entry.id)
        });
    }
    action
}

/// `words` from `at` in the window, on as many lines as it takes.
fn paragraph(scene: &Scene, words: &str, at: Pos2, ink: Color32) {
    let wide = DETAIL_W - 52.0;
    let font = font(15.0, MEDIUM);
    let galley = scene.painter.layout(words.to_owned(), font, ink, wide);
    let at = at + scene.origin.to_vec2();
    scene.painter.galley(at, galley, ink);
}

fn with_or_without(scene: &Scene, browser: &mut Browser, rect: Rect, lang: Lang) {
    let labels = [Text::With, Text::Without].map(|t| tr(t, lang));
    if let Some(i) = either(
        scene,
        "with",
        rect,
        labels,
        usize::from(browser.without),
        15.0,
    ) {
        browser.without = i == 1;
    }
}

/// A choice of two, side by side in `rect` on screen, `now` the current
/// one; the one clicked.
pub fn either(
    scene: &Scene,
    name: &str,
    rect: Rect,
    labels: [&str; 2],
    now: usize,
    size: f32,
) -> Option<usize> {
    let p = scene.painter;
    p.rect_filled(rect, 5.0, BG_000);
    let half = vec2(rect.width() / 2.0, rect.height());
    let mut chosen = None;
    for (i, label) in labels.into_iter().enumerate() {
        let on = now == i;
        let side = Rect::from_min_size(rect.min + vec2(half.x * i as f32, 0.0), half);
        let r = click(scene, side, Id::unique((name, i)), || {
            WidgetInfo::selected(Role::RadioButton, true, on, label)
        });
        if on {
            p.rect_filled(side.shrink(3.0), 3.0, BG_400);
        }
        if r.has_focus() {
            let ring = Stroke::new(1.5, INK_100);
            p.rect_stroke(side.shrink(2.0), 4.0, ring, StrokeKind::Inside);
        }
        let ink = if on || r.hovered() { INK_100 } else { INK_200 };
        let family = if on { BOLD } else { MEDIUM };
        let at = side.center();
        text(scene, at, Align2::CENTER_CENTER, label, size, family, ink);
        if r.clicked() {
            chosen = Some(i);
        }
    }
    let edge = Stroke::new(1.0, LINE_CONTROL);
    p.rect_stroke(rect, 5.0, edge, StrokeKind::Inside);
    chosen
}

/// A button; the `main` one is filled.
pub fn button(scene: &Scene, id: &str, rect: Rect, label: &str, main: bool) -> bool {
    let r = click(scene, rect, Id::unique(id), || {
        WidgetInfo::labeled(Role::Button, true, label)
    });
    let p = scene.painter;
    let (fill, ink) = match (main, r.hovered()) {
        (true, false) => (EMBER_500, Color32::from_rgb(0x16, 0x10, 0x0a)),
        (true, true) => (EMBER_300, Color32::from_rgb(0x16, 0x10, 0x0a)),
        (false, false) => (BG_300, INK_100),
        (false, true) => (BG_400, INK_100),
    };
    p.rect_filled(rect, 5.0, fill);
    if r.has_focus() {
        let ring = Stroke::new(1.5, INK_100);
        p.rect_stroke(rect, 5.0, ring, StrokeKind::Inside);
    }
    let family = if main { BOLD } else { SEMI_BOLD };
    let at = rect.center();
    text(scene, at, Align2::CENTER_CENTER, label, 15.0, family, ink);
    r.clicked()
}
