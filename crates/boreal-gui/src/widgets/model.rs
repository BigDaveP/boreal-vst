//! The amp's model: a click on the amp's name puts the next amp in its place.

use super::{Bridge, set_once};

/// The parameter that holds the model.
pub const PARAM: &str = "a_model";

/// Places in the parameter's range.
pub const MODELS: usize = 4;

/// The amps there are, by their object in the manifest and their name, model
/// 1 first.
pub const AMPS: &[(&str, &str)] = &[
    ("forge_a", "FORGE"),
    ("rampart_a", "RAMPART"),
    ("regent_a", "REGENT"),
    ("sovereign_a", "SOVEREIGN"),
];

/// The model (1..) from its parameter's normalized value; an empty place is
/// FORGE, as in the chain.
pub fn selected(normalized: f32) -> usize {
    let n = 1 + (normalized.clamp(0.0, 1.0) * (MODELS - 1) as f32).round() as usize;
    if n <= AMPS.len() { n } else { 1 }
}

/// The normalized value of model `n` (1..).
pub fn normalized(n: usize) -> f32 {
    (n.clamp(1, MODELS) - 1) as f32 / (MODELS - 1) as f32
}

/// The amp's object in the manifest.
pub fn object(bridge: &dyn Bridge) -> &'static str {
    AMPS[selected(bridge.normalized(PARAM)) - 1].0
}

/// Puts the next amp in place, the first after the last.
pub fn next(bridge: &dyn Bridge) {
    let n = selected(bridge.normalized(PARAM)) % AMPS.len() + 1;
    set_once(bridge, PARAM, normalized(n));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_round_trip() {
        for n in 1..=AMPS.len() {
            assert_eq!(selected(normalized(n)), n);
        }
        for n in AMPS.len() + 1..=MODELS {
            assert_eq!(selected(normalized(n)), 1, "an empty place");
        }
        assert_eq!(selected(f32::NAN), 1);
    }
}
