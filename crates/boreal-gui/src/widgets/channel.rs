//! FORGE's channel buttons I / II / III.

use super::{Bridge, set_once};
use egui::{CursorIcon, Id, Rect, Sense, Ui};

/// The parameter that holds the channel.
pub const PARAM: &str = "a_forge_channel";

/// FORGE's channel (1..3) from its parameter's normalized value.
pub fn selected(normalized: f32) -> usize {
    1 + (normalized.clamp(0.0, 1.0) * 2.0).round() as usize
}

/// The normalized value of channel `n` (1..3).
pub fn normalized(n: usize) -> f32 {
    (n.clamp(1, 3) - 1) as f32 / 2.0
}

/// The three buttons: a zone and its channel number each.
pub struct ChannelButtons {
    pub buttons: Vec<(Id, Rect, usize)>,
}

impl ChannelButtons {
    pub fn show(self, ui: &Ui, bridge: &dyn Bridge) {
        for (id, rect, n) in self.buttons {
            let response = ui
                .interact(rect, id, Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if response.clicked() && selected(bridge.normalized(PARAM)) != n {
                set_once(bridge, PARAM, normalized(n));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_from_normalized() {
        assert_eq!(selected(0.0), 1);
        assert_eq!(selected(0.5), 2);
        assert_eq!(selected(1.0), 3);
        assert_eq!(selected(0.3), 2);
        assert_eq!(selected(-1.0), 1);
        assert_eq!(selected(f32::NAN), 1);
    }

    #[test]
    fn channels_round_trip() {
        for n in 1..=3 {
            assert_eq!(selected(normalized(n)), n);
        }
    }
}
