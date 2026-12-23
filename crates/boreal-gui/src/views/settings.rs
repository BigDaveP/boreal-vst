//! The « Atelier » settings panel (rule R43), opened by the top bar's cog:
//! a brushed steel plate with the input calibration (the live peak on a
//! ladder, the 5-second wizard), the guitar's input, the reference A, the
//! level read as 0 VU, the window size, the language and what the host set.
//! The plate, its zones and its sprites come from the manifest
//! (`tools/art/settings_art.py`); numbers are on the top bar's kind of
//! display, choices on latching buttons, and the text is painted here, in
//! Archivo.

use super::{Placed, Scene};
use crate::app::{BOLD, MEDIUM, SEMI_BOLD};
use crate::i18n::{self, Lang, STEP_DOWN, STEP_UP, Text, tr};
use crate::settings::{InputChannel, UiScale, UserSettings, step_vu_ref};
use crate::shared::{CAL_DONE, CAL_MEASURING, Shared};
use crate::tuner_logic::{a4_whole_hz, step_a4};
use crate::widgets::knob::EMBER_300;
use boreal_dsp::calibration::{CAL_RANGE_DBFS, MEASURE_SECS};
use egui::emath::GuiRounding;
use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Color32, CursorIcon, FontFamily, FontId, Galley, Rect, Response, Sense, Stroke, StrokeKind,
    WidgetInfo, accesskit::Role, pos2, vec2,
};
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// The panel's objects in the manifest: the plate, and its displays.
pub const OBJECT: &str = "settings_panel";
pub const VFD_CAL: &str = "settings_vfd_cal";
pub const VFD_A4: &str = "settings_vfd_a4";
pub const VFD_VU: &str = "settings_vfd_vu";

/// Labels, engraved cream.
const CREAM: Color32 = Color32::from_rgb(0xe8, 0xdc, 0xc0);
/// The text of a button pushed in.
const GREEN: Color32 = Color32::from_rgb(0x3f, 0xe0, 0xb0);
/// The ladder's scale, as its ticks in the art.
const SCALE_INK: Color32 = Color32::from_rgb(0x6f, 0x7a, 0x88);
// Design-system tokens (`design/project/tokens.json`, Stage theme).
/// `ink-100`: the text of a button that acts.
const INK_100: Color32 = Color32::from_rgb(0xee, 0xf1, 0xf4);
/// `ink-200`: secondary text, units, choices not taken.
const INK_200: Color32 = Color32::from_rgb(0xa7, 0xb0, 0xbc);
/// `ember-500`: the measure's progress, the keyboard focus.
pub const EMBER_500: Color32 = Color32::from_rgb(0xff, 0x7a, 0x1a);
/// `meter-clip`: also errors.
pub const METER_CLIP: Color32 = Color32::from_rgb(0xff, 0x5a, 0x6a);

// Layout, in points from the plate's top left corner; the controls' places
// are the manifest's.
/// The column of the labels, and the width of the engraved rule from it.
const LABEL_X: f32 = 28.0;
const TEXT_W: f32 = 464.0;
/// Baselines of the title, the calibration's title and hint, the ladder's
/// label, its scale, and the host's line.
const TITLE_Y: f32 = 38.0;
const CALIBRATION_Y: f32 = 76.0;
const HINT_Y: f32 = 94.0;
const LADDER_LABEL_Y: f32 = 116.0;
const SCALE_Y: f32 = 156.0;
const HOST_Y: f32 = 484.0;
/// A control's text: its baseline under the control's middle.
const MIDDLE: f32 = 4.0;
/// A save error: its baseline under its row's control.
const ERROR_BELOW: f32 = 12.0;
/// From a stepper's right button to its unit.
const UNIT_GAP: f32 = 8.0;
/// The art's room around a button, and the corners it keeps unstretched.
const SPRITE_PAD: f32 = 2.0;
const SPRITE_CORNER: f32 = 6.0;
const RADIUS: u8 = 3;

/// The ladder: its segments, its range (dBFS) and the levels written under
/// it.
pub const SEGMENTS: usize = 32;
const LADDER_DB: (f32, f32) = (-48.0, 0.0);
const SCALE_MARKS: [i8; 6] = [-48, -36, -24, -12, -6, 0];
/// Between two segments.
const SEGMENT_GAP: f32 = 2.0;
/// The calibration mark's middle above the ladder, and from the mark to
/// its label.
const MARK_ABOVE: f32 = 5.0;
const MARK_LABEL_GAP: f32 = 9.0;

