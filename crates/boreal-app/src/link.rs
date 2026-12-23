//! From the input's callback to the output's. They come at their own pace,
//! with blocks of their own sizes, and two cards never agree on what a
//! second is. The guitar waits here, for as short as it can.

use rtrb::{Consumer, Producer, RingBuffer};
use std::f64::consts::PI;

/// The guitar's channels, or twice the same.
pub type Frame = [f32; 2];

/// How many input samples make one, and the samples of delay this costs.
const TAPS: usize = 16;
pub const DELAY: usize = TAPS / 2;
/// Places between two samples the filter is worked out for.
const PLACES: usize = 256;

/// How much faster than its own rate the input is ever read, to catch up:
/// a few cents, which nobody hears.
const HASTE: f64 = 0.001;

/// What goes in the first comes out of the second, `ratio`
/// input samples for one of the output, which goes at `rate`. `one_clock`:
/// both ways of one driver, whose blocks come together.
pub fn link(rate: u32, ratio: f64, one_clock: bool) -> (Producer<Frame>, Reader) {
    // Half a second: far more than ever waits there.
    let (producer, consumer) = RingBuffer::new((f64::from(rate) * ratio / 2.0) as usize);
    let reader = Reader {
        consumer,
        filter: filter(ratio),
        past: [[0.0; 2]; TAPS],
        between: 0.0,
        ratio,
        rate: f64::from(rate),
        one_clock,
        need: 0,
        blocks: Blocks::default(),
        playing: false,
        usual: Usual::default(),
        haste: 0.0,
    };
    (producer, reader)
}

/// The output's end of the link.
pub struct Reader {
    consumer: Consumer<Frame>,
    /// For each place between two samples, the weight of the [`TAPS`]
    /// around it.
    filter: Vec<[f32; TAPS]>,
    /// The last samples read, the oldest first.
    past: [Frame; TAPS],
    /// Where the next sample is after the middle of `past`, 0..1.
    between: f64,
    ratio: f64,
    rate: f64,
    /// What must wait before it plays: it grows each time that was not
    /// enough.
    need: usize,
    one_clock: bool,
    blocks: Blocks,
    playing: bool,
    usual: Usual,
    haste: f64,
}

/// How the blocks of both ends come, watched before the sound starts.
#[derive(Default)]
struct Blocks {
    /// When the input's first came, seconds.
    first: Option<f64>,
    /// What waited at the last look, and the input's largest block.
    waited: usize,
    largest: usize,
    /// What the output would have taken since.
    taken: i64,
    /// The least that would have waited.
    least: i64,
}

/// The blocks are left to settle until the first, and watched until the
/// second, seconds after the first one.
const SETTLE: f64 = 0.05;
const WATCH: f64 = 0.2;
/// The cuts of the first moment, while it learns, are not worth telling.
const LEARN: f64 = 2.0;

/// How much usually waits when the output calls.
#[derive(Default)]
struct Usual {
    now: f64,
    /// Seconds it was measured for.
    since: f64,
    /// Where it settled.
    settled: Option<f64>,
}

impl Reader {
    /// The next samples, `now` in seconds; `false` when there were not
    /// enough of them, and `out` is silent.
    pub fn read(&mut self, out: &mut [Frame], now: f64) -> bool {
        // Exactly what the loop below takes.
        let step = self.ratio * (1.0 + self.haste);
        let wants = (self.between + out.len() as f64 * step + 1e-6) as usize;
        let mut waiting = self.consumer.slots();
        if !self.playing {
            if !self.ready(waiting, wants, now) {
                out.fill([0.0; 2]);
                // Silence was already playing: nothing is cut.
                return true;
            }
            // What piled up while the card opened would only be late.
            while waiting > self.need {
                let _ = self.consumer.pop();
                waiting -= 1;
            }
            self.playing = true;
            self.usual = Usual::default();
            self.haste = 0.0;
        } else if waiting < wants {
            self.playing = false;
            let most = (self.rate * self.ratio * 0.1) as usize;
            self.need = (self.need + wants / 4 + 1).min(most.max(wants));
            out.fill([0.0; 2]);
            return self.blocks.first.is_some_and(|first| now - first < LEARN);
        }
        self.keep_pace(waiting, out.len());
        let step = self.ratio * (1.0 + self.haste);
        for frame in out {
            *frame = self.at_place();
            self.between += step;
            while self.between >= 1.0 {
                self.between -= 1.0;
                let next = self.consumer.pop().unwrap_or_default();
                self.past.rotate_left(1);
                self.past[TAPS - 1] = next;
            }
        }
        true
    }

