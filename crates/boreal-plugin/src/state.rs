//! What a project holds besides the parameters: the board, and whatever a
//! later version saved that this one does not know (rule R50).
//!
//! The framework drops the parameters and fields it does not know, and
//! leaves a field the project does not have as it was. [`prepare`] runs
//! before it reads a project and closes both gaps.

use crate::params::BorealParams;
use boreal_dsp::cab::MicSettings;
use boreal_dsp::presets::INIT;
use boreal_gui::Board;
use nice_plug::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

/// Keys of the persisted fields of [`BorealParams`]. Final.
pub const BOARD: &str = "board";
pub const PRESET: &str = "preset";
pub const KEPT: &str = "kept";

/// The amp's model, which the framework would leave as it was in a project
/// that does not have it.
const FX_LOOP: &str = "a_fx_loop";
const MODEL: &str = "a_model";

/// Parameters and fields of a later version, written back on save. That
/// version finds them there again.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Kept {
    /// Values as the framework writes them (it does not export their type).
    #[serde(default)]
    params: BTreeMap<String, Value>,
    #[serde(default)]
    fields: BTreeMap<String, String>,
}

fn known_params() -> &'static BTreeSet<String> {
    static IDS: OnceLock<BTreeSet<String>> = OnceLock::new();
    IDS.get_or_init(|| {
        let ids = BorealParams::default().param_map();
        ids.into_iter().map(|(id, _, _)| id).collect()
    })
}

fn json(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("plain data")
}

