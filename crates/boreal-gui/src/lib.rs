//! Boréal's editor (egui through nice-plug-egui), its global settings, and
//! the state it shares with the audio thread.

pub mod app;
pub mod art;
pub mod assets;
pub mod atelier;
pub mod audio;
pub mod ballistics;
pub mod board;
pub mod bridge;
pub mod catalog;
pub mod favorites;
pub mod i18n;
pub mod layout;
pub mod live;
pub mod motion;
pub mod presets;
pub mod settings;
pub mod shared;
pub mod tuner_logic;
pub mod vfd;
pub mod views;
pub mod widgets;

pub use app::{BorealApp, BorealUi, ScaleRequest};
pub use board::{Board, SharedBoard};
pub use bridge::{Bridge, NiceBridge};
pub use i18n::{Lang, Text, tr};
pub use presets::{Preset, Presets};
pub use settings::{UiScale, UserSettings};
pub use shared::{AtomicF32, Shared};

use app::{CloseOnDrop, Interface};
use nice_plug_core::context::gui::GuiContext;
use nice_plug_core::editor::dpi::{LogicalSize, NativeSize, Size};
use nice_plug_core::editor::{
    Editor, EditorHandle, HostMethods, Modifiers, ParentWindowHandle, ResizeHint, SpawnedEditor,
    VirtualKeyCode,
};
use nice_plug_core::params::Params;
use nice_plug_core::plugin::TrackInfo;
use nice_plug_egui::{
    EguiEditor, EguiEditorHandle, EguiEditorState, EguiNiceSettings, RepaintNotifier, baseview,
};
use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Window size at 100 %, logical pixels (spec §6.4).
pub const WINDOW_SIZE: (f64, f64) = (1200.0, 870.0);

/// The plugin's editor: nice-plug-egui's, which it hands everything to but
/// its size, whether the host may resize it, and what happens when the
/// window closes ([`BorealWindow`]).
///
/// nice-plug-egui 0.6.0 reports the window's size without its zoom (the
/// window scale) before the window first opens, and in logical pixels on
/// macOS, without it at all times. The host would then make room for a
/// 1200 × 870 window at 125 %. This editor reports 1200 × 870 zoomed, at
/// the display's scale as the last window saw it (1 before the first).
pub struct BorealEditor {
    /// The app, until the host first opens the window or asks its size:
    /// only then is its scale settled, and with it `inner`.
    app: Mutex<Option<BorealApp>>,
    inner: OnceLock<Option<Inner>>,
    display_scale: Arc<AtomicF32>,
    window_thread: Arc<Mutex<Option<WindowThread>>>,
    interface: Interface,
}

struct Inner {
    editor: EguiEditor<BorealApp>,
    state: Arc<EguiEditorState>,
}

impl BorealEditor {
    /// For the application: the window also chooses the sound card. Before
    /// the window first opens.
    pub fn with_audio(self, desk: Arc<dyn audio::AudioDesk>) -> Self {
        let mut slot = self.app.lock().unwrap_or_else(|e| e.into_inner());
        *slot = slot.take().map(|app| app.with_audio(desk));
        drop(slot);
        self
    }

    fn inner(&self) -> Option<&Inner> {
        let inner = self.inner.get_or_init(|| {
            let mut app = self.app.lock().unwrap_or_else(|e| e.into_inner()).take()?;
            let state = EguiEditorState::from_size(
                LogicalSize::new(WINDOW_SIZE.0, WINDOW_SIZE.1),
                app.choose_scale().factor(),
            );
            let settings = EguiNiceSettings::new()
                .with_tile("Boréal")
                .with_resize_hint(window_resize_hint());
            let editor = nice_plug_egui::create_egui_editor(
                state.clone(),
                RepaintNotifier::new(),
                no_frame_before_shown(settings),
                app,
            )?;
            Some(Inner { editor, state })
        });
        inner.as_ref()
    }

    /// The interface, for tests; `None` before the window first opens.
    #[doc(hidden)]
    pub fn with_ui<R>(&self, f: impl FnOnce(&mut BorealUi) -> R) -> Option<R> {
        self.interface.lock().as_mut().map(f)
    }
}

/// The open window. Its fields are dropped in order: the window first,
/// which ends its last frame, then on Linux its thread ([`WindowThread`]),
/// then the cleanup, which nothing can undo any more. nice-plug opens no
/// other window before that is done.
pub struct BorealWindow {
    window: baseview::Window,
    thread: Option<WindowThread>,
    _closing: CloseOnDrop,
}

/// nice-plug-egui's handle, on a [`BorealWindow`].
pub struct BorealEditorHandle {
    inner: EguiEditorHandle,
    interface: Interface,
}

impl BorealWindow {
    /// The window's size now, in native pixels.
    pub fn size(&self) -> NativeSize<u32> {
        let size = self.window.size();
        NativeSize::from_logical_or_physical(size.logical, size.physical)
    }
}

