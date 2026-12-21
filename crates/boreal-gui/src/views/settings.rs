//! The settings panel, opened by the top bar's cog: the input calibration
//! with its 5-second wizard, the reference A, the level read as 0 VU, the
//! window size and the language. It is the one place where free text
//! appears, in the design system's software style (`Button` and `Toggle`):
//! Archivo on `bg-200`, controls on `bg-300` edged with `line-control`,
//! `radius-sm`, focus ring in `ember-500`.

use crate::app::BG_000;
use crate::i18n::{self, Lang, STEP_DOWN, STEP_UP, Text, tr};
use crate::settings::{UiScale, UserSettings, step_vu_ref};
use crate::shared::{CAL_DONE, CAL_MEASURING, Shared};
use crate::tuner_logic::{a4_whole_hz, step_a4};
use crate::widgets::knob::EMBER_300;
use boreal_dsp::calibration::CAL_RANGE_DBFS;
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align, Area, Color32, CornerRadius, Direction, FontId, Frame, Id, Label, Layout, Order, Rect,
    Response, RichText, Sense, Shadow, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo,
    accesskit::Role, pos2, vec2,
};
use std::sync::atomic::Ordering;

// Design-system tokens (`design/project/tokens.json`, Stage theme) the
// panel adds to `bg-000` and `ember-300`.
/// `bg-200`: cards on a panel, popovers.
pub const BG_200: Color32 = Color32::from_rgb(0x15, 0x1b, 0x24);
/// `bg-300`: raised controls (buttons, the selected option).
pub const BG_300: Color32 = Color32::from_rgb(0x1e, 0x25, 0x30);
/// `bg-400`: hover state of anything on `bg-300`.
pub const BG_400: Color32 = Color32::from_rgb(0x28, 0x30, 0x3c);
/// `line-100`: hairlines.
pub const LINE_100: Color32 = Color32::from_rgb(0x1f, 0x27, 0x31);
/// `line-control`: borders of buttons and inputs.
pub const LINE_CONTROL: Color32 = Color32::from_rgb(0x6c, 0x78, 0x88);
/// `ink-100`: primary text, values.
pub const INK_100: Color32 = Color32::from_rgb(0xee, 0xf1, 0xf4);
/// `ink-200`: labels, secondary text.
pub const INK_200: Color32 = Color32::from_rgb(0xa7, 0xb0, 0xbc);
/// `ink-300`: hints, disabled labels (on `bg-000` to `bg-200` only).
pub const INK_300: Color32 = Color32::from_rgb(0x85, 0x90, 0xa0);
/// `ember-500`: the primary button, the selected option's underline, the
/// progress, focus rings.
pub const EMBER_500: Color32 = Color32::from_rgb(0xff, 0x7a, 0x1a);
/// `on-ember`: text on `ember-500`.
pub const ON_EMBER: Color32 = Color32::from_rgb(0x1a, 0x0d, 0x02);
/// `meter-clip`: also errors.
pub const METER_CLIP: Color32 = Color32::from_rgb(0xff, 0x5a, 0x6a);

// Sizes, in points (the design system's spacing, radius and type tokens).
const SPACE_1: f32 = 4.0;
const SPACE_2: f32 = 8.0;
const SPACE_3: f32 = 12.0;
const SPACE_4: f32 = 16.0;
const RADIUS_SM: u8 = 4;
const RADIUS_MD: u8 = 10;
/// `hit-min`: the height of a control.
const HIT: f32 = 28.0;
/// Type styles: `body`, `button`, `caption`, and the segmented options'
/// `knob-label` (uppercase, 0.08 em apart).
const BODY: f32 = 14.0;
const BUTTON: f32 = 13.0;
const CAPTION: f32 = 12.0;
const OPTION: f32 = 11.0;
const OPTION_HEIGHT: f32 = 24.0;
const PROGRESS_HEIGHT: f32 = 8.0;

/// The panel: its width, its label column, the width of a stepper's value,
/// and its place under the cog, right-aligned with the window's edge.
const PANEL_W: f32 = 480.0;
const LABEL_W: f32 = 152.0;
const VALUE_W: f32 = 84.0;
const PANEL_TOP: f32 = 64.0;

