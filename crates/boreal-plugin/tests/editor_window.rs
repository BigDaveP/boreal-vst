//! The plugin's own editor, opened and closed as nice-plug's wrappers do
//! it: `spawn`, `show`, and what `spawn` returned is dropped. What was open
//! in the window must not outlive it, the TN-1 above all, which mutes the
//! output; and the window follows the window scale.
//!
//! On Linux the window is a real one, on `DISPLAY` or on an Xvfb of its
//! own. On Windows it waits for its parent, as with CLAP, and is closed
//! before it gets one: it never draws. baseview wants the main thread on
//! macOS, which tests do not run on.
#![cfg(not(target_os = "macos"))]
// Only Linux draws.
#![cfg_attr(not(target_os = "linux"), allow(dead_code, unused_imports))]

use boreal_gui::shared::{CAL_IDLE, CAL_MEASURING};
use boreal_gui::{BorealUi, Shared, UiScale, UserSettings, create_editor};
use boreal_plugin::{Boreal, BorealParams};
use nice_plug::context::gui::{GuiContext, GuiContextInner};
use nice_plug::prelude::*;
use nice_plug_core::editor::dpi::{NativeSize, Size};
use nice_plug_core::editor::{
    Editor, EditorHandle, HostCallbacks, HostMainThreadCaller, HostMethods, SpawnedEditor,
};
use std::error::Error;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The editor type nice-plug opens, whatever `create_editor` returns.
type TheEditor = <Boreal as Plugin>::Editor;
type Open = SpawnedEditor<<TheEditor as Editor>::Handle>;

/// A host: logs the gestures, and the sizes the window asks for.
#[derive(Default)]
struct Host {
    gestures: Mutex<Vec<String>>,
    asked: Mutex<Vec<(u32, u32)>>,
    /// The widest window it gives room to, if it has a limit.
    widest: Mutex<Option<u32>>,
    /// On Linux, the thread of each window that ended, by its place in
    /// /proc, which goes with the thread.
    threads: Mutex<Vec<PathBuf>>,
}

impl Host {
    fn log(&self, what: &str, param: ParamPtr) {
        // SAFETY: the test's parameters outlive the editor.
        let name = unsafe { param.name() }.to_owned();
        self.gestures.lock().unwrap().push(format!("{what} {name}"));
    }
}

impl GuiContextInner for Host {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Clap
    }
    unsafe fn raw_begin_set_parameter(&self, param: ParamPtr) {
        self.log("begin", param);
    }
    unsafe fn raw_set_parameter_normalized(&self, param: ParamPtr, _: f32) {
        self.log("set", param);
    }
    unsafe fn raw_end_set_parameter(&self, param: ParamPtr) {
        self.log("end", param);
    }
    fn get_state(&self) -> PluginState {
        unimplemented!()
    }
    fn set_state(&self, _: PluginState) {}
    fn request_restart(&self) {}
}

struct Callbacks(Arc<Host>);

impl HostCallbacks for Callbacks {
    fn request_resize(&mut self, size: Size, scale: f64) -> Result<(), Box<dyn Error>> {
        let size = size.to_physical::<u32>(scale);
        self.0.asked.lock().unwrap().push((size.width, size.height));
        match *self.0.widest.lock().unwrap() {
            Some(widest) if size.width > widest => Err("no room".into()),
            _ => Ok(()),
        }
    }
    fn destroyed(&mut self) {}
}

/// The test calls the main thread's callback itself, all the time.
struct MainThread(Arc<Host>);

impl HostMainThreadCaller for MainThread {
    fn call_main_thread(&mut self) {}
}

/// On Linux the window's thread owns this, and drops it as it ends.
impl Drop for MainThread {
    fn drop(&mut self) {
        if let Ok(thread) = std::fs::read_link("/proc/thread-self") {
            let thread = PathBuf::from("/proc").join(thread);
            self.0.threads.lock().unwrap().push(thread);
        }
    }
}

struct Rig {
    editor: TheEditor,
    shared: Arc<Shared>,
    host: Arc<Host>,
}

impl Rig {
    /// Without a settings file.
    fn new() -> Self {
        Self::on(None)
    }

    fn on(settings: Option<PathBuf>) -> Self {
        let shared = Arc::new(Shared::default());
        let params = Arc::new(BorealParams::default());
        Self {
            editor: create_editor(
                params.clone(),
                params.board.clone(),
                shared.clone(),
                UserSettings::default(),
                settings,
                boreal_plugin::presets::all(&params),
            )
            .unwrap(),
            shared,
            host: Arc::new(Host::default()),
        }
    }