/// A segment's colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    /// Below −12 dBFS.
    Green,
    /// Below −3 dBFS.
    Amber,
    Red,
}

/// The level at the middle of segment `i`, dBFS.
fn segment_db(i: usize) -> f32 {
    let (lo, hi) = LADDER_DB;
    lo + (hi - lo) * (i as f32 + 0.5) / SEGMENTS as f32
}

pub fn segment_zone(i: usize) -> Zone {
    match segment_db(i) {
        db if db < -12.0 => Zone::Green,
        db if db < -3.0 => Zone::Amber,
        _ => Zone::Red,
    }
}

/// How many segments a peak of `dbfs` lights, from the left.
pub fn lit_segments(dbfs: f32) -> usize {
    (0..SEGMENTS).take_while(|&i| segment_db(i) <= dbfs).count()
}

/// A row of the panel, under which a save error shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Calibration,
    GuitarInput,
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
        // Asked for: whatever the state still says is about the last one.
        if shared.cal_request.load(Ordering::Relaxed) {
            return Wizard::Measuring(0.0);
        }
        // Acquire: the progress and suggestion stored before the state.
        match shared.cal_state.load(Ordering::Acquire) {
            CAL_MEASURING => Wizard::Measuring(unit(shared.cal_progress.load())),
            CAL_DONE => Wizard::Done(
                Some(shared.cal_suggest.load())
                    .filter(|v| v.is_finite())
                    .map(|v| v.clamp(CAL_RANGE_DBFS.0, CAL_RANGE_DBFS.1)),
            ),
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
    /// Stop the measure, or forget its result.
    Cancel,
    Input(InputChannel),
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

/// What the panel shows, besides the live values of [`Shared`].
pub struct Panel<'a> {
    pub lang: Lang,
    pub settings: &'a UserSettings,
    /// The window's scale, chosen or not.
    pub scale: UiScale,
    /// The guitar's peak, linear.
    pub in_peak: f32,
    pub error: Option<&'a SaveError>,
}

/// The panel over the scene, painted with `scene.ui` on a layer above it
/// that covers the window, so that the scene below takes no click; a click
/// outside the panel closes it.
///
/// The panel keeps to the window's right edge: if the host has not followed
/// a change of the window size, the sizes stay within reach.
pub fn show(scene: &Scene, panel: &Panel) -> Option<Action> {
    let window = scene.painter.clip_rect();
    let short = (window.width() - crate::WINDOW_SIZE.0 as f32).min(0.0);
    let scene = &Scene {
        origin: scene.origin + vec2(short, 0.0),
        ..*scene
    };
    let plate = scene.object(OBJECT);
    let body = scene
        .assets
        .image(&plate.object.image)
        .map_or(Rect::NOTHING, |image| {
            Rect::from_min_size(plate.at, image.size)
        });
    // Clicked, but not in the keyboard's way.
    let outside = scene
        .ui
        .interact(window, plate.id("zone", "outside"), Sense::CLICK);
    scene
        .ui
        .interact(body, plate.id("zone", "body"), Sense::CLICK);
    plate.body();

    let face = Face {
        scene,
        plate,
        panel,
    };
    let mut action = outside.clicked().then_some(Action::Close);
    for asked in [face.calibration(), face.rows()] {
        action = asked.or(action);
    }
    action
}

/// Where a text starts from, on its baseline.
#[derive(Clone, Copy)]
enum From {
    Left(f32),
    Middle(f32),
}

/// A text's weight (a font family of [`crate::app::install_fonts`]), size
/// and colour.
type Style = (&'static str, f32, Color32);

const TITLE: Style = (BOLD, 17.0, CREAM);
const HEADING: Style = (SEMI_BOLD, 13.0, CREAM);
const LABEL: Style = (SEMI_BOLD, 12.5, CREAM);
const HINT: Style = (MEDIUM, 11.0, INK_200);
const UNIT: Style = (SEMI_BOLD, 11.0, INK_200);
const SMALL: Style = (SEMI_BOLD, 10.0, INK_200);
const CAPTION: Style = (MEDIUM, 10.0, INK_200);
const MARK: Style = (SEMI_BOLD, 10.0, EMBER_300);
const SCALE: Style = (SEMI_BOLD, 8.0, SCALE_INK);
const ACT: Style = (BOLD, 11.5, INK_100);
const CHOICE: Style = (SEMI_BOLD, 10.5, INK_200);
const CHOSEN: Style = (BOLD, 10.5, GREEN);
const ERROR: Style = (MEDIUM, 10.0, METER_CLIP);

fn font((weight, size, _): Style) -> FontId {
    FontId::new(size, FontFamily::Name(weight.into()))
}

/// How far below its top a line of text has its baseline.
fn ascent(galley: &Galley) -> f32 {
    let Some(row) = galley.rows.first() else {
        return 0.0;
    };
    row.pos.y + row.row.glyphs.first().map_or(0.0, |g| g.pos.y)
}

struct Face<'a> {
    scene: &'a Scene<'a>,
    plate: Placed<'a>,
    panel: &'a Panel<'a>,
}

