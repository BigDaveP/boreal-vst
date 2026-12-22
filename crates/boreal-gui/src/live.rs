//! What the audio thread hears, as the window shows it. A host may stop
//! calling the plugin (stopped transport, effect bypassed or offline): the
//! last levels and the last pitch then stay published, and are no longer
//! true.

use crate::shared::Shared;
use boreal_dsp::meter::PEAK_FALL_DB_PER_S;
use boreal_dsp::util::db_to_gain;

/// Without a block for this long, seconds, the host has stopped…
pub const STOPPED_AFTER_S: f32 = 0.2;
/// …unless its blocks are long: this many of the last one's length…
const LATE_BLOCKS: f32 = 2.0;
/// …but no longer than this.
const STOPPED_AFTER_AT_MOST_S: f32 = 2.0;

/// The levels and the pitch to show, on [`Shared`]'s scales.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Levels {
    pub in_rms: f32,
    pub out_rms: f32,
    pub in_peak: f32,
    pub tuner_hz: f32,
}

/// Watches the audio thread's count of blocks.
#[derive(Clone, Copy, Debug)]
pub struct Live {
    /// The count at the last frame.
    blocks: u32,
    /// Time since the count last moved, seconds of the window's frames.
    idle: f32,
}

impl Live {
    /// A window opens on `shared`: the blocks played until now say nothing
    /// of whether the host still plays, so it counts as stopped until the
    /// next one.
    pub fn new(shared: &Shared) -> Self {
        Self {
            blocks: shared.blocks().0,
            idle: f32::INFINITY,
        }
    }

    /// One frame, `dt` seconds after the last: what is published while the
    /// host calls the plugin, silence and no pitch once it has stopped. The
    /// meters come down on their own from there; the peak, whose fall is
    /// the audio thread's, falls here at the same speed. Before the first
    /// block there is nothing to stop.
    pub fn read(&mut self, shared: &Shared, dt: f32) -> Levels {
        let (blocks, block_s) = shared.blocks();
        self.idle += dt;
        if blocks != self.blocks || blocks == 0 {
            *self = Live { blocks, idle: 0.0 };
        }
        let limit = (LATE_BLOCKS * block_s).clamp(STOPPED_AFTER_S, STOPPED_AFTER_AT_MOST_S);
        let stopped = self.idle - limit;
        if stopped > 0.0 {
            return Levels {
                in_peak: shared.in_peak.load() * db_to_gain(-PEAK_FALL_DB_PER_S * stopped),
                ..Levels::default()
            };
        }
        Levels {
            in_rms: shared.in_rms.load(),
            out_rms: shared.out_rms.load(),
            in_peak: shared.in_peak.load(),
            tuner_hz: shared.tuner_hz.load(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use boreal_dsp::tuner::Reading;

    const DT: f32 = 1.0 / 60.0;

    /// Blocks of `block` samples at 44.1 kHz, as a host plays them, for
    /// `secs`; then none. How long the levels then stay, seconds.
    fn stays(block: usize, secs: f32) -> f32 {
        let shared = Shared::default();
        shared.publish_host(44_100.0, block as u32, 0);
        let mut live = Live::new(&shared);
        let block_s = block as f32 / 44_100.0;
        let (mut t, mut next) = (0.0, 0.0);
        let reading = Reading {
            freq_hz: 82.4,
            clarity: 1.0,
        };
        while t < secs {
            while next <= t {
                shared.publish(block, (0.25, 0.5), 0.5, Some(reading));
                next += block_s;
            }
            let shown = live.read(&shared, DT);
            let all = (shown.in_rms, shown.out_rms, shown.in_peak, shown.tuner_hz);
            assert_eq!(all, (0.25, 0.5, 0.5, 82.4), "{block} at {t}");
            t += DT;
        }
        let mut after = 0.0;
        loop {
            let shown = live.read(&shared, DT);
            if shown.in_rms == 0.0 {
                assert_eq!((shown.out_rms, shown.tuner_hz), (0.0, 0.0));
                return after;
            }
            assert_eq!(shown.tuner_hz, 82.4);
            after += DT;
            if after > 10.0 {
                return f32::INFINITY;
            }
        }
    }

    /// Blocks of any length play on without a dip; once they stop, the
    /// levels go after 200 ms, or two blocks if those are longer, up to 2 s.
    #[test]
    fn a_stopped_host_is_silent() {
        for (block, secs, least, most) in [
            (32, 5.0, 0.15, 0.25),
            (512, 5.0, 0.15, 0.25),
            (4096, 5.0, 0.1, 0.25), // 93 ms
            (16_384, 5.0, 0.35, 0.8),
            // One of 10 s, at the start: 2 s after it at most.
            (441_000, 1.0, 0.9, 1.1),
        ] {
            let s = stays(block, secs);
            assert!((least..most).contains(&s), "{block}: {s}");
        }
    }

    /// The peak falls 20 dB a second; the host back, the levels are its own
    /// at once.
    #[test]
    fn the_peak_falls_and_comes_back() {
        let shared = Shared::default();
        let mut live = Live::new(&shared);
        shared.publish(64, (0.25, 0.25), 1.0, None);
        assert_eq!(live.read(&shared, DT).in_peak, 1.0);
        for _ in 0..72 {
            live.read(&shared, DT);
        }
        // 1.2 s without a block, one of them falling.
        let peak = 20.0 * live.read(&shared, 0.0).in_peak.log10();
        assert!((peak + 20.0).abs() < 1.0, "{peak}");
        for _ in 0..600 {
            live.read(&shared, DT);
        }
        assert!(live.read(&shared, DT).in_peak < 1e-6);
        shared.publish(64, (0.25, 0.25), 0.5, None);
        let back = live.read(&shared, DT);
        assert_eq!((back.in_rms, back.in_peak), (0.25, 0.5));
    }

    /// What was published before the window opened is not shown, until the
    /// host's next block.
    #[test]
    fn nothing_old_in_a_new_window() {
        let shared = Shared::default();
        let note = Reading {
            freq_hz: 82.4,
            clarity: 1.0,
        };
        shared.publish(64, (0.25, 0.25), 0.5, Some(note));
        let mut live = Live::new(&shared);
        for _ in 0..60 {
            assert_eq!(live.read(&shared, DT), Levels::default());
        }
        shared.publish(64, (0.25, 0.25), 0.5, Some(note));
        assert_eq!(live.read(&shared, DT).tuner_hz, 82.4);
    }

    /// Before the host's first block, what is published is shown.
    #[test]
    fn nothing_to_stop_before_the_first_block() {
        let shared = Shared::default();
        shared.in_rms.store(0.25);
        let mut live = Live::new(&shared);
        for _ in 0..60 {
            assert_eq!(live.read(&shared, DT).in_rms, 0.25);
        }
    }
}