    /// As the CLAP wrapper: without a parent, which comes later.
    fn open(&self) -> Open {
        let host = HostMethods {
            callbacks: Box::new(Callbacks(self.host.clone())),
            main_thread_caller: Box::new(MainThread(self.host.clone())),
        };
        let context = GuiContext::new(self.host.clone());
        self.editor
            .spawn(None, true, None, context, Some(host))
            .unwrap()
    }

    fn muted(&self) -> bool {
        self.shared.tuner_open.load(Ordering::Relaxed)
    }

    fn mute(&self) {
        self.shared.tuner_open.store(true, Ordering::Relaxed);
    }

    fn ui<R>(&self, f: impl FnOnce(&mut BorealUi) -> R) -> R {
        self.editor.with_ui(f).expect("the window never opened")
    }

    /// The host's main loop, until `done`.
    fn wait(&self, open: &Open, what: &str, done: impl Fn() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < Duration::from_secs(20), "{what}");
            open.handle.host_main_thread_callback(&open.window);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Waits for a frame of the window: the tuner, opened with the panel
    /// open, closes it there.
    fn wait_for_a_frame(&self, open: &Open) {
        self.ui(BorealUi::open_settings);
        self.mute();
        self.wait(open, "no frame", || !self.ui(|ui| ui.settings_open()));
        self.shared.tuner_open.store(false, Ordering::Relaxed);
    }
}

/// The window is closed before it ever draws.
#[test]
fn closed_before_its_first_frame() {
    let Some(_display) = display() else { return };
    let rig = Rig::new();
    for _ in 0..5 {
        let open = rig.open();
        rig.mute();
        drop(open);
        assert!(!rig.muted());
    }
}

/// CLAP hosts create the window, give it a parent and show it in separate
/// calls, and may take their time in between.
#[cfg(target_os = "linux")]
const A_SLOW_HOST: Duration = Duration::from_millis(200);

/// A window shown long after it was created draws all the same.
#[cfg(target_os = "linux")]
#[test]
fn a_window_shown_late_draws() {
    let Some(_display) = display() else { return };
    let rig = Rig::new();
    let open = rig.open();
    std::thread::sleep(A_SLOW_HOST);
    open.handle.show(&open.window).unwrap();
    rig.wait_for_a_frame(&open);
}

/// So does a later one, where a parameter changed before it was shown.
#[cfg(target_os = "linux")]
#[test]
fn a_later_window_shown_late_draws() {
    let Some(_display) = display() else { return };
    let rig = Rig::new();
    let open = rig.open();
    open.handle.show(&open.window).unwrap();
    rig.wait_for_a_frame(&open);
    drop(open);

    let open = rig.open();
    open.handle.param_value_changed("ember_drive", 0.5);
    std::thread::sleep(A_SLOW_HOST);
    open.handle.show(&open.window).unwrap();
    rig.wait_for_a_frame(&open);
}

/// Everything the window had open is closed with it, once, and the next
/// window starts clean.
#[cfg(target_os = "linux")]
#[test]
fn nothing_outlives_the_window() {
    let Some(_display) = display() else { return };
    let rig = Rig::new();
    let shared = &rig.shared;

    for round in 0..3 {
        // The TN-1 open, a knob held.
        let open = rig.open();
        open.handle.show(&open.window).unwrap();
        rig.wait_for_a_frame(&open);
        rig.mute();
        rig.ui(|ui| ui.bridge().begin("ember_drive"));
        rig.host.gestures.lock().unwrap().clear();
        drop(open);
        assert!(!rig.muted(), "round {round}");
        assert_eq!(*rig.host.gestures.lock().unwrap(), ["end EMBER Drive"]);
        assert_eq!(rig.ui(|ui| ui.texture_scale()), None);

        // The settings panel open, measuring.
        let open = rig.open();
        assert!(!rig.muted());
        assert!(!rig.ui(|ui| ui.settings_open()));
        open.handle.show(&open.window).unwrap();
        rig.wait_for_a_frame(&open);
        rig.ui(BorealUi::open_settings);
        shared.request_measure();
        if round > 0 {
            shared.cal_request.store(false, Ordering::Relaxed);
            shared.cal_state.store(CAL_MEASURING, Ordering::Release);
        }
        drop(open);
        assert!(!rig.ui(|ui| ui.settings_open()));
        assert!(!shared.cal_request.load(Ordering::Relaxed));
        assert_eq!(shared.cal_state.load(Ordering::Relaxed), CAL_IDLE);
        assert_eq!(rig.ui(|ui| ui.texture_scale()), None);
    }
}