impl Face<'_> {
    fn tr(&self, text: Text) -> &'static str {
        tr(text, self.panel.lang)
    }

    /// The zone `name` of the plate, on screen.
    fn zone(&self, name: &str) -> Rect {
        let zone = self.plate.hit(name);
        debug_assert!(zone.is_some(), "no zone {name:?} on the panel");
        zone.unwrap_or(Rect::NOTHING)
    }

    // --------------------------------------------------------------- text

    /// Paints `text` on the baseline `y` (on screen). Returns its place.
    fn paint_text(&self, text: &str, style: Style, from: From, y: f32) -> Rect {
        let painter = self.scene.painter;
        let galley = painter.layout_no_wrap(text.to_owned(), font(style), style.2);
        self.paint_galley(galley, style, from, y)
    }

    fn paint_galley(&self, galley: Arc<Galley>, style: Style, from: From, y: f32) -> Rect {
        let x = match from {
            From::Left(x) => x,
            From::Middle(x) => x - galley.size().x / 2.0,
        };
        let rect = Rect::from_min_size(pos2(x, y - ascent(&galley)), galley.size());
        self.scene.painter.galley(rect.min, galley, style.2);
        rect
    }

    /// Text `(x, y)` from the plate's corner, on its baseline: a label to
    /// assistive technology.
    fn text(&self, text: &str, style: Style, x: f32, y: f32) -> Rect {
        let at = self.plate.point(x, y);
        let rect = self.paint_text(text, style, From::Left(at.x), at.y);
        self.name(rect, text);
        rect
    }

    /// `text`, for assistive technology, at `rect`.
    fn name(&self, rect: Rect, text: &str) -> Response {
        let id = self.plate.id("text", text);
        let response = self.scene.ui.interact(rect, id, Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
        response
    }

    /// `number` on the display `object`; `value`, with its unit, for
    /// assistive technology.
    fn display(&self, object: &'static str, number: &str, value: &str) -> Rect {
        let vfd = self.scene.object(object);
        vfd.body();
        vfd.display(number);
        vfd.overlays();
        let rect = vfd.object.vfd.as_ref().map_or(Rect::NOTHING, |layout| {
            let [x, y, w, h] = layout.rect;
            Rect::from_min_size(vfd.point(x, y), vec2(w, h))
        });
        self.name(rect, value);
        rect
    }

    // ------------------------------------------------------------ buttons

    /// The control in `zone`, described by `info`.
    fn control(&self, zone: &str, enabled: bool, info: impl Fn() -> WidgetInfo) -> Response {
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let id = self.plate.id("zone", zone);
        let response = self.scene.ui.interact(self.zone(zone), id, sense);
        response.widget_info(info);
        if enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
    }

    /// The sprite `name` stretched to the button `rect`.
    fn sprite(&self, name: &str, rect: Rect, tint: Color32) {
        self.scene.assets.paint_stretched(
            self.scene.painter,
            name,
            rect.expand(SPRITE_PAD),
            SPRITE_CORNER,
            tint,
        );
    }

    /// Over a button once it is painted: brighter under the pointer, and
    /// ringed in `ember-500` when it has the keyboard focus.
    fn feedback(&self, response: &Response) {
        let painter = self.scene.painter;
        if response.hovered() && !response.is_pointer_button_down_on() {
            let light = Color32::from_white_alpha(10);
            painter.rect_filled(response.rect.shrink(0.5), RADIUS, light);
        }
        if response.has_focus() {
            painter.rect_stroke(
                response.rect.expand(1.0),
                RADIUS + 1,
                Stroke::new(1.5, EMBER_500),
                StrokeKind::Outside,
            );
        }
    }

    /// A text button in `zone`: `true` when clicked.
    fn button(&self, zone: &str, label: &str) -> bool {
        let r = self.control(zone, true, || {
            WidgetInfo::labeled(Role::Button, true, label)
        });
        let (tint, down) = pressed(&r);
        self.sprite("latch_up", r.rect, tint);
        let c = r.rect.center();
        self.paint_text(label, ACT, From::Middle(c.x), c.y + MIDDLE + down);
        self.feedback(&r);
        r.clicked()
    }

    /// Latching buttons, one of them pushed in: each choice with its zone
    /// and its text. `Some` when one is clicked, also the one pushed in:
    /// another instance may have saved another choice.
    fn latches<T: Copy + PartialEq>(&self, choices: &[(&str, T, String)], chosen: T) -> Option<T> {
        let mut picked = None;
        for (zone, value, label) in choices {
            let on = *value == chosen;
            let r = self.control(zone, true, || {
                WidgetInfo::selected(Role::RadioButton, true, on, label)
            });
            let (tint, down) = pressed(&r);
            let (sprite, style, down) = if on {
                ("latch_down", CHOSEN, 0.0)
            } else {
                ("latch_up", CHOICE, down)
            };
            self.sprite(sprite, r.rect, tint);
            let c = r.rect.center();
            self.paint_text(label, style, From::Middle(c.x), c.y + MIDDLE + down);
            self.feedback(&r);
            if r.clicked() {
                picked = Some(*value);
            }
        }
        picked
    }

    /// An arrow button; a disabled one is dimmed and does nothing.
    fn arrow(&self, zone: &str, sprite: &str, name: &str, enabled: bool) -> Response {
        let r = self.control(zone, enabled, || {
            WidgetInfo::labeled(Role::Button, enabled, name)
        });
        let tint = if enabled {
            pressed(&r).0
        } else {
            Color32::from_gray(110)
        };
        let center = r.rect.center();
        self.scene
            .assets
            .paint_centred_with(self.scene.painter, sprite, center, 1.0, tint);
        if enabled {
            self.feedback(&r);
        }
        r
    }

    /// `‹` and `›` around a display, in the zones `down` and `up`, then the
    /// unit. `can(up)`: the value can still go that way. `Some(up)` when a
    /// step is asked for.
    fn stepper(
        &self,
        [down, up]: [&str; 2],
        name: &str,
        unit: &str,
        can: impl Fn(bool) -> bool,
        display: impl FnOnce(),
    ) -> Option<bool> {
        let lower = self.arrow(
            down,
            "step_left",
            &format!("{name} {STEP_DOWN}"),
            can(false),
        );
        display();
        let raise = self.arrow(up, "step_right", &format!("{name} {STEP_UP}"), can(true));
        let at = raise.rect.right_center() + vec2(UNIT_GAP, MIDDLE);
        self.paint_text(unit, UNIT, From::Left(at.x), at.y);
        match (lower.clicked(), raise.clicked()) {
            (true, _) => Some(false),
            (_, true) => Some(true),
            _ => None,
        }
    }

    // -------------------------------------------------------- calibration

    /// The title, then the calibration: its ladder, its display and its
    /// wizard.
    fn calibration(&self) -> Option<Action> {
        let cal = self.panel.settings.cal_dbfs;
        let lang = self.panel.lang;
        self.text(self.tr(Text::Settings), TITLE, LABEL_X, TITLE_Y);
        let calibration = self.tr(Text::Calibration);
        self.text(calibration, HEADING, LABEL_X, CALIBRATION_Y);
        self.text(self.tr(Text::PlayHard), HINT, LABEL_X, HINT_Y);
        self.ladder(20.0 * self.panel.in_peak.log10(), cal);

        let wizard = Wizard::read(self.scene.shared);
        let (shown, caption) = match wizard {
            Wizard::Done(Some(measured)) => (measured, Text::MeasuredPeak),
            _ => (cal, Text::CalibratedPeak),
        };
        let number = i18n::vfd_number(shown, 1);
        let vfd = self.display(VFD_CAL, &number, &i18n::dbfs(shown, 1, lang));
        let caption = self.tr(caption);
        let below = From::Middle(vfd.center().x);
        let rect = self.paint_text(caption, CAPTION, below, vfd.bottom() + 16.0);
        self.name(rect, caption);

        let mut action = None;
        match wizard {
            Wizard::Idle => {
                if self.button("measure", self.tr(Text::Measure)) {
                    action = Some(Action::Measure);
                }
            }
            Wizard::Measuring(done) => {
                self.progress(done);
                // The host may not be calling the plugin: it would never end.
                if self.button("cancel", self.tr(Text::Cancel)) {
                    action = Some(Action::Cancel);
                }
            }
            Wizard::Done(suggest) => {
                if let Some(v) = suggest {
                    if self.button("measure", self.tr(Text::Apply)) {
                        action = Some(Action::Apply(v));
                    }
                } else {
                    let y = self.zone("measure").center().y - self.plate.at.y + MIDDLE;
                    self.text(self.tr(Text::NoClearSignal), HINT, LABEL_X, y);
                }
                if self.button("cancel", self.tr(Text::Cancel)) {
                    action = Some(Action::Cancel);
                }
            }
        }
        self.error(Row::Calibration, "measure");
        action
    }

    /// The input's `peak` (dBFS) on the ladder, and the mark at the
    /// calibration `cal`, on the same scale.
    fn ladder(&self, peak: f32, cal: f32) {
        let Scene {
            painter, assets, ..
        } = *self.scene;
        let rect = self.zone("ladder");
        let label = self.tr(Text::LiveInput);
        let live = self.text(label, SMALL, LABEL_X, LADDER_LABEL_Y);
        let (lo, hi) = LADDER_DB;
        let meter = self.control("ladder", false, || WidgetInfo {
            value: Some(f64::from(peak.clamp(lo, hi))),
            ..WidgetInfo::labeled(Role::Meter, true, label)
        });
        debug_assert_eq!(meter.rect, rect);

        let pitch = (rect.width() + SEGMENT_GAP) / SEGMENTS as f32;
        for i in 0..lit_segments(peak) {
            let sprite = match segment_zone(i) {
                Zone::Green => "ladder_green",
                Zone::Amber => "ladder_amber",
                Zone::Red => "ladder_red",
            };
            let x = rect.left() + pitch * i as f32 + (pitch - SEGMENT_GAP) / 2.0;
            assets.paint_centred(painter, sprite, pos2(x, rect.center().y));
        }
        let x_of = |db: f32| rect.left() + rect.width() * (db - lo) / (hi - lo);
        let scale_y = self.plate.at.y + SCALE_Y;
        for db in SCALE_MARKS {
            let x = x_of(f32::from(db));
            self.paint_text(&i18n::scale_mark(db), SCALE, From::Middle(x), scale_y);
        }

        let mark = x_of(cal).round_to_pixels(painter.pixels_per_point());
        assets.paint_centred(painter, "cal_marker", pos2(mark, rect.top() - MARK_ABOVE));
        // Beside the mark, unless the ladder's own label is there.
        let x = (mark + MARK_LABEL_GAP).max(live.right() + MARK_LABEL_GAP);
        let x = x - self.plate.at.x;
        self.text(self.tr(Text::Calibrated), MARK, x, LADDER_LABEL_Y);
    }

    /// The measure under way, `done` of it: its button, held in, counts the
    /// seconds left over a bar.
    fn progress(&self, done: f32) {
        // The 0.01 forgives a share a hair under a whole second.
        let left = (MEASURE_SECS * (1.0 - done) - 0.01).ceil().max(0.0) as u32;
        let label = i18n::seconds_left(left, self.panel.lang);
        let r = self.control("measure", false, || WidgetInfo {
            value: Some(f64::from(done)),
            ..WidgetInfo::labeled(Role::ProgressIndicator, true, &label)
        });
        self.sprite("latch_up", r.rect, PRESSED);
        let c = r.rect.center();
        self.paint_text(&label, ACT, From::Middle(c.x), c.y + MIDDLE);
        if done > 0.0 {
            let track = r.rect.shrink(1.0);
            let min = pos2(track.left(), track.bottom() - 2.0);
            let bar = Rect::from_min_size(min, vec2(track.width() * done, 2.0));
            self.scene.painter.rect_filled(bar, 0.0, EMBER_500);
        }
    }

    // --------------------------------------------------------------- rows

    /// The rows under the engraved rule, then the host's line.
    fn rows(&self) -> Option<Action> {
        let lang = self.panel.lang;
        let s = self.panel.settings;
        let mut action = None;

        self.label(Row::GuitarInput, self.tr(Text::GuitarInput), "input_left");
        let choices = [
            ("input_left", InputChannel::Left, Text::InputLeft),
            ("input_right", InputChannel::Right, Text::InputRight),
            ("input_sum", InputChannel::Sum, Text::InputSum),
        ]
        .map(|(zone, channel, text)| (zone, channel, self.tr(text).to_owned()));
        if let Some(channel) = self.latches(&choices, s.input_channel) {
            action = Some(Action::Input(channel));
        }

        let name = self.tr(Text::ReferenceA);
        self.label(Row::ReferenceA, name, "a4_down");
        let a4 = s.a4_hz;
        let step = self.stepper(
            ["a4_down", "a4_up"],
            name,
            i18n::HERTZ,
            |up| step_a4(a4, up) != a4,
            || {
                let hz = a4_whole_hz(a4);
                self.display(VFD_A4, &hz.to_string(), &i18n::hz(hz));
            },
        );
        if let Some(up) = step {
            action = Some(Action::StepA4 { up });
        }

        let name = self.tr(Text::VuReference);
        self.label(Row::VuReference, name, "vu_down");
        let vu = s.vu_ref_dbfs;
        let step = self.stepper(
            ["vu_down", "vu_up"],
            name,
            i18n::DBFS,
            |up| step_vu_ref(vu, up) != vu,
            || {
                let value = i18n::dbfs(vu.round(), 0, lang);
                self.display(VFD_VU, &i18n::vfd_number(vu.round(), 0), &value);
            },
        );
        if let Some(up) = step {
            action = Some(Action::StepVuRef { up });
        }

        self.label(Row::WindowSize, self.tr(Text::WindowSize), "scale_75");
        let choices = [
            ("scale_75", UiScale::P75),
            ("scale_100", UiScale::P100),
            ("scale_125", UiScale::P125),
            ("scale_150", UiScale::P150),
        ]
        .map(|(zone, scale)| (zone, scale, i18n::percent(scale.percent(), lang)));
        if let Some(scale) = self.latches(&choices, self.panel.scale) {
            action = Some(Action::Scale(scale));
        }

        self.label(Row::Language, i18n::LANGUAGE_ROW, "lang_fr");
        let choices = [("lang_fr", Lang::Fr), ("lang_en", Lang::En)]
            .map(|(zone, l)| (zone, l, l.name().to_owned()));
        if let Some(lang) = self.latches(&choices, lang) {
            action = Some(Action::Language(lang));
        }

        if let Some(host) = self.scene.shared.host() {
            let line =
                i18n::host_line(host.sample_rate, host.max_block, host.latency_samples, lang);
            self.text(&line, CAPTION, LABEL_X, HOST_Y);
        }
        action
    }

    /// A row's label, level with its control in `zone`, and the save error
    /// of its change, if any.
    fn label(&self, row: Row, label: &str, zone: &str) {
        let y = self.zone(zone).center().y - self.plate.at.y + MIDDLE;
        self.text(label, LABEL, LABEL_X, y);
        self.error(row, zone);
    }

    /// The save error, if it belongs to `row`, on one line under the
    /// control in `zone`; whole under the pointer. One without a row shows
    /// under the last.
    fn error(&self, row: Row, zone: &str) {
        let error = self.panel.error;
        let Some(e) = error.filter(|e| e.row.unwrap_or(Row::Language) == row) else {
            return;
        };
        let message = i18n::could_not_save(&e.message, self.panel.lang);
        let mut job = LayoutJob::simple_singleline(message.clone(), font(ERROR), ERROR.2);
        let x = self.plate.at.x + LABEL_X;
        job.wrap = TextWrapping::truncate_at_width(TEXT_W);
        let galley = self.scene.painter.layout_job(job);
        let elided = galley.elided;
        let y = self.zone(zone).bottom() + ERROR_BELOW;
        let rect = self.paint_galley(galley, ERROR, From::Left(x), y);
        let response = self.name(rect, &message);
        if elided {
            response.on_hover_text(message);
        }
    }
}

/// A raised button held in: darker.
const PRESSED: Color32 = Color32::from_gray(180);

/// How a button looks under the pointer's button: its tint, and how far
/// its text goes down.
fn pressed(response: &Response) -> (Color32, f32) {
    if response.is_pointer_button_down_on() {
        (PRESSED, 1.0)
    } else {
        (Color32::WHITE, 0.0)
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
            ("ink-100", INK_100),
            ("ink-200", INK_200),
            ("ember-500", EMBER_500),
            ("ember-300", EMBER_300),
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
