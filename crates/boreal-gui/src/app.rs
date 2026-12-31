//! The window: [`BorealUi`] draws it and runs without a host; [`BorealApp`]
//! connects it to nice-plug-egui.

mod atelier;

use crate::assets::{Assets, Manifest, texture_scale_for};
use crate::atelier::{Atelier, Popup};
use crate::audio::AudioDesk;
use crate::ballistics::{Needle, VU_STOPS};
use crate::board::{ATELIER, Board, GUEST_KNOBS, GUEST_PARAMS, Guest, Place, SharedBoard};
use crate::bridge::{Bridge, NiceBridge, Tracked};
use crate::catalog::{self, CATALOG, Entry};
use crate::favorites::Favorites;
use crate::i18n::{self, Lang, vfd_a4};
use crate::layout::{self, Floor, Line};
use crate::live::{Levels, Live};
use crate::motion::{drive_vu, reduce_motion, work_area};
use crate::presets::Presets;
use crate::settings::{Change, UiScale, Unsaved, UserSettings, step_vu_ref};
use crate::shared::{AtomicF32, CAL_DONE, CAL_IDLE, Shared};
use crate::tuner_logic::{Lights, Press, TunerOutput, TunerPanel, a4_whole_hz, next_mode, step_a4};
use crate::views::browser::{self, Browser};
use crate::views::settings::{Action, Panel, Row, SaveError, Wizard};
use crate::views::tuner::{Click, Look};
use crate::views::{self, Meters, Page, Scene};
use crate::widgets::{is_on, set_once};
use crate::{WINDOW_SIZE, WindowThread};
use boreal_atelier::Workshop;
use egui::{Area, Color32, Id, Key, Modifiers, Order, ViewportCommand, vec2};
use nice_plug_core::context::gui::GuiContext;
use nice_plug_core::params::Params;
use nice_plug_egui::baseview::HandlerError;
use nice_plug_egui::{Frame, NiceEguiApp};
use std::borrow::Cow;
use std::mem::discriminant;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering, fence};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

/// `bg-000` (design system, Stage theme): the window background.
pub const BG_000: Color32 = Color32::from_rgb(0x08, 0x0b, 0x10);

/// The interface's text face (OFL, see `ASSETS.md`).
const ARCHIVO_REGULAR: &[u8] = include_bytes!("../assets/gen/fonts/Archivo-Regular.ttf");

/// Its other weights, each a font family of this name.
pub const MEDIUM: &str = "Archivo Medium";
pub const SEMI_BOLD: &str = "Archivo SemiBold";
pub const BOLD: &str = "Archivo Bold";
/// The capitals printed on the workshop's boxes, and nothing else: Archivo
/// at `wght` 800, `wdth` 125.
pub const PRINTED: &str = "Archivo Printed";
const WEIGHTS: [(&str, &[u8]); 4] = [
    (
        PRINTED,
        include_bytes!("../assets/atelier/Archivo-Printed.ttf"),
    ),
    (
        MEDIUM,
        include_bytes!("../assets/gen/fonts/Archivo-Medium.ttf"),
    ),
    (
        SEMI_BOLD,
        include_bytes!("../assets/gen/fonts/Archivo-SemiBold.ttf"),
    ),
    (BOLD, include_bytes!("../assets/gen/fonts/Archivo-Bold.ttf")),
];

/// Gives `ctx` Archivo as its only font, in four weights. egui is built
/// without its own fonts, and text drawn without one panics. Takes effect
/// at the next frame.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::empty();
    fonts.font_data.insert(
        "Archivo".to_owned(),
        Arc::new(egui::FontData::from_static(ARCHIVO_REGULAR)),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts
            .families
            .entry(family)
            .or_default()
            .push("Archivo".to_owned());
    }
    for (name, data) in WEIGHTS {
        let data = Arc::new(egui::FontData::from_static(data));
        fonts.font_data.insert(name.to_owned(), data);
        let family = egui::FontFamily::Name(name.into());
        let mut faces = vec![name.to_owned()];
        if name == PRINTED {
            faces.push(BOLD.to_owned());
        }
        fonts.families.insert(family, faces);
    }
    ctx.set_fonts(fonts);
}

/// The window repaints this often while open (60 images per second).
pub const REPAINT_EVERY: Duration = Duration::from_nanos(1_000_000_000 / 60);

/// A window scale the settings panel asked for: the window's new size in
/// logical pixels (1200 × 870 zoomed, rounded) and egui's zoom factor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaleRequest {
    pub size: (u32, u32),
    pub factor: f32,
}

impl ScaleRequest {
    pub fn new(scale: UiScale) -> Self {
        let factor = scale.factor();
        let side = |v: f64| (v * f64::from(factor)).round() as u32;
        ScaleRequest {
            size: (side(WINDOW_SIZE.0), side(WINDOW_SIZE.1)),
            factor,
        }
    }
}

/// What the editor does with the scale the panel asked for, after the
/// frame: egui zooms by its factor from the next frame on, which
/// [`SizeCheck::Ask`] makes ask for 1200 × 870 points at that zoom, the
/// request's size. egui-baseview resizes the window, and baseview asks the
/// host for the same size through nice-plug-egui's adapter
/// (`request_resize` in its `editor.rs`). That frame also loads the
/// textures for the new pixels per point.
///
/// For the zoom alone, egui-baseview would resize too, but from the size
/// the window has, which is not always that of its zoom: 125, 75, then
/// 100 % ended on 871 pixels, and 100 % after a size the host had refused
/// on 800 × 580.
pub fn apply_pending_scale(ctx: &egui::Context, boreal: &mut BorealUi) {
    if let Some(request) = boreal.pending_scale.take() {
        ctx.set_zoom_factor(request.factor);
        boreal.size_check = SizeCheck::Ask;
    }
}

/// What the next frame does about the window's size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SizeCheck {
    /// A window's first frame: asks for 1200 × 870 points if it has another
    /// size.
    Compare,
    /// The scale changed: asks for them whatever its size, for this frame's
    /// change of zoom resizes it too.
    Ask,
    Done,
}

/// The whole interface, independent of the host.
pub struct BorealUi {
    bridge: Tracked,
    shared: Arc<Shared>,
    settings: UserSettings,
    /// The window scale in force: the one chosen in the settings, or the one
    /// the window first opened at.
    scale: UiScale,
    /// The player's changes that no save has written yet: those since the
    /// first error.
    unsaved: Vec<Unsaved>,
    /// Where the settings panel saves; `None` if the system has no
    /// configuration folder.
    settings_path: Option<PathBuf>,
    /// The scene's textures, for the open window's egui context.
    assets: Option<Assets>,
    vu_in: Needle,
    vu_out: Needle,
    live: Live,
    /// The levels and the pitch this frame shows.
    levels: Levels,
    /// The system's reduced-motion setting, read at most once a second.
    reduce_motion: (bool, Option<Instant>),
    /// The TN-1, open or not: its hold, meter and button feedback.
    tuner: TunerPanel,
    /// The window's clock (egui time) at the last frame.
    last_time: f64,
    /// What the top bar's display showed in the last frame.
    vfd: Cow<'static, str>,
    /// The language without a choice in the settings (installer, system).
    default_lang: Lang,
    /// The settings panel is open. Never with the tuner.
    panel_open: bool,
    /// The last save failed: why, and under which row of the panel.
    save_error: Option<SaveError>,
    /// A window scale for the editor to apply ([`apply_pending_scale`]).
    pending_scale: Option<ScaleRequest>,
    size_check: SizeCheck,
    presets: Presets,
    /// The project's board.
    board: Arc<SharedBoard>,
    /// The pedals of this version.
    built_in: &'static [Entry],
    /// All there are to choose from, the player's own among them.
    catalog: Vec<Entry>,
    /// What `catalog` was made of.
    made_of: MadeOf,
    /// The player's pedals: with the first window.
    shop: Option<Arc<Workshop>>,
    looked: Option<Instant>,
    /// The board heard in place of the project's.
    trial: Option<Board>,
    favorites: Favorites,
    /// The pedal browser, when it is open.
    browser: Option<Browser>,
    /// L'atelier, and whether it is shown.
    atelier: Atelier,
    at_work: bool,
    /// The sound card, when there is no host; whether its sheet is open,
    /// and the list open on it.
    audio: Option<Arc<dyn AudioDesk>>,
    audio_open: bool,
    audio_list: Option<Popup>,
    drag: Option<Drag>,
}

/// What the list of pedals was last made of: the turn of the library, and
/// the pedals of the project.
#[derive(Default, PartialEq)]
struct MadeOf {
    turn: Option<u64>,
    seated: Vec<(String, usize)>,
}

/// How often the player's pedals are read again: another instance may have
/// changed them.
const LOOK_EVERY: Duration = Duration::from_secs(2);