/// Once the window is closed, its thread is gone too: the host may unload
/// the plugin, or end, at once.
#[cfg(target_os = "linux")]
#[test]
fn a_closed_window_leaves_no_thread() {
    let Some(_display) = display() else { return };
    let rig = Rig::new();
    let ended = |windows: usize| {
        let threads = rig.host.threads.lock().unwrap();
        threads.len() == windows && threads.iter().all(|thread| !thread.exists())
    };
    let mut left: Vec<usize> = Vec::new();
    for round in 1..=20 {
        let open = rig.open();
        open.handle.show(&open.window).unwrap();
        rig.wait_for_a_frame(&open);
        if round % 2 == 0 {
            open.handle.hide(&open.window).unwrap();
        }
        drop(open);
        if !ended(round) {
            left.push(round);
        }
    }
    assert!(left.is_empty(), "a thread was left by windows {left:?}");

    // Two windows of one editor, closed in the order they opened, then in
    // the other: each waits for its own thread, and not for the other's,
    // which would take seconds.
    let mut closed = 20;
    for last_first in [false, true] {
        let mut windows = [rig.open(), rig.open()];
        if last_first {
            windows.reverse();
        }
        for window in windows {
            let start = Instant::now();
            drop(window);
            closed += 1;
            assert!(ended(closed), "last first: {last_first}");
            assert!(start.elapsed() < Duration::from_secs(3), "{last_first}");
        }
    }
}

