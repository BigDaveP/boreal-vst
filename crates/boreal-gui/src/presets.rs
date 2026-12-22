//! The presets behind the top bar's display and its two arrows.
//!
//! A project saves the name of the preset it started from, not what was
//! changed since: the name is a label, the sound is in the parameters.

use crate::board::{Board, SharedBoard};
use crate::bridge::Bridge;
use boreal_dsp::presets::INIT;
use std::sync::{Arc, PoisonError, RwLock};

/// Everything one preset sets.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub name: &'static str,
    /// Parameters by identifier, normalized. Those a preset must not touch
    /// (the output volume) are not there.
    pub values: Vec<(String, f32)>,
    pub board: Board,
}

/// The presets, in the arrows' order, and the name of the project's.
#[derive(Clone, Debug)]
pub struct Presets {
    list: Arc<[Preset]>,
    name: Arc<RwLock<String>>,
}

impl Default for Presets {
    /// None: the arrows do nothing.
    fn default() -> Self {
        Self::new(Vec::new(), Arc::new(RwLock::new(INIT.to_owned())))
    }
}

impl Presets {
    /// `name` is the one the project saves.
    pub fn new(list: Vec<Preset>, name: Arc<RwLock<String>>) -> Self {
        Self {
            list: list.into(),
            name,
        }
    }

    pub fn name(&self) -> String {
        self.name
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Loads the preset `step` places further, around the end of the list.
    /// From a name this version does not have, the arrows enter the list by
    /// its near end.
    pub fn go(&self, step: isize, bridge: &dyn Bridge, board: &SharedBoard) {
        let n = self.list.len() as isize;
        if n == 0 {
            return;
        }
        let name = self.name();
        let next = match self.list.iter().position(|p| p.name == name) {
            Some(at) => (at as isize + step).rem_euclid(n),
            None if step < 0 => n - 1,
            None => 0,
        };
        let preset = &self.list[next as usize];
        for (id, value) in &preset.values {
            // Left alone, a parameter stays out of the host's undo and
            // automation.
            if (bridge.normalized(id) - value).abs() > 1e-6 {
                bridge.begin(id);
                bridge.set_normalized(id, *value);
                bridge.end(id);
            }
        }
        if *board.read() != preset.board {
            board.edit(|b| *b = preset.board.clone());
        }
        *self.name.write().unwrap_or_else(PoisonError::into_inner) = preset.name.to_owned();
    }
}