    /// Samples of the input that usually wait, those of this block included.
    pub fn waiting(&self) -> f64 {
        self.usual.now
    }

    /// Whether the sound can start, with `waiting` samples there and
    /// `wants` for this block. The first time, what both ends did until
    /// `now` says how much must wait.
    fn ready(&mut self, waiting: usize, wants: usize, now: f64) -> bool {
        if self.need == 0 {
            if waiting == 0 {
                return false;
            }
            let blocks = &mut self.blocks;
            let since = now - *blocks.first.get_or_insert(now);
            let came = waiting - blocks.waited;
            blocks.waited = waiting;
            if since < SETTLE {
                (blocks.least, blocks.taken) = (waiting as i64, wants as i64);
                return false;
            }
            let left = waiting as i64 - blocks.taken;
            blocks.least = blocks.least.min(left);
            blocks.taken += wants as i64;
            blocks.largest = blocks.largest.max(came);
            if since < WATCH {
                return false;
            }
            // As much above the least as now; and a block more when the two
            // clocks will slide past each other.
            let slide = if self.one_clock { 0 } else { blocks.largest };
            self.need = wants + (left - blocks.least) as usize + slide;
        }
        waiting >= self.need.max(wants)
    }

    /// `waiting` samples are there for a block of `n`. If that is not as
    /// usual, the two cards do not have the same second, and the input
    /// is read a hair faster or slower until it is as it was.
    fn keep_pace(&mut self, waiting: usize, n: usize) {
        let usual = &mut self.usual;
        let time = n as f64 / self.rate;
        usual.since += time;
        // An average at first, then over the last second.
        let share = (time / usual.since.min(1.0)).min(1.0);
        usual.now += (waiting as f64 - usual.now) * share;
        let Some(settled) = usual.settled else {
            if usual.since > 2.0 {
                usual.settled = Some(usual.now);
            }
            return;
        };
        let more = usual.now - settled;
        let margin = (n as f64 * self.ratio / 16.0).max(8.0);
        if more.abs() > margin {
            self.haste = HASTE.copysign(more);
        } else if more * self.haste <= 0.0 {
            self.haste = 0.0;
        }
    }

    /// The input at the place [`between`](Self::between).
    fn at_place(&self) -> Frame {
        if self.between == 0.0 && self.ratio <= 1.0 {
            // On a sample: that one, as it is.
            return self.past[TAPS / 2 - 1];
        }
        let place = self.between * PLACES as f64;
        let i = (place as usize).min(PLACES - 1);
        let part = (place - i as f64) as f32;
        let (a, b) = (&self.filter[i], &self.filter[i + 1]);
        let mut sum = [0.0; 2];
        for ((x, a), b) in self.past.iter().zip(a).zip(b) {
            let w = a + (b - a) * part;
            sum[0] += x[0] * w;
            sum[1] += x[1] * w;
        }
        sum
    }
}