/// A pedal in the player's hand.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Drag {
    pedal: &'static str,
    /// Where it would land; `None` away from the board.
    target: Option<Place>,
}

/// How often the system's reduced-motion setting is read.
const REDUCE_MOTION_EVERY: Duration = Duration::from_secs(1);

impl BorealUi {
    /// Saves its settings to [`UserSettings::default_path`]. Tells the
    /// audio thread what the settings say.
    pub fn new(bridge: Box<dyn Bridge>, shared: Arc<Shared>, settings: UserSettings) -> Self {
        let live = Live::new(&shared);
        let boreal = Self {
            bridge: Tracked::new(bridge),
            shared,
            settings,
            scale: settings.ui_scale.unwrap_or_default(),
            unsaved: Vec::new(),
            settings_path: UserSettings::default_path(),
            assets: None,
            vu_in: resting_vu(),
            vu_out: resting_vu(),
            live,
            levels: Levels::default(),
            reduce_motion: (false, None),
            tuner: TunerPanel::default(),
            last_time: 0.0,
            vfd: Cow::Borrowed(boreal_dsp::presets::INIT),
            presets: Presets::default(),
            default_lang: i18n::default_lang(),
            panel_open: false,
            save_error: None,
            pending_scale: None,
            size_check: SizeCheck::Compare,
            board: Arc::default(),
            built_in: CATALOG,
            catalog: CATALOG.to_vec(),
            made_of: MadeOf::default(),
            shop: None,
            looked: None,
            trial: None,
            favorites: Favorites::default(),
            browser: None,
            atelier: Atelier::default(),
            at_work: false,
            audio: None,
            audio_open: false,
            audio_list: None,
            drag: None,
        };
        boreal.tell_audio();
        boreal
    }

    /// Gives the audio thread what it needs of the settings: the
    /// calibration, the guitar's input and the TN-1's output.
    fn tell_audio(&self) {
        let s = &self.settings;
        let bypass = s.tuner_output == TunerOutput::Bypass;
        self.shared.cal_dbfs.store(s.cal_dbfs);
        self.shared.tuner_bypass.store(bypass, Ordering::Relaxed);
        self.shared.set_input_channel(s.input_channel);
    }

    /// The reduced-motion setting, asked of the system once a second.
    fn reduce_motion(&mut self, now: Instant) -> bool {
        let (value, read_at) = self.reduce_motion;
        if read_at.is_some_and(|t| now.duration_since(t) < REDUCE_MOTION_EVERY) {
            return value;
        }
        let value = reduce_motion();
        self.reduce_motion = (value, Some(now));
        value
    }

    /// Takes the levels and the pitch for this frame, and moves both VU
    /// needles toward the levels.
    fn step_meters(&mut self, dt: f32) {
        let reduce = self.reduce_motion(Instant::now());
        let reference = self.settings.vu_ref_dbfs;
        self.levels = self.live.read(&self.shared, dt);
        let Levels {
            in_rms, out_rms, ..
        } = self.levels;
        drive_vu(&mut self.vu_in, in_rms, reference, dt, reduce);
        drive_vu(&mut self.vu_out, out_rms, reference, dt, reduce);
    }

    /// Saves its settings to `path` instead (tests).
    pub fn with_settings_path(mut self, path: PathBuf) -> Self {
        self.settings_path = Some(path);
        self
    }

    /// Shows and changes the project's `board`.
    pub fn with_board(mut self, board: Arc<SharedBoard>) -> Self {
        self.board = board;
        self
    }

    /// Lets the player choose the sound card of `desk`.
    pub fn with_audio(mut self, desk: Arc<dyn AudioDesk>) -> Self {
        self.audio = Some(desk);
        self
    }

    /// Goes through `presets` with the top bar's arrows.
    pub fn with_presets(mut self, presets: Presets) -> Self {
        self.presets = presets;
        self
    }

    /// Chooses from `catalog` instead (tests).
    #[doc(hidden)]
    pub fn with_catalog(mut self, catalog: &'static [Entry]) -> Self {
        self.built_in = catalog;
        self.catalog = catalog.to_vec();
        self
    }

    pub fn board(&self) -> &SharedBoard {
        &self.board
    }

    /// The pedal browser, when it is open.
    pub fn browser(&self) -> Option<&Browser> {
        self.browser.as_ref()
    }

    pub fn open_browser(&mut self) {
        self.browser = Some(Browser::default());
    }

    /// Closes the pedal browser; what was only tried is not heard any more.
    fn close_browser(&mut self) {
        self.browser = None;
        self.board.try_out(None);
    }

    pub fn favorites(&self) -> &Favorites {
        &self.favorites
    }

    /// The window opened at `scale`.
    pub fn with_scale(mut self, scale: UiScale) -> Self {
        self.scale = scale;
        self
    }

    pub fn settings(&self) -> &UserSettings {
        &self.settings
    }

    pub fn settings_path(&self) -> Option<&Path> {
        self.settings_path.as_deref()
    }

    /// The TN-1's lights in the last frame, open or not.
    pub fn tuner_lights(&self) -> &Lights {
        self.tuner
            .lights(self.shared.tuner_open.load(Ordering::Relaxed))
    }

    /// The TN-1 is at high brightness (rule R42; never saved).
    pub fn tuner_bright(&self) -> bool {
        self.tuner.bright()
    }

    /// What the top bar's display showed in the last frame.
    pub fn vfd_text(&self) -> &str {
        &self.vfd
    }

    /// The interface language: the settings' choice, otherwise the
    /// installer's or the system's (rule R31).
    pub fn lang(&self) -> Lang {
        self.settings.language.unwrap_or(self.default_lang)
    }

    /// The settings panel is open.
    pub fn settings_open(&self) -> bool {
        self.panel_open
    }

    /// Opens the settings panel, and closes the tuner.
    pub fn open_settings(&mut self) {
        self.shared.tuner_open.store(false, Ordering::Relaxed);
        self.panel_open = true;
    }

    /// Asks the editor for the window scale `scale`, after this frame.
    pub fn request_scale(&mut self, scale: UiScale) {
        self.pending_scale = Some(ScaleRequest::new(scale));
    }

    /// The window scale the panel asked for and the editor has not yet
    /// applied.
    pub fn pending_scale(&self) -> Option<ScaleRequest> {
        self.pending_scale
    }

    /// The player changed a setting: in force at once, then saved. A save
    /// that fails leaves it in force for this session, and is kept, to be
    /// shown under `row` in the panel.
    fn change(&mut self, change: Change, row: Option<Row>) {
        change.apply(&mut self.settings);
        self.unsaved
            .retain(|u| discriminant(&u.change) != discriminant(&change));
        self.unsaved.push(change.into());
        self.save_changes(row);
    }

    /// Writes the player's changes to the settings file, from the interface
    /// thread; every save goes through here. One that succeeds writes them
    /// all, so it clears the error. A change that an earlier save failed to
    /// write gives way to a newer value in the file, which applies here.
    fn save_changes(&mut self, row: Option<Row>) {
        let Some(path) = &self.settings_path else {
            return;
        };
        // The folder does not exist before the first save.
        let dir = path.parent().unwrap_or(Path::new(""));
        let input = self.settings.input_channel;
        let result = std::fs::create_dir_all(dir)
            .and_then(|()| self.settings.save_changes(&mut self.unsaved, path));
        self.save_error = result.err().map(|e| SaveError {
            row,
            message: e.to_string(),
        });
        self.tell_audio();
        if self.settings.input_channel != input {
            self.input_changed();
        }
    }

    /// Takes in what the settings file holds by now: another instance of
    /// the plugin may have written it. The window keeps its size, and the
    /// changes that could not be saved stay in force, unless the file has a
    /// newer value.
    fn reload_settings(&mut self) {
        let Some(path) = &self.settings_path else {
            return;
        };
        let ui_scale = self.settings.ui_scale;
        self.settings.reload(&mut self.unsaved, path);
        self.settings.ui_scale = ui_scale;
        if self.unsaved.is_empty() {
            self.save_error = None;
        }
        self.tell_audio();
    }

