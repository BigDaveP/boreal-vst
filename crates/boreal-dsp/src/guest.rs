//! Pedals that come from outside the program: L'atelier's, made of blocks.
//!
//! The chain has [`GUESTS`] seats for them. A pedal is built on another
//! thread and left at the [`Door`]; the audio thread takes it from there, and
//! leaves there the one it replaces, so that it never allocates, frees or
//! waits. A pedal that takes the seat of another fades in over it: a change
//! made while the guitar plays does not click.

use crate::util::Smoother;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Pedals from outside that a board can hold.
pub const GUESTS: usize = 8;
/// Their knobs, then the screws inside them.
pub const VALUES: usize = 16;
/// From a pedal to the one that takes its seat.
const SWAP_MS: f32 = 12.0;

/// A stereo pedal that the chain knows nothing about.
pub trait Guest: Send {
    /// Off the audio thread: allocates everything.
    fn prepare(&mut self, sample_rate: f32, max_block: usize);
    /// Clears the state; the knobs jump to where they were last put.
    fn reset(&mut self);
    /// The knob or screw `i`, 0 to 10; one it does not have is ignored.
    fn set(&mut self, i: usize, v: f32);
    /// `side`: 0 is the left, and the only one before the amp.
    fn process(&mut self, side: usize, buf: &mut [f32]);
    /// Added latency, samples.
    fn latency(&self) -> usize;
}

/// How a guest is set. Its knobs are 0 to 10.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GuestSettings {
    pub on: bool,
    pub values: [f32; VALUES],
}

impl Default for GuestSettings {
    fn default() -> Self {
        Self {
            on: true,
            values: [5.0; VALUES],
        }
    }
}

/// A guest with the wait of its dry signal, allocated together.
struct Seated {
    guest: Box<dyn Guest>,
    dry: [Vec<f32>; 2],
    at: [usize; 2],
}

impl Seated {
    fn new(guest: Box<dyn Guest>) -> Self {
        Self {
            guest,
            dry: Default::default(),
            at: [0; 2],
        }
    }

    fn prepare(&mut self, sample_rate: f32, max_block: usize) {
        self.guest.prepare(sample_rate, max_block);
        let latency = self.guest.latency();
        self.dry = std::array::from_fn(|_| vec![0.0; latency]);
        self.at = [0; 2];
    }

    fn reset(&mut self) {
        self.guest.reset();
        self.dry.iter_mut().for_each(|d| d.fill(0.0));
        self.at = [0; 2];
    }

    fn set(&mut self, values: &[f32; VALUES]) {
        for (i, v) in values.iter().enumerate() {
            self.guest.set(i, *v);
        }
    }

    /// The pedal over `buf`, crossfaded with its dry input by `mix`.
    fn process(&mut self, side: usize, buf: &mut [f32], dry: &mut [f32], mut mix: Smoother) {
        dry.copy_from_slice(buf);
        self.guest.process(side, buf);
        let (line, at) = (&mut self.dry[side], &mut self.at[side]);
        for (y, x) in buf.iter_mut().zip(dry.iter_mut()) {
            if !line.is_empty() {
                std::mem::swap(x, &mut line[*at]);
                *at = (*at + 1) % line.len();
            }
            let m = mix.next();
            *y = *x + m * (*y - *x);
        }
    }
}

#[derive(Default)]
struct Mail {
    coming: Option<Seated>,
    gone: Option<Seated>,
}

struct Mails {
    /// What the chain was prepared for, once it was.
    host: Option<(f32, usize)>,
    seats: [Mail; GUESTS],
}

/// Where the pedals are handed to the audio thread, which never waits for it.
pub struct Door(Mutex<Mails>);

impl Default for Door {
    fn default() -> Self {
        let door = Self(Mutex::new(Mails {
            host: None,
            seats: Default::default(),
        }));
        // On some systems the first lock allocates: not on the audio thread.
        drop(door.wait());
        door
    }
}

impl std::fmt::Debug for Door {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Door")
    }
}

impl Door {
    fn wait(&self) -> MutexGuard<'_, Mails> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Off the audio thread: `guest` takes the seat `seat` as soon as the
    /// audio thread comes by.
    pub fn send(&self, seat: usize, guest: Box<dyn Guest>) {
        if seat >= GUESTS {
            return;
        }
        let mut seated = Seated::new(guest);
        // The rate is read and the pedal left under one lock: it cannot
        // change in between.
        let mut mails = self.wait();
        if let Some((rate, block)) = mails.host {
            seated.prepare(rate, block);
        }
        let mail = &mut mails.seats[seat];
        let old = (mail.coming.replace(seated), mail.gone.take());
        drop(mails);
        drop(old);
    }
}

