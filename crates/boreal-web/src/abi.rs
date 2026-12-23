//! Every call works on the one bench made by `start`; before it, they do
//! nothing. A page has one thread for the sound, and only it calls this.

use super::{BLOCK, Bench, Side};
use boreal_dsp::amp::ForgeSettings;
use std::cell::RefCell;

#[derive(Default)]
struct Page {
    bench: Option<Box<Bench>>,
    /// Texts and lists from the page, and to it.
    mail: Vec<u8>,
    numbers: Vec<f32>,
}

thread_local! {
    static PAGE: RefCell<Page> = RefCell::default();
}

fn with<T: Default>(f: impl FnOnce(&mut Bench, &mut Vec<u8>, &mut Vec<f32>) -> T) -> T {
    PAGE.with_borrow_mut(|p| match &mut p.bench {
        Some(b) => f(b, &mut p.mail, &mut p.numbers),
        None => T::default(),
    })
}

fn side(i: u32) -> Side {
    if i == 1 { Side::Original } else { Side::Edited }
}

#[unsafe(no_mangle)]
pub extern "C" fn start(sample_rate: f32) {
    PAGE.with_borrow_mut(|p| {
        p.bench = Some(Box::new(Bench::new(sample_rate)));
        p.numbers = vec![0.0; 1_024];
    });
}

/// Where to write a text of `len` bytes, before a call that reads one.
#[unsafe(no_mangle)]
pub extern "C" fn mail(len: usize) -> *mut u8 {
    PAGE.with_borrow_mut(|p| {
        p.mail.clear();
        p.mail.resize(len, 0);
        p.mail.as_mut_ptr()
    })
}

/// Where the lists are: 1024 numbers.
#[unsafe(no_mangle)]
pub extern "C" fn numbers() -> *mut f32 {
    with(|_, _, n| n.as_mut_ptr() as usize) as *mut f32
}

/// Loads the pedal file in `mail`, with the first `knobs` of `numbers` as its
/// knobs. 0, or the length of the reason, left at `mail_at`.
#[unsafe(no_mangle)]
pub extern "C" fn load(to: u32, knobs: usize) -> usize {
    with(|b, mail, n| {
        let file = String::from_utf8_lossy(mail).into_owned();
        match b.load(side(to), &file, &n[..knobs.min(n.len())]) {
            Ok(()) => 0,
            Err(e) => {
                *mail = e.into_bytes();
                mail.len()
            }
        }
    })
}

/// Where the last text is.
#[unsafe(no_mangle)]
pub extern "C" fn mail_at() -> *const u8 {
    PAGE.with_borrow(|p| p.mail.as_ptr())
}

/// The list of blocks, as JSON; its length, the text being at `mail_at`.
#[unsafe(no_mangle)]
pub extern "C" fn blocks() -> usize {
    PAGE.with_borrow_mut(|p| {
        p.mail = serde_json::to_vec(boreal_blocks::BLOCKS).unwrap_or_default();
        p.mail.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn knob(of: u32, i: usize, v: f32) {
    with(|b, _, _| b.knob(side(of), i, v));
}

#[unsafe(no_mangle)]
pub extern "C" fn listen(to: u32) {
    with(|b, _, _| b.listen(side(to)));
}

#[unsafe(no_mangle)]
pub extern "C" fn pedal(on: u32, after: u32) {
    with(|b, _, _| {
        b.pedal_on(on != 0);
        b.set_after(after != 0);
    });
}

/// FORGE, on or off, on `channel` 1 to 3 at `gain` 0 to 10.
#[unsafe(no_mangle)]
pub extern "C" fn amp(on: u32, channel: u32, gain: f32) {
    with(|b, _, _| {
        let mut s = ForgeSettings::default();
        s.channel = channel.clamp(1, 3) as _;
        s.ch[s.channel as usize - 1].gain = gain;
        b.set_amp(on != 0, &s);
    });
}

/// FORGE with its whole front, from `numbers`: on or off, the channel 1 to 3, then
/// that channel's gain, bass, mid, treble, presence and master, the resonance, all 0
/// to 10, the equalizer on or off, and its five bands in dB.
#[unsafe(no_mangle)]
pub extern "C" fn amp_front() {
    with(|b, _, n| {
        let mut s = ForgeSettings::default();
        s.channel = n[1].clamp(1.0, 3.0) as _;
        let c = &mut s.ch[s.channel as usize - 1];
        for (to, v) in [
            &mut c.gain,
            &mut c.bass,
            &mut c.mid,
            &mut c.treble,
            &mut c.presence,
            &mut c.master,
            &mut s.resonance,
        ]
        .into_iter()
        .zip(&n[2..])
        {
            *to = v.clamp(0.0, 10.0);
        }
        s.geq_on = n[9] != 0.0;
        s.geq_db.copy_from_slice(&n[10..15]);
        b.set_amp(n[0] != 0.0, &s);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn volume(v: f32) {
    with(|b, _, _| b.set_volume(v));
}

#[unsafe(no_mangle)]
pub extern "C" fn input() -> *mut f32 {
    with(|b, _, _| b.input.as_mut_ptr() as usize) as *mut f32
}

#[unsafe(no_mangle)]
pub extern "C" fn output(right: u32) -> *const f32 {
    with(|b, _, _| b.output[usize::from(right != 0)].as_ptr() as usize) as *const f32
}

/// The last samples out of a pedal, before the amp.
#[unsafe(no_mangle)]
pub extern "C" fn pedal_out(of: u32) -> *const f32 {
    with(|b, _, _| b.pedal_out(side(of)).as_ptr() as usize) as *const f32
}

#[unsafe(no_mangle)]
pub extern "C" fn process(n: usize) {
    with(|b, _, _| b.process(n.min(BLOCK)));
}

/// The peak out of each block since the last call, in `numbers`.
#[unsafe(no_mangle)]
pub extern "C" fn peaks(count: usize) {
    with(|b, _, n| {
        if let Some(p) = b.edited() {
            for (i, v) in n.iter_mut().enumerate().take(count) {
                *v = p.take_peak(i);
            }
        }
    });
}

/// What filter `i` does to each of the first `count` frequencies of
/// `numbers`: they become decibels.
#[unsafe(no_mangle)]
pub extern "C" fn response(i: usize, count: usize) {
    with(|b, _, n| {
        if let Some(p) = b.newest() {
            n.iter_mut()
                .take(count)
                .for_each(|v| *v = p.response_db(i, *v));
        }
    });
}

/// What clip `i` gives for each of the first `count` inputs of `numbers`.
#[unsafe(no_mangle)]
pub extern "C" fn transfer(i: usize, count: usize) {
    with(|b, _, n| {
        if let Some(p) = b.newest() {
            n.iter_mut()
                .take(count)
                .for_each(|v| *v = p.transfer(i, *v));
        }
    });
}