    /// `T` opens or closes the tuner, unless a text field has the focus;
    /// Escape puts back the pedal in hand, or else closes the tuner, the
    /// settings panel, then the pedal browser, once its search is empty, or
    /// L'atelier. A key is taken from the input only when it acts.
    fn keys(&mut self, ctx: &egui::Context) {
        let open = &self.shared.tuner_open;
        let over = open.load(Ordering::Relaxed) || self.panel_open;
        let closes = over
            || self.audio_open
            || self.browser.is_some()
            || self.at_work
            || self.drag.is_some();
        let typing = ctx.text_edit_focused();
        let (toggle, close) = ctx.input_mut(|i| {
            (
                !typing && i.consume_key(Modifiers::NONE, Key::T),
                closes && i.consume_key(Modifiers::NONE, Key::Escape),
            )
        });
        let work = !over && !typing && self.at_work;
        let steps = ctx.input_mut(|i| {
            let ctrl = Modifiers::COMMAND;
            // The longer one first: the other one matches it too.
            let forward = work
                && (i.consume_key(ctrl | Modifiers::SHIFT, Key::Z) || i.consume_key(ctrl, Key::Y));
            (work && i.consume_key(ctrl, Key::Z), forward)
        });
        if let (true, Some(open)) = (steps.0 || steps.1, &mut self.atelier.open) {
            open.step(steps.0, self.last_time);
        }
        if toggle {
            open.fetch_xor(true, Ordering::Relaxed);
        }
        if close {
            if self.drag.take().is_some() {
                // The pedal goes back where it was.
            } else if open.load(Ordering::Relaxed) {
                open.store(false, Ordering::Relaxed);
            } else if self.panel_open {
                self.panel_open = false;
            } else if self.audio_list.take().is_some() {
                // The list first, then its sheet.
            } else if self.audio_open {
                self.audio_open = false;
            } else if self.at_work {
                self.atelier_back();
            } else if let Some(browser) = &mut self.browser {
                if browser.query.is_empty() {
                    self.close_browser();
                } else {
                    browser.query.clear();
                }
            }
        }
    }

    /// What a click on the settings panel does. Each change applies at
    /// once, then is saved.
    fn settings_action(&mut self, action: Action) {
        let s = self.settings;
        let (change, row) = match action {
            Action::Close => {
                self.panel_open = false;
                return;
            }
            Action::Measure => {
                self.shared.request_measure();
                return;
            }
            Action::Cancel => {
                self.shared.cancel_measure();
                return;
            }
            Action::Apply(cal) => {
                self.shared.cal_dbfs.store(cal);
                self.end_measure();
                (Change::Calibration(cal), Row::Calibration)
            }
            Action::Input(channel) => {
                self.shared.set_input_channel(channel);
                if channel != s.input_channel {
                    self.input_changed();
                }
                (Change::InputChannel(channel), Row::GuitarInput)
            }
            Action::StepA4 { up } => (Change::A4(step_a4(s.a4_hz, up)), Row::ReferenceA),
            Action::StepVuRef { up } => (
                Change::VuRef(step_vu_ref(s.vu_ref_dbfs, up)),
                Row::VuReference,
            ),
            Action::Scale(scale) => {
                if scale != self.scale {
                    self.scale = scale;
                    self.request_scale(scale);
                }
                (Change::Scale(scale), Row::WindowSize)
            }
            Action::Language(lang) => (Change::Language(lang), Row::Language),
        };
        // A step at its bound writes nothing; a calibration always does.
        let writes = match change {
            Change::Calibration(_) => true,
            Change::InputChannel(_) | Change::Scale(_) | Change::Language(_) => {
                self.choice_writes(change)
            }
            _ => changes(change, s),
        };
        if writes {
            self.change(change, Some(row));
        }
    }

    /// Whether a choice is to be saved. One made again is, if the file has
    /// another one: another instance may have saved it.
    fn choice_writes(&self, change: Change) -> bool {
        changes(change, self.settings)
            || self
                .settings_path
                .as_deref()
                .is_some_and(|path| changes(change, UserSettings::load_from(path)))
    }

    /// The guitar is on another input: what was measured on the old one
    /// does not hold.
    fn input_changed(&self) {
        match Wizard::read(&self.shared) {
            Wizard::Measuring(_) => self.shared.request_measure(),
            Wizard::Done(_) => self.shared.cancel_measure(),
            Wizard::Idle => {}
        }
    }

    /// The result of a measure was shown: back to idle.
    fn end_measure(&self) {
        let _ = self.shared.cal_state.compare_exchange(
            CAL_DONE,
            CAL_IDLE,
            Ordering::Relaxed,
            Ordering::Relaxed,
        );
    }

    /// One frame of the tuner, open or not: its lights from the published
    /// pitch.
    fn step_tuner(&mut self, now: f64, dt: f32) {
        let reduce = self.reduce_motion(Instant::now());
        let mode_led = Manifest::embedded().objects[views::tuner::OBJECT]
            .modes
            .get(usize::from(self.settings.tuner_mode))
            .map_or(0, |m| m.led);
        let hz = self.levels.tuner_hz;
        self.tuner
            .frame(hz, &self.settings, mode_led, now, dt, reduce);
    }

    /// The TN-1's cable goes to the jack of `output` (rule R42): the audio
    /// thread hears of it at once, and it is saved.
    fn set_tuner_output(&mut self, output: TunerOutput) {
        let bypass = output == TunerOutput::Bypass;
        self.shared.tuner_bypass.store(bypass, Ordering::Relaxed);
        let change = Change::TunerOutput(output);
        if self.choice_writes(change) {
            self.change(change, None);
        }
    }

    /// The STREAM / CENT button's `press` this frame: a short one
    /// switches the display on release (saved); a long one the brightness.
    fn meter_button(&mut self, press: Press, now: f64) {
        if self.tuner.meter_button(press, now) {
            let meter = self.settings.tuner_meter.toggled();
            self.change(Change::TunerMeter(meter), None);
        }
    }

    /// What a click on the open tuner does.
    fn tuner_click(&mut self, click: Click, now: f64) {
        match click {
            Click::Close => self.shared.tuner_open.store(false, Ordering::Relaxed),
            Click::Mode => {
                self.tuner.show_mode(now);
                let mode = next_mode(self.settings.tuner_mode);
                self.change(Change::TunerMode(mode), None);
            }
            Click::Jack(output) => self.set_tuner_output(output),
            Click::PitchDown | Click::PitchUp => {
                let a4 = step_a4(self.settings.a4_hz, click == Click::PitchUp);
                self.tuner.show_pitch(now);
                if a4 != self.settings.a4_hz {
                    // The same value as the panel's reference A (rule R40).
                    self.change(Change::A4(a4), Some(Row::ReferenceA));
                }
            }
        }
    }

    /// Changes the project's board. The host hears of it by the switch of
    /// `pedal`, a parameter: it has no other way to know that there is
    /// something to save. A pedal that joins the board is `on`.
    fn edit_board(&self, pedal: &str, on: bool, change: impl FnOnce(&mut Board)) {
        let before = self.switch_of(pedal);
        self.board.edit(change);
        if let Some(switch) = self.switch_of(pedal).or(before) {
            let now = self.bridge.normalized(switch);
            set_once(&self.bridge, switch, if on { 1.0 } else { now });
        }
    }