/// Parameters added since the first projects, which the framework would
/// leave where the last project had them: a project without them was made
/// at these values.
fn added_since() -> [(&'static str, f32); 3] {
    let mic = MicSettings::default();
    [
        ("a_mic_x", mic.x),
        ("a_mic_y", mic.y),
        ("a_mic_distance", mic.distance_cm),
    ]
}

/// Readies a project's state for this version: what an earlier build had put
/// aside goes back to its place, what this one does not know is put aside,
/// and a project without a board, or with one that cannot be read, gets the
/// default one.
pub fn prepare(state: &mut PluginState) {
    let mut kept: Kept = state
        .fields
        .remove(KEPT)
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    // What the project holds itself is more recent than what was put aside.
    for (id, value) in std::mem::take(&mut kept.params) {
        if let (false, Ok(value)) = (
            state.params.contains_key(&id),
            serde_json::from_value(value),
        ) {
            state.params.insert(id, value);
        }
    }
    for (key, value) in std::mem::take(&mut kept.fields) {
        state.fields.entry(key).or_insert(value);
    }

    let known = known_params();
    for (id, value) in std::mem::take(&mut state.params) {
        if known.contains(&id) {
            state.params.insert(id, value);
        } else if let Ok(value) = serde_json::to_value(value) {
            kept.params.insert(id, value);
        }
    }
    for (id, value) in added_since() {
        // As the framework writes a number (it does not export the type).
        if let (false, Ok(value)) = (
            state.params.contains_key(id),
            serde_json::from_value(serde_json::json!({ "f32": value })),
        ) {
            state.params.insert(id.to_owned(), value);
        }
    }
    // A project from before the second amp was made on FORGE, whatever this
    // instance was playing.
    if !state.params.contains_key(MODEL)
        && let Ok(forge) = serde_json::from_value(serde_json::json!({ "i32": 1 }))
    {
        state.params.insert(MODEL.to_owned(), forge);
    }
    let board = state.fields.remove(BOARD);
    let preset = state.fields.remove(PRESET);
    kept.fields = std::mem::take(&mut state.fields);

    let board = board.and_then(|s| Board::from_json(&s)).unwrap_or_default();
    // A project from before the effects loop heard its pedals after the
    // microphone. Without any, it takes the loop, like a new one.
    if !state.params.contains_key(FX_LOOP)
        && let Ok(looped) =
            serde_json::from_value(serde_json::json!({ "bool": board.after.is_empty() }))
    {
        state.params.insert(FX_LOOP.to_owned(), looped);
    }
    state.fields.insert(BOARD.to_owned(), json(&board));
    // From before the presets: made from the defaults.
    let preset = preset.unwrap_or_else(|| json(&INIT));
    state.fields.insert(PRESET.to_owned(), preset);
    state.fields.insert(KEPT.to_owned(), json(&kept));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Boreal;
    use boreal_dsp::board::{BoardOrder, Pedal};

    fn project(params: &[(&str, f32)], fields: &[(&str, &str)]) -> PluginState {
        let params: BTreeMap<_, _> = params
            .iter()
            .map(|&(id, v)| (id, serde_json::json!({ "f32": v })))
            .collect();
        let fields: BTreeMap<_, _> = fields.iter().copied().collect();
        serde_json::from_value(serde_json::json!({ "params": params, "fields": fields })).unwrap()
    }

    /// Opens `state` in `p`, as the framework does, and returns the fields
    /// the project is then saved with.
    fn open(p: &BorealParams, mut state: PluginState) -> BTreeMap<String, String> {
        <Boreal as Plugin>::filter_state(&mut state);
        p.deserialize_fields(&state.fields);
        p.serialize_fields()
    }

    /// The keys are final.
    #[test]
    fn field_keys_are_final() {
        let keys: Vec<String> = BorealParams::default()
            .serialize_fields()
            .into_keys()
            .collect();
        assert_eq!(keys, ["board", "kept", "preset"]);
    }

    /// A project saved before the second amp opens on FORGE, even in a plugin
    /// that was playing RAMPART; one that has a model keeps it.
    #[test]
    fn an_old_project_plays_forge() {
        let model = |mut state: PluginState| {
            prepare(&mut state);
            serde_json::to_value(&state.params[MODEL]).unwrap()
        };
        let old = project(&[("ember_drive", 3.0)], &[]);
        assert_eq!(model(old), serde_json::json!({ "i32": 1 }));
        let mut new = project(&[], &[]);
        let rampart = serde_json::from_value(serde_json::json!({ "i32": 2 })).unwrap();
        new.params.insert(MODEL.to_owned(), rampart);
        assert_eq!(model(new), serde_json::json!({ "i32": 2 }));
    }

    /// A project saved before the board existed opens with the board it was
    /// made on, even in a plugin that held another one.
    #[test]
    fn an_old_project_gets_the_default_board() {
        let p = BorealParams::default();
        p.board.edit(|b| drop(b.before.pop()));
        assert_ne!(*p.board.read(), Board::default());
        open(&p, project(&[("ember_drive", 7.7)], &[]));
        assert_eq!(*p.board.read(), Board::default());

        p.board.edit(|b| drop(b.before.pop()));
        open(&p, project(&[], &[(BOARD, "not a board")]));
        assert_eq!(*p.board.read(), Board::default());
    }

    /// A project saved before the microphone could move opens with it where
    /// it was, whatever the plugin held.
    #[test]
    fn an_old_project_gets_the_recorded_mic() {
        let mut state = project(&[("ember_drive", 7.7), ("a_mic_y", 0.6)], &[]);
        prepare(&mut state);
        let saved = |id: &str| serde_json::to_value(&state.params[id]).unwrap()["f32"].as_f64();
        let mic = MicSettings::default();
        assert_eq!(saved("a_mic_x"), Some(f64::from(mic.x)));
        assert_eq!(saved("a_mic_distance"), Some(f64::from(mic.distance_cm)));
        assert!((saved("a_mic_y").unwrap() - 0.6).abs() < 1e-6, "its own");
    }

    /// The preset's name comes back with the project, even one this version
    /// does not have; a project from before the presets says INIT.
    #[test]
    fn a_project_remembers_its_preset() {
        let p = BorealParams::default();
        let saved = open(&p, project(&[], &[(PRESET, "\"FROM LATER\"")]));
        assert_eq!(saved[PRESET], "\"FROM LATER\"");
        assert_eq!(*p.preset.read().unwrap(), "FROM LATER");
        open(&p, project(&[], &[]));
        assert_eq!(*p.preset.read().unwrap(), INIT);
    }

    /// A project with pedals after the amp from before the effects loop keeps
    /// its sound; the others are ready for the loop.
    #[test]
    fn an_old_project_keeps_its_pedals_after_the_mic() {
        let looped = |params: &[(&str, f32)], board: &str| {
            let mut state = project(params, &[(BOARD, board)]);
            prepare(&mut state);
            serde_json::to_value(&state.params[FX_LOOP]).unwrap()["bool"].clone()
        };
        let after = r#"{"version":1,"before":[{"pedal":"tn1"}],"after":[{"pedal":"rime"}]}"#;
        let none = r#"{"version":1,"before":[{"pedal":"tn1"}],"after":[]}"#;
        assert_eq!(looped(&[], after), false);
        assert_eq!(looped(&[], none), true);
    }

    #[test]
    fn a_saved_board_opens_with_both_parts() {
        let board = r#"{"version":1,"before":[{"pedal":"tn1"},{"pedal":"ember"}],"after":[{"pedal":"x.later"},{"pedal":"clamp"}]}"#;
        let p = BorealParams::default();
        let saved = open(&p, project(&[], &[(BOARD, board)]));
        assert_eq!(saved[BOARD], board);
        assert_eq!(p.board.read().after.len(), 2);
        // And it is heard: EMBER before the amp, CLAMP after.
        let order = p.chain_settings(-12.0, false).board;
        assert_eq!(order, BoardOrder::new(&[Pedal::Ember], &[Pedal::Clamp]));
    }

    /// A later version's project, opened and saved here twice: its
    /// parameters and fields are all there, and this version's are not put
    /// aside with them.
    #[test]
    fn a_later_versions_parameters_come_back() {
        let p = BorealParams::default();
        let first = open(
            &p,
            project(
                &[("x_size", 3.5), ("ember_drive", 7.7)],
                &[("looper", "[1,2]")],
            ),
        );
        let mut again = project(&[("ember_drive", 2.0)], &[]);
        again.fields = first;
        let saved = open(&p, again);
        let kept: Kept = serde_json::from_str(&saved[KEPT]).unwrap();
        assert_eq!(kept.params.keys().collect::<Vec<_>>(), ["x_size"]);
        assert_eq!(kept.params["x_size"], serde_json::json!({ "f32": 3.5 }));
        assert_eq!(kept.fields["looper"], "[1,2]");
        assert_eq!(kept.fields.len(), 1);

        // Another project in the same plugin does not inherit them.
        let other = open(&p, project(&[], &[]));
        let kept: Kept = serde_json::from_str(&other[KEPT]).unwrap();
        assert!(kept.params.is_empty() && kept.fields.is_empty());
    }

    /// The version that knows a parameter put aside finds it at its place;
    /// a value the project holds itself wins.
    #[test]
    fn what_was_put_aside_returns_to_its_place() {
        let kept = r#"{"params":{"ember_drive":{"f32":3.0},"ember_tone":{"f32":4.0}},"fields":{}}"#;
        let mut state = project(&[("ember_tone", 9.0)], &[(KEPT, kept)]);
        prepare(&mut state);
        let value = |id: &str| serde_json::to_value(&state.params[id]).unwrap()["f32"].as_f64();
        assert_eq!(
            (value("ember_drive"), value("ember_tone")),
            (Some(3.0), Some(9.0))
        );
    }
}