/// A CLAP host may hide the window and show it again instead of destroying
/// it: hidden is as good as closed, and shown is as good as opened.
#[cfg(target_os = "linux")]
#[test]
fn a_hidden_window_is_as_good_as_closed() {
    let Some(_display) = display() else { return };
    let dir = std::env::temp_dir().join(format!("boreal-hidden-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("settings.toml");
    let rig = Rig::on(Some(path.clone()));
    let shared = &rig.shared;
    let open = rig.open();
    open.handle.show(&open.window).unwrap();
    for cal_dbfs in [-20.0, -21.0, -22.0] {
        rig.wait_for_a_frame(&open);
        // The TN-1 open, a knob held, a measure running.
        rig.mute();
        rig.ui(|ui| ui.bridge().begin("ember_drive"));
        shared.request_measure();
        rig.host.gestures.lock().unwrap().clear();
        open.handle.hide(&open.window).unwrap();
        assert!(!rig.muted(), "still muted");
        let ended = || *rig.host.gestures.lock().unwrap() == ["end EMBER Drive"];
        rig.wait(&open, "the gesture goes on", ended);
        assert!(!shared.cal_request.load(Ordering::Relaxed));
        assert_eq!(shared.cal_state.load(Ordering::Relaxed), CAL_IDLE);

        // Shown again: it draws, and has read the settings.
        let settings = UserSettings {
            cal_dbfs,
            ..UserSettings::default()
        };
        settings.save_to(&path).unwrap();
        open.handle.show(&open.window).unwrap();
        rig.wait(&open, "the settings", || shared.cal_dbfs.load() == cal_dbfs);
    }
    drop(open);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Two instances on one settings file: the window that opens takes in what
/// was saved since the plugin was created, the calibration above all.
#[cfg(target_os = "linux")]
#[test]
fn a_window_that_opens_reads_the_settings_again() {
    let Some(_display) = display() else { return };
    let dir = std::env::temp_dir().join(format!("boreal-window-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("settings.toml");
    let (one, two) = (Rig::on(Some(path.clone())), Rig::on(Some(path.clone())));
    for cal_dbfs in [-20.0, -25.0] {
        let settings = UserSettings {
            cal_dbfs,
            ..UserSettings::default()
        };
        settings.save_to(&path).unwrap();
        for rig in [&one, &two] {
            let open = rig.open();
            open.handle.show(&open.window).unwrap();
            rig.wait_for_a_frame(&open);
            assert_eq!(rig.shared.cal_dbfs.load(), cal_dbfs);
            assert_eq!(rig.ui(|ui| ui.settings().cal_dbfs), cal_dbfs);
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The window takes the size of each scale while it is open, to the pixel,
/// and asks the host for it. The host still cannot resize it itself.
#[cfg(target_os = "linux")]
#[test]
fn the_open_window_follows_the_scale() {
    let Some(_display) = display() else { return };
    let rig = Rig::new();
    let elsewhere = NativeSize::new(1000, 1000);
    let open = rig.open();
    open.handle.show(&open.window).unwrap();
    // The size a host that wants another one is sent back to: the window's.
    let size = || {
        let size = open.handle.adjust_size(elsewhere, &open.window).unwrap();
        (size.width, size.height)
    };
    assert_eq!(size(), (1200, 870));
    for (scale, want) in [
        (UiScale::P125, (1500, 1088)),
        (UiScale::P75, (900, 653)),
        (UiScale::P100, (1200, 870)),
        (UiScale::P150, (1800, 1305)),
        (UiScale::P125, (1500, 1088)),
        (UiScale::P100, (1200, 870)),
    ] {
        rig.ui(|ui| ui.request_scale(scale));
        let asked = || rig.host.asked.lock().unwrap().last().copied();
        rig.wait(&open, &format!("{scale:?}"), || {
            size() == want && asked() == Some(want)
        });
        let hint = rig.editor.resize_hint();
        assert!(!hint.can_resize, "the host may not offer to resize it");
        // The size the host makes room for when the window opens next.
        assert_eq!(rig.editor.size(), NativeSize::new(want.0, want.1));
    }
    drop(open);

    // The window opens next at that size too, and stays there.
    rig.host.asked.lock().unwrap().clear();
    let open = rig.open();
    open.handle.show(&open.window).unwrap();
    rig.wait_for_a_frame(&open);
    open.handle.host_main_thread_callback(&open.window);
    assert_eq!(*rig.host.asked.lock().unwrap(), []);
}

/// A host that refuses a larger window: 100 % after it is 1200 × 870 again,
/// and stays that.
#[cfg(target_os = "linux")]
#[test]
fn back_to_100_after_a_refused_size() {
    let Some(_display) = display() else { return };
    let rig = Rig::new();
    *rig.host.widest.lock().unwrap() = Some(1300);
    let open = rig.open();
    open.handle.show(&open.window).unwrap();
    rig.wait_for_a_frame(&open);
    let size = || {
        let size = open.window.size();
        (size.width, size.height)
    };
    let frames = |n: usize| (0..n).for_each(|_| rig.wait_for_a_frame(&open));
    for scale in [UiScale::P150, UiScale::P125] {
        rig.host.asked.lock().unwrap().clear();
        rig.ui(|ui| ui.request_scale(scale));
        let refused = || !rig.host.asked.lock().unwrap().is_empty() && size() == (1200, 870);
        rig.wait(&open, "refused", refused);
        frames(3);
        assert_eq!(size(), (1200, 870));
        rig.ui(|ui| ui.request_scale(UiScale::P100));
        frames(10);
        assert_eq!(size(), (1200, 870), "after {scale:?}");
        assert_eq!(rig.editor.size(), NativeSize::new(1200, 870));
    }
    // A size it has room for still works.
    rig.ui(|ui| ui.request_scale(UiScale::P75));
    rig.wait(&open, "75 %", || size() == (900, 653));
    rig.ui(|ui| ui.request_scale(UiScale::P100));
    rig.wait(&open, "100 %", || size() == (1200, 870));
}

#[cfg(not(target_os = "linux"))]
fn display() -> Option<()> {
    Some(())
}

/// `DISPLAY`, or an Xvfb for this process. Without either the window tests
/// do not run, except on CI, where that is an error.
#[cfg(target_os = "linux")]
fn display() -> Option<()> {
    use std::io::{BufRead, BufReader};
    use std::process::{Child, Command, Stdio};
    use std::sync::OnceLock;

    // Until this process ends, and its end of the pipe with it: GL keeps a
    // connection of its own, and Xlib ends the process if the server goes.
    const XVFB: &str = "command -v Xvfb >&2 || exit
        Xvfb -displayfd 1 -noreset -screen 0 1920x1440x24 &
        read -r _; kill $!";
    static SERVER: OnceLock<Option<Child>> = OnceLock::new();
    let given = std::env::var_os("DISPLAY").is_some_and(|d| !d.is_empty());
    if SERVER.get().is_none() && given {
        return Some(());
    }
    let server = SERVER.get_or_init(|| {
        let mut shell = Command::new("sh")
            .args(["-c", XVFB])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut number = String::new();
        let mut stdout = BufReader::new(shell.stdout.take().unwrap());
        stdout.read_line(&mut number).unwrap();
        let number = number.trim();
        if number.is_empty() {
            // `wait` closes the pipe, which ends the shell.
            let _ = shell.wait();
            return None;
        }
        // SAFETY: every test of this process waits here for the display
        // before it opens a window: no other thread reads the environment.
        unsafe { std::env::set_var("DISPLAY", format!(":{number}")) };
        Some(shell)
    });
    if server.is_none() {
        assert!(std::env::var_os("CI").is_none(), "no display, no Xvfb");
        eprintln!("SKIPPED: no display and no Xvfb");
    }
    server.as_ref().map(|_| ())
}