    /// The parameter that switches `pedal`; for one of L'atelier, that of
    /// its seat, or of the one it would take.
    fn switch_of(&self, pedal: &str) -> Option<&'static str> {
        let entry = catalog::entry(&self.catalog, pedal)?;
        if entry.guest.is_none() {
            return views::param(entry.object, "led", 1);
        }
        let board = self.board.read();
        let seat = board.guest(pedal).map(|g| g.seat);
        Some(GUEST_PARAMS[seat.or_else(|| board.free_seat())?][0])
    }

    /// Turns the parameters of the seat that `guest` is about to take to
    /// where it has its knobs, switched on.
    fn sit(&self, guest: &Guest) {
        let Some(seat) = self.board.read().free_seat() else {
            return;
        };
        set_once(&self.bridge, GUEST_PARAMS[seat][0], 1.0);
        for i in 0..guest.made.knobs.len().min(GUEST_KNOBS) {
            let v = (guest.value(i) / 10.0) as f32;
            set_once(&self.bridge, GUEST_PARAMS[seat][1 + i], v);
        }
    }

    fn guest_of(&self, pedal: &str) -> Option<Guest> {
        catalog::entry(&self.catalog, pedal)?.guest.clone()
    }

    /// The pedals to choose from: those of this version, the player's, and
    /// those that only the project has.
    fn step_catalog(&mut self, now: Instant) {
        let Some(shop) = self.shop.clone() else {
            return;
        };
        let mut library = shop.library();
        if (self.looked).is_none_or(|t| now.duration_since(t) >= LOOK_EVERY) {
            self.looked = Some(now);
            library.refresh();
        }
        let board = self.board.read();
        let seated = board.guests();
        let seated = seated.map(|(id, g)| (id.to_owned(), Arc::as_ptr(&g.made) as usize));
        let made_of = MadeOf {
            turn: Some(library.turn()),
            seated: seated.collect(),
        };
        if made_of == self.made_of {
            return;
        }
        let mut catalog = self.built_in.to_vec();
        for (id, draft) in library.drafts() {
            if let Some(guest) = Guest::new(&draft.work) {
                catalog.push(Entry::workshop(&format!("{ATELIER}{id}"), guest));
            }
        }
        for (id, guest) in board.guests() {
            if catalog::entry(&catalog, id).is_none() {
                catalog.push(Entry::workshop(id, guest.clone()));
            }
        }
        drop(board);
        self.catalog = catalog;
        self.made_of = made_of;
    }

    /// Keeps the player's pedals in `dir` instead (tests).
    #[doc(hidden)]
    pub fn with_shop(mut self, shop: Arc<Workshop>) -> Self {
        self.shop = Some(shop);
        self
    }

    /// What a click or a drag in the browser does.
    fn browser_action(&mut self, action: browser::Action) {
        use browser::Action;
        match action {
            Action::Close => self.close_browser(),
            Action::Choose(pedal) => self.choose(pedal),
            Action::Keep(pedal) => {
                let guest = self.guest_of(pedal);
                self.edit_board(pedal, true, |board| {
                    let place = match &guest {
                        Some(guest) => board.usual_place_of(guest),
                        None => board.usual_place(pedal),
                    };
                    board.bring(pedal, guest.as_ref(), place);
                });
                self.choose(pedal);
            }
            Action::Remove(pedal) => {
                self.edit_board(pedal, false, |board| {
                    board.take(pedal);
                });
                self.unchoose();
            }
            Action::Star(pedal, on) => {
                let path = self.settings_path.as_deref().map(Favorites::beside);
                let saved = path.is_some_and(|path| {
                    let dir = path.parent().unwrap_or(Path::new(""));
                    let made = std::fs::create_dir_all(dir);
                    made.and_then(|()| self.favorites.save(pedal, on, &path))
                        .is_ok()
                });
                if !saved {
                    self.favorites.set(pedal, on);
                }
            }
            Action::Grab(pedal) => self.grab(pedal),
            Action::Workshop(pedal) => self.open_atelier(pedal),
        }
    }

    /// The pedal `pedal` close up in the browser. One that is not on the
    /// board is tried switched on: its switch acts on nothing else.
    fn choose(&mut self, pedal: &'static str) {
        let guest = self.guest_of(pedal);
        let Some(browser) = &mut self.browser else {
            return;
        };
        let again = browser.chosen == Some(pedal);
        browser.chosen = Some(pedal);
        browser.without = false;
        browser.guest = guest.clone();
        if self.board.read().holds(pedal) {
            return;
        }
        if let Some(guest) = guest {
            // Chosen again, its knobs stay where the player put them.
            if !again {
                self.sit(&guest);
            }
        } else if let Some(switch) = self.switch_of(pedal)
            && !is_on(self.bridge.normalized(switch))
        {
            set_once(&self.bridge, switch, 1.0);
        }
    }

    fn unchoose(&mut self) {
        if let Some(browser) = &mut self.browser {
            browser.chosen = None;
            browser.guest = None;
            browser.without = false;
        }
    }

    fn grab(&mut self, pedal: &'static str) {
        let target = self.board.read().place_of(pedal);
        self.drag = Some(Drag { pedal, target });
        if self
            .browser
            .as_ref()
            .is_some_and(|b| b.chosen != Some(pedal))
        {
            self.unchoose();
        }
    }

    /// The board this frame shows: the saved one, with the pedal tried in
    /// the browser, or the one in hand where it would land.
    fn shown_board(&self) -> Board {
        let saved = self.board.read();
        if self.at_work {
            return self.board_at_work(&saved);
        }
        let Some(Drag { pedal, target }) = self.drag else {
            let browser = self.browser.as_ref();
            return browser.map_or_else(|| saved.clone(), |b| b.shown(&saved));
        };
        let mut board = saved.clone();
        match target {
            Some(place) => {
                board.bring(pedal, self.guest_of(pedal).as_ref(), place);
            }
            None => {
                board.take(pedal);
            }
        }
        board
    }

    /// The pedal in hand follows the pointer, and drops when it is let go:
    /// on the board, or off it over the browser's shelves.
    fn step_drag(&mut self, ctx: &egui::Context, shown: &Board) {
        let Some(Drag { pedal, .. }) = self.drag else {
            return;
        };
        let (at, down) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down()));
        let origin = ctx.content_rect().min.to_vec2();
        let target = at.map(|p| p - origin).and_then(|p| {
            if self.browser.is_some() {
                Line::new(shown).target(p, pedal)
            } else {
                Floor::new(shown).target(p, pedal)
            }
        });
        if down {
            self.drag = Some(Drag { pedal, target });
            return;
        }
        self.drag = None;
        let from = self.board.read().place_of(pedal);
        match target {
            Some(place) => {
                if from != Some(place) {
                    let guest = self.guest_of(pedal);
                    let tried = self.browser.as_ref().and_then(|b| b.chosen) == Some(pedal);
                    if let Some(guest) = guest.as_ref().filter(|_| from.is_none() && !tried) {
                        self.sit(guest);
                    }
                    self.edit_board(pedal, from.is_none(), |board| {
                        board.bring(pedal, guest.as_ref(), place);
                    });
                }
                if self.browser.is_some() {
                    self.choose(pedal);
                }
            }
            None if from.is_some() && self.browser.is_some() => {
                self.browser_action(browser::Action::Remove(pedal));
            }
            None => {}
        }
    }

    /// Lets the browser's trial be heard, or the board again.
    fn hear(&mut self) {
        let trial = match &self.browser {
            _ if self.at_work => self.trial_at_work(),
            Some(browser) if self.drag.is_none() => browser.trial(&self.board.read()),
            _ => None,
        };
        let changed = match &trial {
            Some(_) => trial != self.trial || !self.board.trying(),
            None => self.board.trying(),
        };
        if changed {
            self.board.try_out(trial.as_ref());
        }
        self.trial = trial;
    }

    /// The pedal in hand, over everything, under the pointer.
    fn paint_held(&self, ui: &egui::Ui, board: &Board, zoom: f32) {
        let ctx = ui.ctx();
        let Some(Drag { pedal, .. }) = self.drag else {
            return;
        };
        let Some(at) = ctx.input(|i| i.pointer.latest_pos()) else {
            return;
        };
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        let Some(assets) = &self.assets else { return };
        let layer = egui::LayerId::new(Order::Tooltip, Id::unique("held"));
        let painter = ctx.layer_painter(layer);
        let Some(entry) = catalog::entry(&self.catalog, pedal) else {
            return;
        };
        let object = assets.object(entry.object);
        let size = layout::PEDAL * zoom;
        let at = at - size / 2.0;
        if entry.guest.is_some() {
            let origin = ctx.content_rect().min;
            let scene = self.scene(ui, &painter, assets, board, origin);
            let at = at - origin.to_vec2();
            views::floor::paint(&scene, entry, at, zoom, self.tuner_lights(), false);
            return;
        }
        let tint = Color32::WHITE;
        if let Some(shadow) = &object.shadow {
            // As on the floor, a little lower: the pedal is off it.
            let full = assets
                .image(&shadow.image)
                .map_or(egui::Vec2::ZERO, |i| i.size);
            let middle = at + (vec2(shadow.dx, shadow.dy + 5.0) + full / 2.0) * zoom;
            assets.paint_centred_with(&painter, &shadow.image, middle, zoom, tint);
        }
        assets.paint_centred_with(&painter, &object.image, at + size / 2.0, zoom, tint);
        for knob in &object.knobs {
            let v = views::param(entry.object, &knob.label, 1)
                .map_or(0.0, |id| self.bridge.normalized(id));
            let at = at + vec2(knob.cx, knob.cy) * zoom;
            assets.paint_frame(&painter, &knob.filmstrip, at, v, zoom);
        }
    }

    fn scene<'a>(
        &'a self,
        ui: &'a egui::Ui,
        painter: &'a egui::Painter,
        assets: &'a Assets,
        board: &'a Board,
        origin: egui::Pos2,
    ) -> Scene<'a> {
        Scene {
            ui,
            painter,
            assets,
            bridge: &self.bridge,
            shared: &self.shared,
            origin,
            catalog: &self.catalog,
            board,
        }
    }

    /// Runs `show` on a layer of its own that covers the window, over the
    /// scene; `None` without textures.
    fn over_scene<R>(
        &self,
        ctx: &egui::Context,
        layer: &str,
        show: impl FnOnce(&Scene) -> R,
    ) -> Option<R> {
        let window = ctx.content_rect();
        let assets = self.assets.as_ref()?;
        let shown = Area::new(Id::unique(layer))
            .order(Order::Foreground)
            .fixed_pos(window.min)
            .constrain(false)
            .show(ctx, |ui| {
                // The layer covers the window, so the wheel too stops there.
                ui.expand_to_include_rect(window);
                let painter = ui.painter().with_clip_rect(window);
                let board = self.board.read().clone();
                show(&self.scene(ui, &painter, assets, &board, window.min))
            });
        Some(shown.inner)
    }

    pub fn shared(&self) -> &Arc<Shared> {
        &self.shared
    }

    pub fn bridge(&self) -> &dyn Bridge {
        &self.bridge
    }

    /// The host's parameter access changes each time the window opens.
    pub fn set_bridge(&mut self, bridge: Box<dyn Bridge>) {
        self.bridge.end_open();
        self.bridge = Tracked::new(bridge);
    }

    /// Ends the gestures still in flight (the window closed mid-drag).
    /// Does nothing when none is open.
    pub fn end_gestures(&self) {
        self.bridge.end_open();
    }

    /// The window closed, or the host hid it: the tuner closes (it mutes the output), so does
    /// the settings panel, with its measure; the gestures in flight end, the
    /// textures go, and the tuner forgets its timers, which the next
    /// window's clock would misread. Twice does no more than once.
    pub fn editor_closed(&mut self) {
        self.shared.tuner_open.store(false, Ordering::Relaxed);
        self.panel_open = false;
        self.close_audio();
        self.drag = None;
        self.end_atelier();
        self.close_browser();
        self.pending_scale = None;
        self.shared.cancel_measure();
        self.end_gestures();
        self.release_textures();
        self.forget_the_note();
    }

    fn close_audio(&mut self) {
        self.audio_open = false;
        self.audio_list = None;
    }

    /// The tuner forgets its note and its timers, and what is published is
    /// old until the host plays another block.
    fn forget_the_note(&mut self) {
        self.tuner.reset();
        self.live = Live::new(&self.shared);
    }

    /// A window opens: nothing of the last one comes back, whatever
    /// happened to it (a measure may have started as it closed), and the
    /// settings are read again.
    pub fn editor_opened(&mut self) {
        self.editor_closed();
        self.reload_settings();
        // Nothing sounds before the player says where the guitar is.
        self.audio_open = (self.audio.as_ref()).is_some_and(|a| a.state().needs_the_player());
        if let Some(path) = &self.settings_path {
            self.favorites = Favorites::load(&Favorites::beside(path));
            if self.shop.is_none() {
                self.shop = Some(Workshop::open(&path.with_file_name("atelier")));
            }
        }
    }

    /// Loads the scene's textures into `ctx`, at the scale of its display
    /// ([`texture_scale_for`]), and its font.
    pub fn load_textures(&mut self, ctx: &egui::Context) {
        install_fonts(ctx);
        // Only the panel's four steps zoom the window.
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let scale = texture_scale_for(ctx.pixels_per_point());
        self.assets = Some(Assets::load(scale, ctx));
    }

    /// Drops the textures (the window closed; its context goes with it).
    /// The next window's size is checked again.
    pub fn release_textures(&mut self) {
        self.assets = None;
        self.size_check = SizeCheck::Compare;
    }

    /// Asks the window, once, for 1200 × 870 points when [`SizeCheck`] says
    /// so, which egui-baseview turns into its size at the zoom and asks of
    /// the host.
    fn check_size(&mut self, ctx: &egui::Context) {
        let want = vec2(WINDOW_SIZE.0 as f32, WINDOW_SIZE.1 as f32);
        let ask = match std::mem::replace(&mut self.size_check, SizeCheck::Done) {
            SizeCheck::Compare => (ctx.content_rect().size() - want).abs().max_elem() > 0.5,
            SizeCheck::Ask => true,
            SizeCheck::Done => false,
        };
        if ask {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(want));
        }
    }

    /// The scale of the loaded textures, `None` when none are.
    pub fn texture_scale(&self) -> Option<u8> {
        self.assets.as_ref().map(Assets::scale)
    }

    /// One frame of the whole window. Loads the textures if they are
    /// missing or no longer match the display's scale.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if self.texture_scale() != Some(texture_scale_for(ctx.pixels_per_point())) {
            self.load_textures(&ctx);
        }
        // A long pause (hidden window) must not fling the needles.
        let (now, dt) = ctx.input(|i| (i.time, i.unstable_dt.min(0.1)));
        // A new window's clock starts again at 0.
        if now < self.last_time {
            self.forget_the_note();
        }
        self.last_time = now;
        self.check_size(&ctx);
        self.step_meters(dt);
        self.keys(&ctx);
        self.step_tuner(now, dt);
        self.vfd = if self.tuner.pitch_shown(now) {
            Cow::Owned(vfd_a4(a4_whole_hz(self.settings.a4_hz)))
        } else {
            Cow::Owned(self.presets.name())
        };
        let window = ctx.content_rect();
        let painter = ui.painter().with_clip_rect(window);
        painter.rect_filled(window, 0.0, BG_000);
        self.step_catalog(Instant::now());
        self.step_atelier(now);
        self.step_drag(&ctx, &self.shown_board());
        self.hear();
        let shown = self.shown_board();
        let saved = self.board.read().clone();
        let (floor, line) = (Floor::new(&shown), Line::new(&shown));
        let mut browser = self.browser.take();
        let mut atelier = std::mem::take(&mut self.atelier);
        let (account, seen) = match (self.at_work, &atelier.link) {
            (true, link) => (self.account(), link.as_ref().map(|b| b.seen())),
            _ => Default::default(),
        };
        let shop = self.shop.as_ref().filter(|_| self.at_work);
        let market = shop.map(|s| s.market()).unwrap_or_default();
        let sent_as = shop.map(|_| self.sent_as()).unwrap_or_default();
        let mut painted = views::Painted::default();
        let audio = self.audio.as_ref().map(|desk| desk.state());
        let card = audio.as_ref();
        let card = card.map(|a| (a.button(self.lang()), a.needs_the_player()));
        if let Some(assets) = &self.assets {
            let scene = self.scene(ui, &painter, assets, &shown, window.min);
            let (lights, lang) = (self.tuner_lights(), self.lang());
            let held = self.drag.map(|d| d.pedal);
            let look = views::floor::Look {
                floor: &floor,
                held,
                lights,
                lang,
                audio: card.as_ref().map(|(label, alert)| (&**label, *alert)),
            };
            let browsing = browser::Look {
                line: &line,
                saved: &saved,
                held,
                favorites: &self.favorites,
                lights,
                lang,
            };
            let meters = Meters {
                vu_in: self.vu_in.pos(),
                vu_out: self.vu_out.pos(),
            };
            let mine: Vec<&Entry> = self.catalog.iter().filter(|e| e.guest.is_some()).collect();
            let working = views::atelier::Look {
                mine: &mine,
                saved: &saved,
                account: &account,
                market: &market,
                sent_as: &sent_as,
                seen: seen.as_ref(),
                now,
                lang,
            };
            let page = match &mut browser {
                _ if self.at_work => Page::Atelier(&mut atelier, &working),
                Some(browser) => Page::Browser(browser, &browsing),
                None => Page::Floor,
            };
            painted = views::paint(&scene, meters, &self.vfd, &look, page);
        }
        self.browser = browser;
        self.atelier = atelier;
        let zoom = self.browser.as_ref().map_or(floor.zoom, |_| line.zoom);
        self.paint_held(ui, &shown, zoom);
        if let Some(action) = painted.browser {
            self.browser_action(action);
        }
        if let Some(action) = painted.atelier {
            self.atelier_action(action);
        }
        if let Some(pedal) = painted.floor.grab {
            self.grab(pedal);
        }
        if painted.floor.browse {
            self.open_browser();
        }
        if painted.floor.audio {
            self.audio_open = true;
        }
        if painted.floor.workshop {
            self.open_atelier(None);
        }
        // With the panel open, the cog lies under the panel's layer, where
        // a click closes the panel.
        if painted.bar.cog {
            self.open_settings();
        }
        if painted.bar.preset != 0 {
            self.presets
                .go(painted.bar.preset, &self.bridge, &self.board);
        }
        if let Some(output) = painted.floor.jack {
            self.set_tuner_output(output);
        }

        if let (true, Some(audio)) = (self.audio_open, audio) {
            let (mut list, peak) = (self.audio_list.take(), self.levels.in_peak);
            let action = self.over_scene(&ctx, "sound card", |scene| {
                views::audio::show(scene, &mut list, &audio, peak, self.lang())
            });
            self.audio_list = list;
            match action.flatten() {
                Some(views::audio::Action::Close) => self.close_audio(),
                Some(views::audio::Action::Ask(ask)) => {
                    if let Some(desk) = &self.audio {
                        desk.ask(ask);
                    }
                }
                None => {}
            }
        }

        // The tuner, open in full over the scene, on a layer of its own so
        // that the scene below takes no click.
        let open = self.shared.tuner_open.load(Ordering::Relaxed);
        if open {
            let look = Look {
                lights: self.tuner.lights(true),
                output: self.settings.tuner_output,
                bright: self.tuner.bright(),
            };
            let shown = self
                .over_scene(&ctx, views::tuner::OBJECT, |scene| {
                    views::tuner::show(scene, &look)
                })
                .unwrap_or_default();
            self.meter_button(shown.meter, now);
            if let Some(click) = shown.click {
                self.tuner_click(click, now);
            }
        }
        // Opening the panel closes the tuner: a tuner open with the panel
        // was opened after it, and closes it.
        if open {
            self.panel_open = false;
        }
        if self.panel_open {
            let panel = Panel {
                lang: self.lang(),
                settings: &self.settings,
                scale: self.scale,
                in_peak: self.levels.in_peak,
                error: self.save_error.as_ref(),
            };
            let action = self.over_scene(&ctx, views::settings::OBJECT, |scene| {
                views::settings::show(scene, &panel)
            });
            if let Some(action) = action.flatten() {
                self.settings_action(action);
            }
        }
        ctx.request_repaint_after(REPAINT_EVERY);
    }
}