/// A row of the panel, under which a save error shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Calibration,
    ReferenceA,
    VuReference,
    WindowSize,
    Language,
}

/// The last save failed: the system's message, and the row of the change
/// that was not saved (`None`: a change without a row, such as the
/// tuner's mode, shown at the bottom of the panel).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveError {
    pub row: Option<Row>,
    pub message: String,
}

/// The calibration wizard, as the audio thread's atomics describe it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wizard {
    Idle,
    /// Share done, 0..1. A measure asked for and not yet started shows at 0.
    Measuring(f32),
    /// The suggestion, within the calibration range; `None` when there was
    /// no clear signal.
    Done(Option<f32>),
}

impl Wizard {
    pub fn read(shared: &Shared) -> Wizard {
        // Acquire: the progress and suggestion stored before the state.
        match shared.cal_state.load(Ordering::Acquire) {
            CAL_MEASURING => Wizard::Measuring(unit(shared.cal_progress.load())),
            CAL_DONE => Wizard::Done(
                Some(shared.cal_suggest.load())
                    .filter(|v| v.is_finite())
                    .map(|v| v.clamp(CAL_RANGE_DBFS.0, CAL_RANGE_DBFS.1)),
            ),
            _ if shared.cal_request.load(Ordering::Relaxed) => Wizard::Measuring(0.0),
            _ => Wizard::Idle,
        }
    }
}

/// `v` within 0..1; 0 if it is not a number.
fn unit(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// What a click on the panel asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Measure,
    /// Take this suggestion as the calibration.
    Apply(f32),
    /// Forget the result of the measure.
    Cancel,
    StepA4 {
        up: bool,
    },
    StepVuRef {
        up: bool,
    },
    Scale(UiScale),
    Language(Lang),
    /// A click outside the panel.
    Close,
}

/// What the panel shows.
pub struct Panel<'a> {
    pub lang: Lang,
    pub settings: &'a UserSettings,
    pub wizard: Wizard,
    pub error: Option<&'a SaveError>,
}

/// The panel over `window`, on a layer of its own that covers the window,
/// so that the scene below takes no click; a click outside the panel
/// closes it.
pub fn show(ctx: &egui::Context, window: Rect, panel: &Panel) -> Option<Action> {
    Area::new(Id::unique("boreal-settings"))
        .order(Order::Foreground)
        .fixed_pos(window.min)
        .constrain(false)
        .show(ctx, |ui| {
            ui.expand_to_include_rect(window);
            let outside = ui.interact(window, ui.scope_id().with("outside"), Sense::click());
            let at = pos2(window.max.x - SPACE_4 - PANEL_W, window.min.y + PANEL_TOP);
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(Rect::from_min_size(at, vec2(PANEL_W, window.height())))
                    .layout(Layout::top_down(Align::Min)),
            );
            let mut action = None;
            let frame = Frame::new()
                .fill(BG_200)
                .stroke(Stroke::new(1.0, LINE_100))
                .corner_radius(RADIUS_MD)
                .inner_margin(SPACE_4)
                .shadow(Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 0,
                    color: Color32::from_black_alpha(140),
                })
                .show(&mut child, |ui| {
                    ui.set_width(PANEL_W - 2.0 * SPACE_4 - 2.0);
                    body(ui, panel, &mut action);
                });
            let inside = outside
                .interact_pointer_pos()
                .is_some_and(|p| frame.response.rect.contains(p));
            if outside.clicked() && !inside && action.is_none() {
                action = Some(Action::Close);
            }
            action
        })
        .inner
}