/// A windowed sine: what is under both cards' limits goes through.
fn filter(ratio: f64) -> Vec<[f32; TAPS]> {
    let limit = (1.0 / ratio).min(1.0);
    let half = (TAPS / 2) as f64;
    (0..=PLACES)
        .map(|place| {
            let between = place as f64 / PLACES as f64;
            let w: [f64; TAPS] = std::array::from_fn(|i| {
                let x = i as f64 - (half - 1.0) - between;
                let sine = if x.abs() < 1e-9 {
                    limit
                } else {
                    (PI * limit * x).sin() / (PI * x)
                };
                let edge = (x / half).clamp(-1.0, 1.0);
                sine * (0.42 + 0.5 * (PI * edge).cos() + 0.08 * (2.0 * PI * edge).cos())
            });
            let sum: f64 = w.iter().sum();
            w.map(|w| (w / sum) as f32)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two cards side by side: the input gives a sine of `hz` in blocks of
    /// `give` at `from`, the output takes blocks of `take` at `to`, for
    /// `seconds`. `ratio` is what the link believes. The sound, and how
    /// many times it was cut.
    fn play(
        (from, give): (f64, usize),
        (to, take): (f64, usize),
        ratio: f64,
        seconds: f64,
        one_clock: bool,
    ) -> (Vec<f32>, usize, Reader) {
        let (mut producer, mut reader) = link(to.round() as u32, ratio, one_clock);
        let (mut given, mut out, mut cuts) = (0_usize, Vec::new(), 0);
        let mut block = vec![[0.0; 2]; take];
        while out.len() < (seconds * to) as usize {
            let now = (out.len() + take) as f64 / to;
            while (given + give) as f64 / from <= now {
                for _ in 0..give {
                    let t = given as f64 / from;
                    let x = (2.0 * PI * 1000.0 * t).sin() as f32;
                    let _ = producer.push([x, -x]);
                    given += 1;
                }
            }
            cuts += usize::from(!reader.read(&mut block, now));
            out.extend(block.iter().map(|f| f[0]));
        }
        (out, cuts, reader)
    }

    /// How far `sound`, at `rate`, is from a pure sine around 1 kHz, dB: the
    /// error of the best second-order recurrence.
    fn dirt(sound: &[f32]) -> f64 {
        let (mut num, mut den) = (0.0, 0.0);
        for w in sound.windows(3) {
            let [a, b, c] = [w[0], w[1], w[2]].map(f64::from);
            num += (a + c) * b;
            den += b * b;
        }
        let k = num / den;
        let error: f64 = sound
            .windows(3)
            .map(|w| (f64::from(w[0]) + f64::from(w[2]) - k * f64::from(w[1])).powi(2))
            .sum();
        10.0 * (error / den).log10()
    }

    #[test]
    fn one_card_is_not_touched() {
        let (out, cuts, reader) = play((48_000.0, 128), (48_000.0, 128), 1.0, 5.0, true);
        assert_eq!(cuts, 0);
        assert_eq!((reader.between, reader.haste), (0.0, 0.0));
        let start = out.iter().position(|x| *x != 0.0).unwrap();
        let first = (0..48)
            .min_by_key(|i| {
                let sine = |i: usize| (2.0 * PI * i as f64 / 48.0).sin() as f32;
                let off = |k: usize| (sine(i + k) - out[start + k]).abs();
                ((off(0) + off(1)) * 1e6) as u64
            })
            .unwrap();
        for (i, x) in out[start..].iter().enumerate() {
            // It starts somewhere in the sine, of 48 samples.
            let t = (i + first) as f64 / 48_000.0;
            let want = (2.0 * PI * 1000.0 * t).sin() as f32;
            assert!((x - want).abs() < 1e-5, "sample {i}: {x} for {want}");
        }
        // One block waits, which is played at once.
        assert_eq!(reader.waiting().round(), 128.0);
    }

    #[test]
    fn two_cards_drift_without_a_cut() {
        for drift in [1.0002, 0.9998] {
            for give in [128, 480] {
                let (out, cuts, reader) =
                    play((48_000.0 * drift, give), (48_000.0, 128), 1.0, 60.0, false);
                assert_eq!(cuts, 0, "blocks of {give}, {drift}");
                assert!(
                    reader.waiting() < give as f64 * 3.0 + 128.0,
                    "{}",
                    reader.waiting()
                );
                let end = &out[out.len() - 48_000..];
                assert!(dirt(end) < -80.0, "{} dB", dirt(end));
            }
        }
    }

    /// An output that asks for four blocks at once.
    #[test]
    fn an_output_in_bursts() {
        let (mut producer, mut reader) = link(48_000, 1.0, true);
        let mut out = [[0.0; 2]; 128];
        for i in 0..2000 {
            for _ in 0..512 {
                let _ = producer.push([1.0; 2]);
            }
            let now = f64::from(i) * 512.0 / 48_000.0;
            for _ in 0..4 {
                assert!(reader.read(&mut out, now));
            }
        }
        assert!(reader.waiting() < 512.0, "{}", reader.waiting());
        assert_eq!(out, [[1.0; 2]; 128]);
    }

    #[test]
    fn two_rates_meet() {
        for (from, to) in [(44_100.0, 48_000.0), (48_000.0, 44_100.0)] {
            let (out, cuts, _) = play((from, 441), (to, 256), from / to, 10.0, false);
            assert_eq!(cuts, 0);
            let end = &out[out.len() - 48_000..];
            assert!(dirt(end) < -75.0, "{} dB", dirt(end));
            let loud = end.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
            assert!((loud - 1.0).abs() < 0.02, "{loud}");
        }
    }

    #[test]
    fn an_input_that_stops_is_silence() {
        let (mut producer, mut reader) = link(48_000, 1.0, true);
        let mut out = [[0.0; 2]; 64];
        for i in 0..400 {
            for _ in 0..64 {
                producer.push([1.0; 2]).unwrap();
            }
            assert!(reader.read(&mut out, f64::from(i) * 64.0 / 48_000.0));
        }
        assert_eq!(out, [[1.0; 2]; 64]);
        assert!(!reader.read(&mut out, 9.0), "one cut");
        assert_eq!(out, [[0.0; 2]; 64]);
        assert!(reader.read(&mut out, 9.1), "then plain silence");
        assert_eq!(out, [[0.0; 2]; 64]);
    }
}
