//! The factory presets ([`boreal_dsp::presets`]) as parameter values, for the
//! interface to write.

use crate::params::BorealParams;
use boreal_dsp::presets::factory;
use boreal_gui::{Board, Preset, Presets};
use nice_plug::prelude::*;

/// Parameters no preset touches: they belong to the player's rig.
const RIG: [&str; 2] = ["out_volume", "a_fx_loop"];

/// Every preset, for the interface of the plugin that has `params`.
pub fn all(params: &BorealParams) -> Presets {
    let list = factory().into_iter().map(|p| {
        // Its values are the defaults of parameters made for it.
        let made = BorealParams::with_defaults(&p.settings);
        let values = made.param_map().into_iter();
        Preset {
            name: p.name,
            values: values
                .filter(|(id, ..)| !RIG.contains(&id.as_str()))
                // SAFETY: `made` outlives the pointers into it.
                .map(|(id, param, _)| (id, unsafe { param.default_normalized_value() }))
                .collect(),
            board: Board::playing(p.settings.board),
        }
    });
    Presets::new(list.collect(), params.preset.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use boreal_dsp::presets::INIT;
    use boreal_gui::Bridge;
    use std::collections::HashMap;

    /// Writes straight into the parameters.
    struct Direct(HashMap<String, ParamPtr>);

    impl Direct {
        fn new(params: &BorealParams) -> Self {
            let map = params.param_map().into_iter();
            Self(map.map(|(id, ptr, _)| (id, ptr)).collect())
        }
    }

    // SAFETY (both): the test's parameters outlive this, on one thread.
    unsafe impl Send for Direct {}
    impl Bridge for Direct {
        fn normalized(&self, id: &str) -> f32 {
            unsafe { self.0[id].unmodulated_normalized_value() }
        }
        fn default_normalized(&self, id: &str) -> f32 {
            unsafe { self.0[id].default_normalized_value() }
        }
        fn begin(&self, _: &str) {}
        fn set_normalized(&self, id: &str, v: f32) {
            unsafe { self.0[id]._internal_set_normalized_value(v) };
        }
        fn end(&self, _: &str) {}
        fn display(&self, _: &str) -> String {
            String::new()
        }
    }

    /// From a plugin where everything was changed, each preset gives its own
    /// settings, all of them, and leaves the output volume alone.
    #[test]
    fn a_preset_sets_everything_but_the_rig() {
        let params = BorealParams::default();
        let bridge = Direct::new(&params);
        let presets = all(&params);
        for want in factory()
            .into_iter()
            .skip(1)
            .chain(factory().into_iter().take(1))
        {
            for id in bridge.0.keys() {
                bridge.set_normalized(id, 0.123);
            }
            params.board.edit(|b| b.before.clear());
            let volume = bridge.normalized("out_volume");
            presets.go(1, &bridge, &params.board);
            assert_eq!(presets.name(), want.name);
            assert_eq!(*params.preset.read().unwrap(), want.name);
            assert_eq!(bridge.normalized("out_volume"), volume);
            let made = BorealParams::with_defaults(&want.settings);
            for (id, ptr, _) in made.param_map() {
                if !RIG.contains(&id.as_str()) {
                    let v = unsafe { ptr.default_normalized_value() };
                    assert!(
                        (bridge.normalized(&id) - v).abs() < 1e-4,
                        "{}: {id}",
                        want.name
                    );
                }
            }
            let got = params.chain_settings(-12.0, false);
            assert_eq!(got.board, want.settings.board, "{}", want.name);
            assert_eq!(got.model, want.settings.model, "{}", want.name);
            assert_eq!(got.clamp_on, want.settings.clamp_on, "{}", want.name);
        }
    }

    /// A new project is INIT, and loading INIT changes nothing in it.
    #[test]
    fn init_is_a_new_project() {
        let params = BorealParams::default();
        let bridge = Direct::new(&params);
        assert_eq!(*params.preset.read().unwrap(), INIT);
        let init = &all(&params);
        let before = params.chain_settings(-12.0, false);
        let board = params.board.read().clone();
        init.go(1, &bridge, &params.board);
        init.go(-1, &bridge, &params.board);
        assert_eq!(init.name(), INIT);
        assert_eq!(params.chain_settings(-12.0, false), before);
        assert_eq!(*params.board.read(), board);
    }

    /// Backwards from the first is the last; from a name of a later version,
    /// the arrows come back into the list.
    #[test]
    fn the_arrows_go_around() {
        let params = BorealParams::default();
        let (bridge, presets) = (Direct::new(&params), all(&params));
        let names: Vec<_> = factory().iter().map(|p| p.name).collect();
        presets.go(-1, &bridge, &params.board);
        assert_eq!(presets.name(), *names.last().unwrap());
        presets.go(1, &bridge, &params.board);
        assert_eq!(presets.name(), names[0]);
        *params.preset.write().unwrap() = "FROM LATER".to_owned();
        presets.go(1, &bridge, &params.board);
        assert_eq!(presets.name(), names[0]);
    }
}
