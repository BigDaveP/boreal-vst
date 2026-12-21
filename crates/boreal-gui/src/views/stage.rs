//! The stage: FORGE A on its cab.

use super::Scene;

/// FORGE's channel (1..3) from its parameter's normalized value.
pub fn channel(normalized: f32) -> usize {
    1 + (normalized.clamp(0.0, 1.0) * 2.0).round() as usize
}

pub fn paint(scene: &Scene) {
    scene.object("stage").body();
    scene.object("cab_a").body();

    let forge = scene.object("forge_a");
    let ch = channel(scene.bridge.normalized("a_forge_channel"));
    forge.body();
    // The amp is powered: the jewel and the tube glow are always lit.
    forge.lamps(|name| match name {
        "chan_1" => ch == 1,
        "chan_2" => ch == 2,
        "chan_3" => ch == 3,
        _ => true,
    });
    forge.knobs(ch);
    forge.toggles();
    forge.sliders();
    forge.overlays();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_from_normalized() {
        assert_eq!(channel(0.0), 1);
        assert_eq!(channel(0.5), 2);
        assert_eq!(channel(1.0), 3);
        assert_eq!(channel(0.3), 2);
        assert_eq!(channel(-1.0), 1);
        assert_eq!(channel(f32::NAN), 1);
    }
}