fn body(ui: &mut Ui, p: &Panel, action: &mut Option<Action>) {
    let lang = p.lang;
    let s = p.settings;
    ui.spacing_mut().item_spacing = vec2(SPACE_2, SPACE_3);
    text(ui, tr(Text::Settings, lang), BODY, INK_100);

    row(ui, p, Row::Calibration, tr(Text::Calibration, lang), |ui| {
        ui.horizontal(|ui| {
            ui.set_min_height(HIT);
            text(ui, &i18n::dbfs(s.cal_dbfs, 1, lang), BODY, INK_100);
            if p.wizard == Wizard::Idle && button(ui, tr(Text::Measure, lang), Kind::Secondary) {
                *action = Some(Action::Measure);
            }
        });
        match p.wizard {
            Wizard::Idle => {}
            Wizard::Measuring(done) => {
                progress(ui, done);
                text(ui, tr(Text::PlayHard, lang), CAPTION, INK_300);
            }
            Wizard::Done(suggest) => {
                ui.horizontal(|ui| {
                    ui.set_min_height(HIT);
                    if let Some(v) = suggest {
                        text(ui, &i18n::dbfs(v, 1, lang), BODY, INK_100);
                        if button(ui, tr(Text::Apply, lang), Kind::Primary) {
                            *action = Some(Action::Apply(v));
                        }
                    } else {
                        text(ui, tr(Text::NoClearSignal, lang), BODY, INK_200);
                    }
                    if button(ui, tr(Text::Cancel, lang), Kind::Ghost) {
                        *action = Some(Action::Cancel);
                    }
                });
            }
        }
    });

    let label = tr(Text::ReferenceA, lang);
    row(ui, p, Row::ReferenceA, label, |ui| {
        let a4 = s.a4_hz;
        let value = i18n::hz(a4_whole_hz(a4));
        let can = |up| step_a4(a4, up) != a4;
        if let Some(up) = stepper(ui, label, &value, can(false), can(true)) {
            *action = Some(Action::StepA4 { up });
        }
    });

    let label = tr(Text::VuReference, lang);
    row(ui, p, Row::VuReference, label, |ui| {
        let vu = s.vu_ref_dbfs;
        let value = i18n::dbfs(vu.round(), 0, lang);
        let can = |up| step_vu_ref(vu, up) != vu;
        if let Some(up) = stepper(ui, label, &value, can(false), can(true)) {
            *action = Some(Action::StepVuRef { up });
        }
    });

    row(ui, p, Row::WindowSize, tr(Text::WindowSize, lang), |ui| {
        let options = UiScale::ALL.map(|scale| (scale, i18n::percent(scale.percent(), lang)));
        if let Some(scale) = segmented(ui, "scale", &options, s.ui_scale) {
            *action = Some(Action::Scale(scale));
        }
    });

    row(ui, p, Row::Language, i18n::LANGUAGE_ROW, |ui| {
        let options = Lang::ALL.map(|l| (l, l.name().to_owned()));
        if let Some(lang) = segmented(ui, "language", &options, lang) {
            *action = Some(Action::Language(lang));
        }
    });

    error(ui, p, None);
}

/// A row: its label, then its controls in a column, then the save error
/// of its change, if any.
fn row(ui: &mut Ui, p: &Panel, which: Row, label: &str, controls: impl FnOnce(&mut Ui)) {
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            vec2(LABEL_W, HIT),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_size(vec2(LABEL_W, HIT));
                text(ui, label, BODY, INK_200);
            },
        );
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = SPACE_1;
            controls(ui);
            error(ui, p, Some(which));
        });
    });
}

/// The save error, if it belongs to `row`.
fn error(ui: &mut Ui, p: &Panel, row: Option<Row>) {
    let Some(e) = p.error.filter(|e| e.row == row) else {
        return;
    };
    let message = i18n::could_not_save(&e.message, p.lang);
    ui.add(
        Label::new(RichText::new(message).size(CAPTION).color(METER_CLIP))
            .wrap()
            .selectable(false),
    );
}

/// Text in Archivo: a label to assistive technology.
fn text(ui: &mut Ui, text: &str, size: f32, color: Color32) -> Response {
    ui.add(Label::new(RichText::new(text).size(size).color(color)).selectable(false))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// `ember-500`, at most one per view.
    Primary,
    Secondary,
    /// Dismissive actions.
    Ghost,
}