impl EditorHandle for BorealEditorHandle {
    type Window = BorealWindow;
    type Error = baseview::Error;

    fn run_until_closed(window: Self::Window) -> Result<(), Self::Error> {
        let BorealWindow {
            window,
            thread,
            _closing,
        } = window;
        let closed = EguiEditorHandle::run_until_closed(window);
        drop(thread);
        closed
    }

    fn set_parent(&self, parent: ParentWindowHandle, w: &Self::Window) -> Result<(), Self::Error> {
        self.inner.set_parent(parent, &w.window)
    }

    fn show(&self, w: &Self::Window) -> Result<(), Self::Error> {
        // First: the frames it asks for are then drawn.
        self.interface.show();
        self.inner.show(&w.window)
    }

    fn hide(&self, w: &Self::Window) -> Result<(), Self::Error> {
        // Whatever comes of it, what was open in the window ends, the
        // tuner above all, which mutes the output. If it stays on screen,
        // it goes on.
        let hidden = self.inner.hide(&w.window);
        self.interface.hide();
        if hidden.is_err() {
            self.interface.show();
        }
        hidden
    }

    fn set_size(&self, size: NativeSize<u32>, w: &Self::Window) -> Result<(), Self::Error> {
        self.inner.set_size(size, &w.window)
    }

    fn host_main_thread_callback(&self, w: &Self::Window) {
        self.inner.host_main_thread_callback(&w.window);
    }

    /// The window's own size: only its settings change it.
    fn adjust_size(&self, _: NativeSize<u32>, w: &Self::Window) -> Option<NativeSize<u32>> {
        Some(w.size())
    }

    fn set_fallback_scale_factor(&self, scale: f64, w: &Self::Window) -> Result<(), Self::Error> {
        self.inner.set_fallback_scale_factor(scale, &w.window)
    }

    fn on_virtual_key_from_host(&self, key: VirtualKeyCode, down: bool, with: Modifiers) -> bool {
        self.inner.on_virtual_key_from_host(key, down, with)
    }

    fn state_changed(&self) {
        self.inner.state_changed();
    }

    fn param_value_changed(&self, id: &str, normalized_value: f32) {
        self.inner.param_value_changed(id, normalized_value);
    }

    fn param_modulation_changed(&self, id: &str, modulation_offset: f32) {
        self.inner.param_modulation_changed(id, modulation_offset);
    }
}

impl Editor for BorealEditor {
    type Handle = BorealEditorHandle;

    fn spawn(
        &self,
        parent: Option<ParentWindowHandle>,
        wait_for_parent: bool,
        fallback_scale_factor: Option<f64>,
        gui_context: GuiContext,
        host: Option<HostMethods>,
    ) -> Result<SpawnedEditor<Self::Handle>, Box<dyn Error>> {
        // Before the window: if it fails to open, what it had begun is
        // cleaned up too.
        let closing = CloseOnDrop(self.interface.clone());
        let inner = self.inner().ok_or("no editor")?;
        let spawned = inner.editor.spawn(
            parent,
            wait_for_parent,
            fallback_scale_factor,
            gui_context,
            host,
        );
        // Taken, so that the next window's is not mistaken for this one's;
        // and before `?`: a window that failed to open has a thread to end.
        let mut slot = self.window_thread.lock().unwrap_or_else(|e| e.into_inner());
        let thread = slot.take();
        drop(slot);
        let SpawnedEditor { handle, window } = spawned?;
        wait_until_running(&window);
        Ok(SpawnedEditor {
            handle: BorealEditorHandle {
                inner: handle,
                interface: self.interface.clone(),
            },
            window: BorealWindow {
                window,
                thread,
                _closing: closing,
            },
        })
    }

    fn size(&self) -> NativeSize<u32> {
        let zoom = self.inner().map_or(1.0, |i| i.state.user_scale_factor());
        window_size(zoom, self.display_scale.load())
    }

    /// To the host: the window's scale is chosen in the settings panel, not
    /// by dragging the window. See also [`window_resize_hint`].
    fn resize_hint(&self) -> ResizeHint {
        ResizeHint::NON_RESIZABLE
    }

    fn track_info_updated(&self, info: TrackInfo) {
        // Not worth settling the window's scale for.
        if let Some(Some(inner)) = self.inner.get() {
            inner.editor.track_info_updated(info);
        }
    }

    unsafe fn assume_standalone_in_process(&self) {
        // SAFETY: the caller upholds the same invariants.
        if let Some(inner) = self.inner() {
            unsafe { inner.editor.assume_standalone_in_process() }
        }
    }
}

/// On Linux the window has a thread of its own, whose loop, when it starts,
/// forgets that it was asked to stop: closed before that, the window waits
/// for its thread for ever, and the host with it (baseview 0.4.2,
/// `WindowThreadHandle::drop`). A request is answered from the loop: this
/// one, for the size the window has, changes nothing.
fn wait_until_running(window: &baseview::Window) {
    if cfg!(target_os = "linux") {
        let _ = window.resize(window.size().physical);
    }
}

