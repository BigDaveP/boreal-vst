//! The interface reaches the parameters only through [`Bridge`]: the plugin
//! gives it a [`NiceBridge`], tests a [`FakeBridge`].

use nice_plug_core::context::gui::GuiContext;
use nice_plug_core::params::Params;
use nice_plug_core::params::internals::ParamPtr;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

/// Parameter access by `#[id]` (`clamp_thresh`, `a_forge_c3_gain`…).
/// Values are normalized, 0..1. A change is a gesture: `begin`, any number
/// of `set_normalized`, `end`. Unknown identifiers read as 0 and ignore
/// writes.
///
/// `Send` because the editor app that holds it must be.
pub trait Bridge: Send {
    fn normalized(&self, id: &str) -> f32;
    fn default_normalized(&self, id: &str) -> f32;
    fn begin(&self, id: &str);
    fn set_normalized(&self, id: &str, v: f32);
    fn end(&self, id: &str);
    /// The value as the host shows it, with its unit (the bubble's text).
    fn display(&self, id: &str) -> String;
}

/// Wraps a bridge and remembers which gestures are open, so that the ones
/// still in flight when the editor closes can be ended: a host left in
/// touch or latch mode on a parameter is a bug.
pub struct Tracked {
    inner: Box<dyn Bridge>,
    open: Mutex<Vec<String>>,
}

impl Tracked {
    pub fn new(inner: Box<dyn Bridge>) -> Self {
        Self {
            inner,
            open: Mutex::new(Vec::new()),
        }
    }

    fn open(&self) -> MutexGuard<'_, Vec<String>> {
        self.open.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Ends every gesture still open, once each.
    pub fn end_open(&self) {
        let ids = std::mem::take(&mut *self.open());
        for id in ids {
            self.inner.end(&id);
        }
    }
}

impl Bridge for Tracked {
    fn normalized(&self, id: &str) -> f32 {
        self.inner.normalized(id)
    }
    fn default_normalized(&self, id: &str) -> f32 {
        self.inner.default_normalized(id)
    }
    fn begin(&self, id: &str) {
        self.open().push(id.to_owned());
        self.inner.begin(id);
    }
    fn set_normalized(&self, id: &str, v: f32) {
        self.inner.set_normalized(id, v);
    }
    fn end(&self, id: &str) {
        // A gesture that `end_open` ended does not end twice.
        let mut open = self.open();
        let Some(i) = open.iter().position(|o| o == id) else {
            return;
        };
        open.remove(i);
        drop(open);
        self.inner.end(id);
    }
    fn display(&self, id: &str) -> String {
        self.inner.display(id)
    }
}

/// The real thing: the plugin's parameters, written through the host.
pub struct NiceBridge {
    /// Keeps the parameters, which `ptrs` point into, alive.
    _params: Arc<dyn Params>,
    ptrs: HashMap<String, ParamPtr>,
    ctx: GuiContext,
}

impl NiceBridge {
    pub fn new(params: Arc<dyn Params>, ctx: GuiContext) -> Self {
        let ptrs = params
            .param_map()
            .into_iter()
            .map(|(id, ptr, _group)| (id, ptr))
            .collect();
        Self {
            _params: params,
            ptrs,
            ctx,
        }
    }

    fn ptr(&self, id: &str) -> Option<ParamPtr> {
        self.ptrs.get(id).copied()
    }
}

// SAFETY (every `unsafe` block below): each `ParamPtr` comes from
// `param_map()` of the `Params` object that `_params` keeps alive, so it
// points to a live parameter for as long as `self` exists.
impl Bridge for NiceBridge {
    fn normalized(&self, id: &str) -> f32 {
        self.ptr(id)
            .map_or(0.0, |p| unsafe { p.unmodulated_normalized_value() })
    }

    fn default_normalized(&self, id: &str) -> f32 {
        self.ptr(id)
            .map_or(0.0, |p| unsafe { p.default_normalized_value() })
    }

    fn begin(&self, id: &str) {
        if let Some(p) = self.ptr(id) {
            unsafe { self.ctx.raw_begin_set_parameter(p) }
        }
    }

    fn set_normalized(&self, id: &str, v: f32) {
        if let Some(p) = self.ptr(id)
            && v.is_finite()
        {
            unsafe { self.ctx.raw_set_parameter_normalized(p, v.clamp(0.0, 1.0)) }
        }
    }

    fn end(&self, id: &str) {
        if let Some(p) = self.ptr(id) {
            unsafe { self.ctx.raw_end_set_parameter(p) }
        }
    }