/// A text button: `true` when clicked.
fn button(ui: &mut Ui, label: &str, kind: Kind) -> bool {
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        FontId::proportional(BUTTON),
        Color32::PLACEHOLDER,
    );
    let size = vec2(galley.size().x + 2.0 * SPACE_3, HIT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    let hot = response.hovered() || response.is_pointer_button_down_on();
    let (fill, edge, ink) = match (kind, hot) {
        (Kind::Primary, false) => (EMBER_500, EMBER_500, ON_EMBER),
        (Kind::Primary, true) => (EMBER_300, EMBER_300, ON_EMBER),
        (Kind::Secondary, false) => (BG_300, LINE_CONTROL, INK_100),
        (Kind::Secondary, true) => (BG_400, LINE_CONTROL, INK_100),
        (Kind::Ghost, false) => (Color32::TRANSPARENT, Color32::TRANSPARENT, INK_200),
        (Kind::Ghost, true) => (BG_300, BG_300, INK_100),
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        RADIUS_SM,
        fill,
        Stroke::new(1.0, edge),
        StrokeKind::Inside,
    );
    painter.galley(rect.center() - galley.size() / 2.0, galley, ink);
    focus_ring(ui, &response, rect, RADIUS_SM);
    response.clicked()
}

/// A square button with one glyph, named `name` for assistive technology.
/// A disabled one does nothing.
fn icon_button(ui: &mut Ui, glyph: &str, name: &str, enabled: bool) -> bool {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(HIT, HIT), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
    let hot = enabled && (response.hovered() || response.is_pointer_button_down_on());
    let (fill, edge, ink) = match (enabled, hot) {
        (false, _) => (Color32::TRANSPARENT, LINE_100, INK_300),
        (true, false) => (BG_300, LINE_CONTROL, INK_100),
        (true, true) => (BG_400, LINE_CONTROL, INK_100),
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        RADIUS_SM,
        fill,
        Stroke::new(1.0, edge),
        StrokeKind::Inside,
    );
    let galley = painter.layout_no_wrap(glyph.to_owned(), FontId::proportional(BODY), ink);
    painter.galley(rect.center() - galley.size() / 2.0, galley, ink);
    focus_ring(ui, &response, rect, RADIUS_SM);
    enabled && response.clicked()
}

/// `−` value `+`: `Some(up)` when a step is asked for.
fn stepper(ui: &mut Ui, name: &str, value: &str, down: bool, up: bool) -> Option<bool> {
    ui.horizontal(|ui| {
        ui.set_min_height(HIT);
        ui.spacing_mut().item_spacing.x = SPACE_1;
        let lower = icon_button(ui, STEP_DOWN, &format!("{name} {STEP_DOWN}"), down);
        ui.allocate_ui_with_layout(
            vec2(VALUE_W, HIT),
            Layout::centered_and_justified(Direction::LeftToRight),
            |ui| text(ui, value, BODY, INK_100),
        );
        let raise = icon_button(ui, STEP_UP, &format!("{name} {STEP_UP}"), up);
        match (lower, raise) {
            (true, _) => Some(false),
            (_, true) => Some(true),
            _ => None,
        }
    })
    .inner
}

/// A segmented switch: each option with its text (shown in capitals). The
/// selected one is raised to `bg-300` with an `ember-500` underline, so
/// colour is not its only cue. `Some` when another option is clicked.
fn segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    salt: &str,
    options: &[(T, String)],
    selected: T,
) -> Option<T> {
    const PAD: f32 = 2.0;
    const GAP: f32 = 2.0;
    let galleys: Vec<_> = options
        .iter()
        .map(|(value, label)| {
            let color = if *value == selected { INK_100 } else { INK_200 };
            let mut job = LayoutJob::default();
            job.append(
                &label.to_uppercase(),
                0.0,
                TextFormat {
                    font_id: FontId::proportional(OPTION),
                    extra_letter_spacing: 0.08 * OPTION,
                    color,
                    ..TextFormat::default()
                },
            );
            ui.painter().layout_job(job)
        })
        .collect();
    let widths: Vec<f32> = galleys.iter().map(|g| g.size().x + 2.0 * SPACE_3).collect();
    let inner: f32 = widths.iter().sum::<f32>() + GAP * (widths.len() - 1) as f32;
    let size = vec2(inner, OPTION_HEIGHT) + vec2(1.0 + PAD, 1.0 + PAD) * 2.0;
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect(
        rect,
        RADIUS_SM,
        BG_000,
        Stroke::new(1.0, LINE_100),
        StrokeKind::Inside,
    );

    let mut picked = None;
    let mut x = rect.min.x + 1.0 + PAD;
    for (((value, label), galley), width) in options.iter().zip(galleys).zip(widths) {
        let r = Rect::from_min_size(pos2(x, rect.min.y + 1.0 + PAD), vec2(width, OPTION_HEIGHT));
        x += width + GAP;
        let on = *value == selected;
        let response = ui.interact(
            r,
            ui.scope_id().with((salt, label.as_str())),
            Sense::click(),
        );
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, label));
        let radius = RADIUS_SM - 1;
        let painter = ui.painter();
        if on {
            painter.rect_filled(r, radius, BG_300);
            let line = Rect::from_min_max(pos2(r.min.x, r.max.y - 2.0), r.max);
            let bottom = CornerRadius {
                nw: 0,
                ne: 0,
                sw: radius,
                se: radius,
            };
            painter.rect_filled(line, bottom, EMBER_500);
        } else if response.hovered() {
            painter.rect_filled(r, radius, BG_200);
        }
        painter.galley(r.center() - galley.size() / 2.0, galley, INK_200);
        focus_ring(ui, &response, r, radius);
        if response.clicked() && !on {
            picked = Some(*value);
        }
    }
    picked
}