/// One of the chain's seats.
#[derive(Default)]
struct Seat {
    now: Option<Seated>,
    /// The one it replaces, for the time of the fade, then until it can be
    /// left at the door.
    old: Option<Seated>,
}

/// The chain's side of the door.
pub(crate) struct Guests {
    door: std::sync::Arc<Door>,
    seats: [Seat; GUESTS],
    mix: [Smoother; GUESTS],
    /// 0 when a pedal has just taken a seat, 1 once it is heard alone.
    swap: [Smoother; GUESTS],
    settings: [GuestSettings; GUESTS],
    before: Vec<f32>,
}

fn level(on: bool) -> f32 {
    if on { 1.0 } else { 0.0 }
}

impl Guests {
    pub fn new(door: std::sync::Arc<Door>, fade_ms: f32) -> Self {
        Self {
            door,
            seats: Default::default(),
            mix: std::array::from_fn(|_| Smoother::new(fade_ms)),
            swap: std::array::from_fn(|_| Smoother::new(SWAP_MS)),
            settings: [GuestSettings::default(); GUESTS],
            before: Vec::new(),
        }
    }

    pub fn set(&mut self, settings: &[GuestSettings; GUESTS]) {
        self.settings = *settings;
        for (k, s) in settings.iter().enumerate() {
            if let Some(now) = &mut self.seats[k].now {
                now.set(&s.values);
            }
            self.mix[k].set_target(level(s.on));
        }
    }

    /// Off the audio thread: takes everyone in, for this rate.
    pub fn prepare(&mut self, sample_rate: f32, max_block: usize) {
        let mut mails = self.door.wait();
        mails.host = Some((sample_rate, max_block));
        for (seat, mail) in self.seats.iter_mut().zip(&mut mails.seats) {
            if let Some(coming) = mail.coming.take() {
                seat.now = Some(coming);
            }
            seat.old = None;
            mail.gone = None;
        }
        drop(mails);
        self.before = vec![0.0; max_block];
        for (k, seat) in self.seats.iter_mut().enumerate() {
            if let Some(now) = &mut seat.now {
                now.set(&self.settings[k].values);
                now.prepare(sample_rate, max_block);
            }
            self.mix[k].prepare(sample_rate);
            self.mix[k].snap(level(self.settings[k].on));
            self.swap[k].prepare(sample_rate);
            self.swap[k].snap(1.0);
        }
    }

    /// Audio thread, once per block: whoever is at the door, unless it is
    /// being used, in which case the next block will do.
    pub fn welcome(&mut self) {
        let Ok(mut mails) = self.door.0.try_lock() else {
            return;
        };
        for (k, (seat, mail)) in self.seats.iter_mut().zip(&mut mails.seats).enumerate() {
            if self.swap[k].settled() && mail.gone.is_none() {
                mail.gone = seat.old.take();
            }
            if seat.old.is_some() {
                continue;
            }
            let Some(mut coming) = mail.coming.take() else {
                continue;
            };
            // It has not played yet: its knobs jump there.
            coming.set(&self.settings[k].values);
            seat.old = seat.now.replace(coming);
            self.swap[k].snap(0.0);
            self.swap[k].set_target(1.0);
        }
    }

    pub fn reset(&mut self) {
        for (k, seat) in self.seats.iter_mut().enumerate() {
            if let Some(now) = &mut seat.now {
                now.reset();
            }
            self.mix[k].snap(level(self.settings[k].on));
            self.swap[k].snap(1.0);
        }
    }

    /// The pedal in the seat `k`, over one side before the amp or both after
    /// it. An empty seat lets the sound through.
    pub fn process(&mut self, k: usize, sides: &mut [&mut [f32]], dry: &mut [f32]) {
        let Some(n) = sides.first().map(|s| s.len()) else {
            return;
        };
        let (seat, mix, swap) = (&mut self.seats[k], self.mix[k], self.swap[k]);
        for (side, buf) in sides.iter_mut().enumerate() {
            let before = &mut self.before[..n];
            let swapping = !swap.settled();
            if swapping {
                before.copy_from_slice(buf);
            }
            if let Some(now) = &mut seat.now {
                now.process(side, buf, dry, mix);
            }
            if swapping {
                if let Some(old) = &mut seat.old {
                    old.process(side, before, dry, mix);
                }
                let mut swap = swap;
                for (y, x) in buf.iter_mut().zip(before.iter()) {
                    *y = x + swap.next() * (*y - x);
                }
            }
        }
        for s in [&mut self.mix[k], &mut self.swap[k]] {
            for _ in 0..n {
                if s.settled() {
                    break;
                }
                s.next();
            }
        }
    }

    pub fn latency(&self, k: usize) -> usize {
        self.seats[k].now.as_ref().map_or(0, |s| s.guest.latency())
    }
}