impl Drop for BorealUi {
    fn drop(&mut self) {
        self.bridge.end_open();
    }
}

/// Whether `change` changes anything in `s`.
fn changes(change: Change, mut s: UserSettings) -> bool {
    let before = s;
    change.apply(&mut s);
    s != before
}

/// A VU needle at rest on its lower stop.
fn resting_vu() -> Needle {
    let mut needle = Needle::vu();
    needle.jump(VU_STOPS.0);
    needle
}

/// The [`BorealUi`], shared between the open window, which draws it, and
/// the editor, which cleans up after the window ([`CloseOnDrop`]) or when
/// the host hides it: it is made when the window first opens and kept when
/// it closes, so the interface state outlives the window.
#[derive(Clone)]
pub(crate) struct Interface(Arc<Slot>);

struct Slot {
    shared: Arc<Shared>,
    ui: Mutex<Option<BorealUi>>,
    /// The window closed, or was hidden, and is still to be cleaned up
    /// after: at once, or by the frame it is in when that ends.
    to_clean: AtomicBool,
    /// The host hid the window, which may go on asking for frames.
    hidden: AtomicBool,
    /// It shows it again: the next frame is as a new window's first.
    shown_again: AtomicBool,
}

impl Interface {
    fn new(shared: Arc<Shared>) -> Self {
        Self(Arc::new(Slot {
            shared,
            ui: Mutex::new(None),
            to_clean: AtomicBool::new(false),
            hidden: AtomicBool::new(false),
            shown_again: AtomicBool::new(false),
        }))
    }