    fn display(&self, id: &str) -> String {
        self.ptr(id).map_or_else(String::new, |p| unsafe {
            p.normalized_value_to_string(p.unmodulated_normalized_value(), true)
        })
    }
}

/// A call made to a [`FakeBridge`].
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub enum Call {
    Begin(String),
    Set(String, f32),
    End(String),
}

#[derive(Default)]
struct FakeState {
    /// id → (value, default), both normalized.
    params: HashMap<String, (f32, f32)>,
    calls: Vec<Call>,
}

/// A bridge for tests: holds values and defaults and logs every
/// `begin`/`set_normalized`/`end`. Clones share their state, so a test can
/// keep one and give another to the interface.
#[doc(hidden)]
#[derive(Clone, Default)]
pub struct FakeBridge {
    state: Arc<Mutex<FakeState>>,
}

impl FakeBridge {
    /// Parameters as `(id, value, default)`, normalized.
    pub fn new(entries: &[(&str, f32, f32)]) -> Self {
        let params = entries
            .iter()
            .map(|&(id, v, d)| (id.to_owned(), (v, d)))
            .collect();
        Self {
            state: Arc::new(Mutex::new(FakeState {
                params,
                calls: Vec::new(),
            })),
        }
    }

    fn lock(&self) -> MutexGuard<'_, FakeState> {
        // A test that panicked while holding the lock already failed.
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The calls so far, in order.
    pub fn calls(&self) -> Vec<Call> {
        self.lock().calls.clone()
    }

    pub fn clear_calls(&self) {
        self.lock().calls.clear();
    }

    /// Moves a value as the host would (automation): not logged.
    pub fn host_set(&self, id: &str, v: f32) {
        self.lock()
            .params
            .entry(id.to_owned())
            .or_insert((0.0, 0.0))
            .0 = v;
    }
}

impl Bridge for FakeBridge {
    fn normalized(&self, id: &str) -> f32 {
        self.lock().params.get(id).map_or(0.0, |&(v, _)| v)
    }

    fn default_normalized(&self, id: &str) -> f32 {
        self.lock().params.get(id).map_or(0.0, |&(_, d)| d)
    }

    fn begin(&self, id: &str) {
        self.lock().calls.push(Call::Begin(id.to_owned()));
    }

    fn set_normalized(&self, id: &str, v: f32) {
        let mut s = self.lock();
        s.calls.push(Call::Set(id.to_owned(), v));
        // As `NiceBridge`: a non-finite value is ignored.
        if !v.is_finite() {
            return;
        }
        if let Some(p) = s.params.get_mut(id) {
            p.0 = v.clamp(0.0, 1.0);
        }
    }

    fn end(&self, id: &str) {
        self.lock().calls.push(Call::End(id.to_owned()));
    }

    fn display(&self, id: &str) -> String {
        format!("{:.2}", self.normalized(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_bridge_holds_and_logs() {
        let fake = FakeBridge::new(&[("ember_drive", 0.25, 0.5), ("clamp_on", 1.0, 0.0)]);
        let bridge: Box<dyn Bridge> = Box::new(fake.clone());
        assert_eq!(bridge.normalized("ember_drive"), 0.25);
        assert_eq!(bridge.default_normalized("ember_drive"), 0.5);
        assert_eq!(bridge.normalized("clamp_on"), 1.0);
        assert_eq!(bridge.normalized("nope"), 0.0);

        bridge.begin("ember_drive");
        bridge.set_normalized("ember_drive", 0.75);
        bridge.set_normalized("ember_drive", 1.5);
        bridge.end("ember_drive");
        assert_eq!(fake.normalized("ember_drive"), 1.0, "clamped");
        assert_eq!(
            fake.calls(),
            vec![
                Call::Begin("ember_drive".into()),
                Call::Set("ember_drive".into(), 0.75),
                Call::Set("ember_drive".into(), 1.5),
                Call::End("ember_drive".into()),
            ]
        );
        assert_eq!(bridge.display("ember_drive"), "1.00");

        fake.clear_calls();
        fake.host_set("ember_drive", 0.1);
        assert_eq!(bridge.normalized("ember_drive"), 0.1);
        assert!(fake.calls().is_empty(), "host moves are not logged");

        // A non-finite value changes nothing, as with `NiceBridge`.
        bridge.set_normalized("ember_drive", f32::NAN);
        bridge.set_normalized("ember_drive", f32::INFINITY);
        assert_eq!(bridge.normalized("ember_drive"), 0.1);

        // Writes to unknown ids are logged but hold nothing.
        bridge.set_normalized("nope", 0.5);
        assert_eq!(bridge.normalized("nope"), 0.0);
    }
}