/// The measure's progress: `ember-500` over a `bg-000` track, `done` of
/// its width.
fn progress(ui: &mut Ui, done: f32) {
    let width = ui.available_width().min(LABEL_W * 2.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, PROGRESS_HEIGHT), Sense::hover());
    response.widget_info(|| WidgetInfo {
        value: Some(f64::from(done)),
        ..WidgetInfo::new(Role::ProgressIndicator)
    });
    let painter = ui.painter();
    painter.rect(
        rect,
        RADIUS_SM,
        BG_000,
        Stroke::new(1.0, LINE_CONTROL),
        StrokeKind::Inside,
    );
    if done > 0.0 {
        let fill = Rect::from_min_size(rect.min, vec2(rect.width() * done, rect.height()));
        painter.rect_filled(fill, RADIUS_SM, EMBER_500);
    }
}

/// The keyboard focus: a 2 px `ember-500` outline, 2 px out.
fn focus_ring(ui: &Ui, response: &Response, rect: Rect, radius: u8) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            radius + 2,
            Stroke::new(2.0, EMBER_500),
            StrokeKind::Outside,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The colours are the design system's tokens.
    #[test]
    fn tokens_match_the_design_system() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../design/project/tokens.json"
        );
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let tokens = json["color"]["tokens"].as_array().unwrap();
        let token = |name: &str| {
            let t = tokens.iter().find(|t| t["name"] == name).unwrap();
            Color32::from_hex(t["value"]["stage"].as_str().unwrap()).unwrap()
        };
        for (name, color) in [
            ("bg-000", BG_000),
            ("bg-200", BG_200),
            ("bg-300", BG_300),
            ("bg-400", BG_400),
            ("line-100", LINE_100),
            ("line-control", LINE_CONTROL),
            ("ink-100", INK_100),
            ("ink-200", INK_200),
            ("ink-300", INK_300),
            ("ember-500", EMBER_500),
            ("ember-300", EMBER_300),
            ("on-ember", ON_EMBER),
            ("meter-clip", METER_CLIP),
        ] {
            assert_eq!(color, token(name), "{name}");
        }
    }

    #[test]
    fn wizard_reads_the_atomics() {
        let shared = Shared::default();
        assert_eq!(Wizard::read(&shared), Wizard::Idle);
        shared.cal_request.store(true, Ordering::Relaxed);
        assert_eq!(Wizard::read(&shared), Wizard::Measuring(0.0));
        shared.cal_request.store(false, Ordering::Relaxed);
        shared.cal_state.store(CAL_MEASURING, Ordering::Release);
        for (stored, shown) in [(0.4, 0.4), (f32::NAN, 0.0), (2.0, 1.0), (-1.0, 0.0)] {
            shared.cal_progress.store(stored);
            assert_eq!(Wizard::read(&shared), Wizard::Measuring(shown), "{stored}");
        }
        shared.cal_state.store(CAL_DONE, Ordering::Release);
        for (stored, shown) in [
            (-9.5, Some(-9.5)),
            (f32::NAN, None),
            (f32::INFINITY, None),
            (-60.0, Some(-40.0)),
            (3.0, Some(0.0)),
        ] {
            shared.cal_suggest.store(stored);
            assert_eq!(Wizard::read(&shared), Wizard::Done(shown), "{stored}");
        }
    }
}