/// On Linux, a window asked for a frame before it is shown never draws:
/// baseview 0.4.2 asks the X server when to draw, but listens for the answer
/// only once the window is shown, and asks nothing more until it comes
/// (`PresentState::handle_present_notify`). The timer egui-baseview 0.9.0
/// reads its repaint notifier with asks that early, and CLAP hosts create
/// the window and show it in separate calls.
///
/// So the timer waits a day. Nothing else needs it: showing the window asks
/// for a frame, and each frame for the next. It can go once baseview is
/// fixed.
fn no_frame_before_shown(settings: EguiNiceSettings) -> EguiNiceSettings {
    if cfg!(target_os = "linux") {
        settings.with_repaint_poll_interval(Duration::from_secs(24 * 3600))
    } else {
        settings
    }
}

/// The thread a window has of its own on Linux. Dropped after the window, it
/// waits for that thread to be gone.
///
/// Closing the window should do that, but baseview 0.4.2 first sends its
/// thread one more request, and if the thread has already stopped listening,
/// gives up there without waiting for it (`WindowThreadHandle::drop`). The
/// thread is then still closing its display and its GL context: the process
/// that ends meanwhile crashes in the GL driver, and the host that unloads
/// the plugin takes away the code the thread runs.
///
/// The window's clipboard (x11-clipboard 0.9.3) has a thread too, told to
/// end with the window, which nothing here can wait for.
pub(crate) struct WindowThread(PathBuf);

impl WindowThread {
    /// Far more than closing takes: the host must not hang if the thread
    /// never ends.
    const LONGEST_WAIT: Duration = Duration::from_secs(5);

    /// The calling thread, on Linux; elsewhere the window has none of its
    /// own, and there is nothing to wait for.
    pub(crate) fn current() -> Option<Self> {
        if !cfg!(target_os = "linux") {
            return None;
        }
        // "<process>/task/<thread>", there for as long as the thread is.
        let thread = std::fs::read_link("/proc/thread-self").ok()?;
        Some(Self(Path::new("/proc").join(thread)))
    }
}

impl Drop for WindowThread {
    fn drop(&mut self) {
        let start = Instant::now();
        while self.0.exists() && start.elapsed() < Self::LONGEST_WAIT {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

/// Whether baseview lets the window change size at all, the host aside.
/// On Linux and macOS, baseview 0.4.2 ignores even the window's own resize
/// requests, which the window scale needs, unless it is declared resizable
/// (`SizingStrategy::adjust_size`). On Windows it follows them either way,
/// and what "resizable" adds there is to take any size the host sends.
fn window_resize_hint() -> ResizeHint {
    if cfg!(target_os = "windows") {
        ResizeHint::NON_RESIZABLE
    } else {
        ResizeHint::RESIZABLE
    }
}

/// 1200 × 870 zoomed by `zoom`, in native pixels at the display scale
/// `display` (1 when it is not known).
fn window_size(zoom: f32, display: f32) -> NativeSize<u32> {
    let display = if display.is_finite() && display > 0.0 {
        display
    } else {
        1.0
    };
    let zoom = f64::from(zoom);
    let logical = LogicalSize::new(WINDOW_SIZE.0 * zoom, WINDOW_SIZE.1 * zoom);
    NativeSize::from_size(Size::Logical(logical), f64::from(display))
}

/// The plugin's editor: a 1200 × 870 window zoomed by the settings' window
/// scale, or by the one for the screen if they have none. `settings` is what the plugin started from; the editor keeps them
/// in the file `settings_path`, and reads it again each time it opens. `board` is
/// the one `params` saves, and so is the name in `presets`.
pub fn create_editor(
    params: Arc<dyn Params>,
    board: Arc<SharedBoard>,
    shared: Arc<Shared>,
    settings: UserSettings,
    settings_path: Option<PathBuf>,
    presets: Presets,
) -> Option<BorealEditor> {
    let app = BorealApp::new(params, shared, settings, settings_path)
        .with_board(board)
        .with_presets(presets);
    Some(BorealEditor {
        display_scale: app.display_scale.clone(),
        window_thread: app.window_thread.clone(),
        interface: app.interface.clone(),
        app: Mutex::new(Some(app)),
        inner: OnceLock::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_size_at_each_step() {
        assert_eq!(window_size(1.25, f32::NAN), NativeSize::new(1500, 1088));
        assert_eq!(window_size(1.25, 0.0), NativeSize::new(1500, 1088));
        // A 150 % display: physical pixels, except on macOS (points).
        let want = if cfg!(target_os = "macos") {
            NativeSize::new(1500, 1088)
        } else {
            NativeSize::new(2250, 1631)
        };
        assert_eq!(window_size(1.25, 1.5), want);
        assert_eq!(window_size(1.0, 1.0), NativeSize::new(1200, 870));
    }
}