    /// A frame that panicked leaves the interface usable.
    pub(crate) fn lock(&self) -> MutexGuard<'_, Option<BorealUi>> {
        self.0.ui.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The window closed. The tuner mutes the output: it closes first, and
    /// even if no window was ever drawn. The rest needs the interface,
    /// which no frame holds any more, unless the host closed the window
    /// from within one (on Windows and macOS both run on its main thread),
    /// or hid it during one (on Linux the window has its own thread):
    /// waiting for it might then never end, and it is left to that frame.
    fn close(&self) {
        self.0.shared.tuner_open.store(false, Ordering::Relaxed);
        self.0.to_clean.store(true, Ordering::SeqCst);
        self.clean_up();
    }

    /// The host hid the window without closing it: as closed, until it
    /// shows it again.
    pub(crate) fn hide(&self) {
        self.0.hidden.store(true, Ordering::SeqCst);
        self.close();
    }

    /// The host shows the window, for the first time or again.
    pub(crate) fn show(&self) {
        if self.0.hidden.swap(false, Ordering::SeqCst) {
            self.0.shown_again.store(true, Ordering::SeqCst);
        }
    }

    /// Cleans up after the window if that is still to do, unless a frame
    /// holds the interface. Every frame does it too, once it has let go:
    /// between it and [`Interface::close`], one sees the other (the fence).
    fn clean_up(&self) {
        fence(Ordering::SeqCst);
        while self.0.to_clean.load(Ordering::SeqCst) {
            let mut ui = match self.0.ui.try_lock() {
                Ok(ui) => ui,
                Err(TryLockError::Poisoned(e)) => e.into_inner(),
                Err(TryLockError::WouldBlock) => return,
            };
            if self.0.to_clean.swap(false, Ordering::SeqCst)
                && let Some(boreal) = &mut *ui
            {
                boreal.editor_closed();
            }
        }
    }

    /// One frame of the window. Hidden, it has nothing to draw, and what it
    /// does must not come back: the tuner's mute, or a knob still held.
    /// Whether it is hidden is read with the interface held: a
    /// [`hide`](Self::hide) before that is seen, and one after it leaves the
    /// clean-up to this frame, or does it once this frame has let go.
    fn frame(&self, ui: &mut egui::Ui) {
        let mut slot = self.lock();
        if !self.0.hidden.load(Ordering::SeqCst)
            && let Some(boreal) = &mut *slot
        {
            if self.0.shown_again.swap(false, Ordering::SeqCst) {
                // The mouse may have let go of a control meanwhile, which
                // would wait for it.
                ui.ctx().stop_dragging();
                ui.ctx().data_mut(|d| d.clear());
                boreal.editor_opened();
            }
            boreal.ui(ui);
            apply_pending_scale(ui.ctx(), boreal);
        }
        drop(slot);
        self.clean_up();
    }
}

/// Cleans up after a window when it is dropped: it goes with the window,
/// and after it.
///
/// nice-plug-egui 0.6.0 declares [`NiceEguiApp::editor_closed`] but never
/// calls it; what its wrappers do when the host closes the editor, in VST3
/// and in CLAP, is drop what [`Editor::spawn`] returned.
///
/// [`Editor::spawn`]: nice_plug_core::editor::Editor::spawn
pub(crate) struct CloseOnDrop(pub(crate) Interface);

impl Drop for CloseOnDrop {
    fn drop(&mut self) {
        self.0.close();
    }
}

/// The nice-plug-egui side: draws the [`BorealUi`], and gives it a new
/// [`NiceBridge`] each time the window opens.
pub struct BorealApp {
    params: Arc<dyn Params>,
    shared: Arc<Shared>,
    settings: UserSettings,
    settings_path: Option<PathBuf>,
    scale: UiScale,
    pub(crate) interface: Interface,
    /// The display's scale (native pixels per point) of the last frame;
    /// NaN before the first. The editor reads it for its size.
    pub(crate) display_scale: Arc<AtomicF32>,
    /// On Linux, the thread of the window that opened last, for the editor
    /// to take as soon as it is open.
    pub(crate) window_thread: Arc<Mutex<Option<WindowThread>>>,
    board: Arc<SharedBoard>,
    presets: Presets,
    audio: Option<Arc<dyn AudioDesk>>,
}

impl BorealApp {
    /// `settings_path`: see [`BorealUi`]'s.
    pub fn new(
        params: Arc<dyn Params>,
        shared: Arc<Shared>,
        settings: UserSettings,
        settings_path: Option<PathBuf>,
    ) -> Self {
        Self {
            params,
            interface: Interface::new(shared.clone()),
            shared,
            settings,
            settings_path,
            scale: settings.ui_scale.unwrap_or_default(),
            display_scale: Arc::new(AtomicF32::new(f32::NAN)),
            window_thread: Arc::default(),
            board: Arc::default(),
            presets: Presets::default(),
            audio: None,
        }
    }

    /// See [`BorealUi::with_audio`].
    pub fn with_audio(mut self, desk: Arc<dyn AudioDesk>) -> Self {
        self.audio = Some(desk);
        self
    }

    /// See [`BorealUi::with_board`].
    pub fn with_board(mut self, board: Arc<SharedBoard>) -> Self {
        self.board = board;
        self
    }

    /// See [`BorealUi::with_presets`].
    pub fn with_presets(mut self, presets: Presets) -> Self {
        self.presets = presets;
        self
    }

    /// Settles the window scale, as the window opens for the first time:
    /// the one the settings file holds by now, or else the one for the
    /// screen, which is not saved.
    pub(crate) fn choose_scale(&mut self) -> UiScale {
        if let Some(path) = &self.settings_path {
            self.settings = self.settings.reload_from(path);
        }
        let chosen = self.settings.ui_scale;
        self.scale = chosen.unwrap_or_else(|| UiScale::for_screen(work_area()));
        self.scale
    }
}

impl NiceEguiApp for BorealApp {
    fn build(
        &mut self,
        egui_ctx: egui::Context,
        nice_gui_ctx: GuiContext,
        _frame: &mut Frame,
    ) -> Result<(), HandlerError> {
        // The window builds its app in its own thread, before `spawn` ends.
        *self.window_thread.lock().unwrap_or_else(|e| e.into_inner()) = WindowThread::current();
        let bridge = Box::new(NiceBridge::new(self.params.clone(), nice_gui_ctx));
        let mut slot = self.interface.lock();
        let ui = match &mut *slot {
            Some(ui) => {
                ui.set_bridge(bridge);
                ui
            }
            None => {
                let mut ui = BorealUi::new(bridge, self.shared.clone(), self.settings)
                    .with_board(self.board.clone())
                    .with_presets(self.presets.clone())
                    .with_scale(self.scale);
                ui.settings_path = self.settings_path.clone();
                ui.audio = self.audio.clone();
                slot.insert(ui)
            }
        };
        ui.editor_opened();
        let slot = &self.interface.0;
        for flag in [&slot.to_clean, &slot.hidden, &slot.shown_again] {
            flag.store(false, Ordering::SeqCst);
        }
        // The display's scale may only be known at the first frame, which
        // reloads the textures if it differs.
        ui.load_textures(&egui_ctx);
        Ok(())
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        if let Some(scale) = ui.ctx().native_pixels_per_point() {
            self.display_scale.store(scale);
        }
        self.interface.frame(ui);
    }

    /// Not called by nice-plug-egui 0.6.0: see [`CloseOnDrop`].
    fn editor_closed(&mut self) {
        self.interface.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge::{Call, FakeBridge};
    use crate::settings::{InputChannel, temp_path};

    /// One frame at 1200 × 870 paints the whole window in `bg-000`.
    #[test]
    fn ui_paints_the_background() {
        let mut boreal = BorealUi::new(
            Box::new(FakeBridge::default()),
            Arc::new(Shared::default()),
            UserSettings::default(),
        )
        .with_settings_path(PathBuf::from("unused.toml"));
        assert_eq!(boreal.settings_path(), Some(Path::new("unused.toml")));

        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 870.0));
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let out = ctx.run_ui(input, |ui| boreal.ui(ui));
        let painted = out.shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Rect(r) => r.fill == BG_000 && r.rect.contains_rect(screen),
            _ => false,
        });
        out.drop_without_applying_deltas();
        assert!(painted, "no full-window bg-000 rectangle");
    }

    /// A window that closes during one of its own frames: the sound comes
    /// back at once, without waiting for the frame, and the rest is left to
    /// it. After a frame that panicked, closing still cleans up.
    #[test]
    fn closing_never_waits_for_a_frame() {
        let shared = Arc::new(Shared::default());
        let interface = Interface::new(shared.clone());
        let bridge = FakeBridge::default();
        let boreal = BorealUi::new(
            Box::new(bridge.clone()),
            shared.clone(),
            UserSettings::default(),
        );
        *interface.lock() = Some(boreal);

        let mut frame = interface.lock();
        frame.as_mut().unwrap().open_settings();
        shared.tuner_open.store(true, Ordering::Relaxed);
        drop(CloseOnDrop(interface.clone()));
        assert!(!shared.tuner_open.load(Ordering::Relaxed));
        assert!(frame.as_ref().unwrap().settings_open(), "left to the frame");
        drop(frame);
        assert!(interface.0.to_clean.load(Ordering::Relaxed));
        interface.clean_up(); // as the frame does
        assert!(!interface.lock().as_ref().unwrap().settings_open());
        interface.lock().as_mut().unwrap().open_settings();

        let held = interface.clone();
        let _ = std::thread::spawn(move || {
            let _frame = held.lock();
            panic!("a frame that panics, on purpose");
        })
        .join();
        drop(CloseOnDrop(interface.clone()));
        assert!(!interface.lock().as_ref().unwrap().settings_open());
    }

    /// The host hides the window as a frame starts, before the frame holds
    /// the interface: the frame draws nothing and takes no key, whether the
    /// clean-up is left to it or is already done.
    #[test]
    fn hidden_during_the_frame_stays_muted_off() {
        for cleaned in [false, true] {
            let shared = Arc::new(Shared::default());
            let interface = Interface::new(shared.clone());
            let boreal = BorealUi::new(
                Box::new(FakeBridge::default()),
                shared.clone(),
                UserSettings::default(),
            )
            .with_settings_path(PathBuf::from("unused.toml"));
            *interface.lock() = Some(boreal);

            let mut held = interface.lock();
            let (entering, entered) = std::sync::mpsc::channel();
            let window = interface.clone();
            let frame = std::thread::spawn(move || {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1200.0, 870.0),
                    )),
                    // Opens the tuner, if the frame reads it.
                    events: vec![egui::Event::Key {
                        key: Key::T,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    }],
                    ..Default::default()
                };
                let out = egui::Context::default().run_ui(input, |ui| {
                    entering.send(()).unwrap();
                    window.frame(ui);
                });
                let drawn = out.shapes.len();
                out.drop_without_applying_deltas();
                drawn
            });
            entered.recv().unwrap();
            // Time for it to wait for the interface.
            std::thread::sleep(Duration::from_millis(100));
            interface.hide();
            if cleaned {
                // As when `hide` got the interface just before the frame.
                interface.0.to_clean.store(false, Ordering::SeqCst);
                held.as_mut().unwrap().editor_closed();
            }
            drop(held);

            assert_eq!(frame.join().unwrap(), 0, "drawn, cleaned: {cleaned}");
            assert!(!shared.tuner_open.load(Ordering::Relaxed), "{cleaned}");
            assert!(!interface.0.to_clean.load(Ordering::SeqCst));
            assert!(interface.lock().as_ref().unwrap().texture_scale().is_none());
        }
    }

    /// A settings file that several instances share, and whose saves can be
    /// made to fail while it can still be read.
    struct SharedFile {
        dir: PathBuf,
        path: PathBuf,
    }

    impl SharedFile {
        /// It holds the default settings.
        fn new(name: &str) -> Self {
            let id = std::process::id();
            let dir = std::env::temp_dir().join(format!("boreal-gui-app-{id}-{name}"));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("settings.toml");
            UserSettings::default().save_to(&path).unwrap();
            Self { dir, path }
        }

        fn instance(&self) -> BorealUi {
            BorealUi::new(
                Box::new(FakeBridge::default()),
                Arc::new(Shared::default()),
                self.saved(),
            )
            .with_settings_path(self.path.clone())
        }

        fn saved(&self) -> UserSettings {
            UserSettings::load_from(&self.path)
        }

        /// `boreal` changes a setting while a folder stands where the
        /// temporary file goes.
        fn fail_to_save(&self, boreal: &mut BorealUi, change: Change) {
            let before = self.saved();
            std::fs::create_dir(temp_path(&self.path)).unwrap();
            boreal.change(change, None);
            std::fs::remove_dir(temp_path(&self.path)).unwrap();
            assert!(boreal.save_error.is_some());
            assert_eq!(self.saved(), before);
        }
    }

    impl Drop for SharedFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    /// A save that failed is tried again with the next one, but not over
    /// what another instance saved since: that is newer, and applies here.
    #[test]
    fn failed_save_does_not_undo_a_newer_value() {
        let file = SharedFile::new("newer");
        let (mut a, mut b) = (file.instance(), file.instance());
        file.fail_to_save(&mut a, Change::VuRef(-16.0));
        assert_eq!(a.settings().vu_ref_dbfs, -16.0, "in force meanwhile");
        b.change(Change::VuRef(-12.0), None);
        // Failing once more does not make the newer value the old one.
        file.fail_to_save(&mut a, Change::A4(441.0));
        a.change(Change::TunerMode(4), None);
        let want = UserSettings {
            vu_ref_dbfs: -12.0,
            a4_hz: 441.0,
            tuner_mode: 4,
            ..UserSettings::default()
        };
        assert_eq!(file.saved(), want);
        assert_eq!(*a.settings(), want);
        assert!(a.save_error.is_none() && a.unsaved.is_empty());

        // The player's own next choice is newer still.
        file.fail_to_save(&mut a, Change::VuRef(-11.0));
        b.change(Change::VuRef(-20.0), None);
        a.change(Change::VuRef(-10.0), None);
        assert_eq!(file.saved().vu_ref_dbfs, -10.0);
    }

    #[test]
    fn failed_save_is_retried_when_nothing_changed() {
        let file = SharedFile::new("retried");
        let mut a = file.instance();
        file.fail_to_save(&mut a, Change::VuRef(-16.0));
        a.change(Change::A4(441.0), None);
        let want = UserSettings {
            vu_ref_dbfs: -16.0,
            a4_hz: 441.0,
            ..UserSettings::default()
        };
        assert_eq!(file.saved(), want);
        assert_eq!(*a.settings(), want);
    }

    /// There was no file when the save failed. The one another instance
    /// makes holds every setting, most of them at their defaults: only a
    /// value it chose is newer.
    #[test]
    fn failed_save_without_a_file() {
        for (chosen, want) in [
            (Change::Calibration(-20.0), 441.0),
            (Change::A4(435.0), 435.0),
        ] {
            let file = SharedFile::new("no-file");
            let (mut a, mut b) = (file.instance(), file.instance());
            std::fs::remove_file(&file.path).unwrap();
            file.fail_to_save(&mut a, Change::A4(441.0));
            b.change(chosen, None);
            a.change(Change::VuRef(-16.0), None);
            assert_eq!(file.saved().a4_hz, want, "{chosen:?}");
            assert_eq!(a.settings().a4_hz, want, "{chosen:?}");
        }
    }

    /// The newer value of a setting the audio thread uses reaches it, and
    /// ends what was measured on the input it replaces.
    #[test]
    fn failed_save_newer_input_reaches_the_audio() {
        let file = SharedFile::new("input");
        let (mut a, mut b) = (file.instance(), file.instance());
        a.shared.set_input_channel(InputChannel::Right);
        file.fail_to_save(&mut a, Change::InputChannel(InputChannel::Right));
        b.change(Change::InputChannel(InputChannel::Sum), None);
        a.shared.cal_state.store(CAL_DONE, Ordering::Relaxed);
        a.change(Change::A4(441.0), None);
        assert_eq!(a.settings().input_channel, InputChannel::Sum);
        assert_eq!(a.shared.input_channel(), InputChannel::Sum);
        assert_eq!(a.shared.cal_state.load(Ordering::Relaxed), CAL_IDLE);
    }

    /// A window that opens shows the newer value too, or still the unsaved
    /// one if there is none.
    #[test]
    fn failed_save_when_the_window_opens_again() {
        let file = SharedFile::new("reopened");
        let (mut a, mut b) = (file.instance(), file.instance());
        file.fail_to_save(&mut a, Change::VuRef(-16.0));
        a.editor_opened();
        assert_eq!(a.settings().vu_ref_dbfs, -16.0);
        assert!(a.save_error.is_some());
        b.change(Change::VuRef(-12.0), None);
        a.editor_opened();
        assert_eq!(a.settings().vu_ref_dbfs, -12.0);
        assert!(a.save_error.is_none(), "nothing is left to save");
        a.change(Change::A4(441.0), None);
        assert_eq!(file.saved().vu_ref_dbfs, -12.0);
    }

    /// A step at its bound is no choice: it writes nothing, also when the
    /// file has another value.
    #[test]
    fn a_step_at_its_bound_never_writes() {
        let file = SharedFile::new("bounds");
        let mut a = file.instance();
        (a.settings.a4_hz, a.settings.vu_ref_dbfs) = (446.0, -6.0);
        a.settings_action(Action::StepA4 { up: true });
        a.settings_action(Action::StepVuRef { up: true });
        assert_eq!(file.saved(), UserSettings::default());
    }

    /// The window is hidden with a knob held, and shown again after the
    /// mouse let go elsewhere: the gesture ends once, nothing moves
    /// meanwhile, and the same knob turns again.
    #[test]
    fn hidden_with_a_knob_held() {
        let shared = Arc::new(Shared::default());
        let interface = Interface::new(shared.clone());
        let bridge = FakeBridge::new(&[("out_volume", 0.5, 0.5)]);
        let boreal = BorealUi::new(
            Box::new(bridge.clone()),
            shared.clone(),
            UserSettings::default(),
        )
        .with_settings_path(PathBuf::from("unused.toml"));
        *interface.lock() = Some(boreal);

        let bar = &Manifest::embedded().objects["topbar"];
        let knob = &bar.knobs[0];
        let at = egui::pos2(bar.x + knob.cx, bar.y + knob.cy);
        let ctx = egui::Context::default();
        let time = std::cell::Cell::new(0.0);
        let frame = |events: Vec<egui::Event>| {
            time.set(time.get() + 0.1);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1200.0, 870.0),
                )),
                time: Some(time.get()),
                events,
                ..Default::default()
            };
            ctx.run_ui(input, |ui| interface.frame(ui))
                .drop_without_applying_deltas();
        };
        let moved = |dy: f32| egui::Event::PointerMoved(at + vec2(0.0, dy));
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let drag = || {
            frame(vec![moved(0.0)]);
            frame(vec![moved(0.0)]);
            frame(vec![button(true)]);
            frame(vec![moved(-20.0)]);
            frame(vec![moved(-40.0)]);
        };
        let gestures = || {
            let calls = bridge.calls();
            let n = |f: fn(&Call) -> bool| calls.iter().filter(|c| f(c)).count();
            (
                n(|c| matches!(c, Call::Begin(_))),
                n(|c| matches!(c, Call::Set(..))),
                n(|c| matches!(c, Call::End(_))),
            )
        };

        // The mouse lets go while it is hidden, after, or never.
        for (hidden, shown) in [
            (vec![moved(-60.0), button(false)], vec![]),
            (vec![], vec![moved(-60.0), button(false)]),
            (vec![], vec![]),
        ] {
            bridge.clear_calls();
            drag();
            let (begun, set, ended) = gestures();
            assert!((begun, ended) == (1, 0) && set > 0, "{:?}", bridge.calls());
            interface.hide();
            assert_eq!(gestures(), (1, set, 1));
            shared.tuner_open.store(false, Ordering::Relaxed);
            frame(hidden);
            frame(vec![moved(-80.0)]);
            assert!(interface.lock().as_ref().unwrap().texture_scale().is_none());
            interface.show();
            frame(shown);
            frame(vec![moved(-90.0)]);
            assert_eq!(gestures(), (1, set, 1), "{:?}", bridge.calls());
            frame(vec![button(false)]);
            frame(vec![]);

            bridge.clear_calls();
            drag();
            frame(vec![button(false)]);
            frame(vec![]);
            let (begun, set, ended) = gestures();
            assert!((begun, ended) == (1, 1) && set > 0, "{:?}", bridge.calls());
        }
    }

    /// A steady level moves the needles to its reading, and silence brings
    /// them back; the setting is read once a second.
    #[test]
    fn meters_follow_the_published_levels() {
        let shared = Arc::new(Shared::default());
        let mut boreal = BorealUi::new(
            Box::new(FakeBridge::default()),
            shared.clone(),
            UserSettings::default(),
        );
        shared.in_rms.store(10f32.powf(-18.0 / 20.0));
        for _ in 0..120 {
            boreal.step_meters(1.0 / 60.0);
        }
        assert!(
            (boreal.vu_in.pos() - 0.7708).abs() < 1e-3,
            "{}",
            boreal.vu_in.pos()
        );
        // The output heard nothing.
        assert!((boreal.vu_out.pos() - VU_STOPS.0).abs() < 1e-3);
        shared.in_rms.store(0.0);
        for _ in 0..120 {
            boreal.step_meters(1.0 / 60.0);
        }
        assert!((boreal.vu_in.pos() - VU_STOPS.0).abs() < 1e-3);

        // The host stops calling the plugin with the last level high: the
        // same as silence, at once with reduced motion.
        for reduce in [false, true] {
            let now = Instant::now() + Duration::from_secs(60);
            boreal.reduce_motion = (reduce, Some(now));
            for _ in 0..120 {
                shared.publish(512, (0.126, 0.126), 0.2, None);
                boreal.step_meters(1.0 / 60.0);
            }
            assert!(boreal.vu_in.pos() > 0.7 && boreal.vu_out.pos() > 0.7);
            for _ in 0..if reduce { 14 } else { 60 } {
                boreal.step_meters(1.0 / 60.0);
            }
            for vu in [&boreal.vu_in, &boreal.vu_out] {
                assert!((vu.pos() - VU_STOPS.0).abs() < 1e-3, "{reduce} {vu:?}");
            }
        }

        // The cached value is the opposite of what the system reports, so a re-read shows.
        let system = reduce_motion();
        let t0 = Instant::now();
        boreal.reduce_motion = (!system, Some(t0));
        assert_eq!(
            boreal.reduce_motion(t0 + Duration::from_millis(900)),
            !system,
            "still cached at 900 ms"
        );
        // After a second, it is read again.
        assert_eq!(
            boreal.reduce_motion(t0 + Duration::from_millis(1100)),
            system
        );
    }

    /// Hidden by the host and shown again within the second, on the same
    /// clock: the note of before does not come back.
    #[test]
    fn hidden_then_shown_the_tuner_has_forgotten() {
        let shared = Arc::new(Shared::default());
        let interface = Interface::new(shared.clone());
        let boreal = BorealUi::new(
            Box::new(FakeBridge::default()),
            shared.clone(),
            UserSettings::default(),
        )
        .with_settings_path(PathBuf::from("unused.toml"));
        *interface.lock() = Some(boreal);
        let ctx = egui::Context::default();
        let time = std::cell::Cell::new(0.0);
        let glyph = |hz: f32| {
            shared.tuner_hz.store(hz);
            time.set(time.get() + 1.0 / 60.0);
            let input = egui::RawInput {
                time: Some(time.get()),
                ..Default::default()
            };
            ctx.run_ui(input, |ui| interface.frame(ui))
                .drop_without_applying_deltas();
            let ui = interface.lock();
            ui.as_ref().unwrap().tuner_lights().glyph
        };
        let seen: Vec<_> = (0..30).map(|_| glyph(73.416)).collect();
        assert_eq!(seen.last(), Some(&Some('D')));
        assert_eq!(glyph(0.0), Some('D'), "held");
        interface.hide();
        interface.show();
        for frame in 0..60 {
            assert_eq!(glyph(0.0), None, "frame {frame}");
        }
    }
}
