//! The sound card, opened and watched by a thread of its own: opening one
//! can take seconds, which the window must not wait for.

use crate::choice::{self, Card, Choice, Way};
use crate::link::{self, Frame, Reader, link};
use boreal_gui::audio::{AudioAsk, AudioDesk, AudioState, AudioStatus, AudioTrouble};
use boreal_gui::settings::write_atomically;
use boreal_plugin::standalone::{Engine, Session};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BufferSize, Data, ErrorKind, FromSample, Host, HostId, I24, Sample, SampleFormat, SizedSample,
    Stream, StreamConfig,
};
use rtrb::Producer;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How often the window is told how it goes.
const TICK: Duration = Duration::from_millis(250);
/// How often what is played is saved, if it changed: a crash loses no more.
const SAVE_EVERY: Duration = Duration::from_secs(5);
/// How often a card that went away is looked for.
const LOOK_EVERY: Duration = Duration::from_secs(3);
/// The most that the engine plays at once.
const CHUNK: usize = 256;

enum Message {
    Ask(AudioAsk),
    /// The card opened the `0`th time stopped.
    Stopped(u32, AudioTrouble),
    Quit,
}

/// The window's end.
pub struct Desk {
    state: Arc<RwLock<Arc<AudioState>>>,
    tell: Mutex<Sender<Message>>,
}

impl AudioDesk for Desk {
    fn state(&self) -> Arc<AudioState> {
        let state = self.state.read().unwrap_or_else(|e| e.into_inner());
        state.clone()
    }

    fn ask(&self, ask: AudioAsk) {
        self.send(Message::Ask(ask));
    }
}

impl Desk {
    fn send(&self, message: Message) {
        let tell = self.tell.lock().unwrap_or_else(|e| e.into_inner());
        // It only fails once the thread has ended, with the application.
        let _ = tell.send(message);
    }
}

/// Where what lasts from one launch to the next is kept.
#[derive(Clone)]
pub struct Files {
    pub choice: PathBuf,
    pub session: PathBuf,
}

/// The thread; dropped, it closes the card and saves.
pub struct Playing {
    pub desk: Arc<Desk>,
    thread: Option<JoinHandle<()>>,
}

impl Playing {
    /// Plays `engine` on the card that `files` name.
    pub fn start(engine: Engine, files: Option<Files>) -> Self {
        let (tell, told) = channel();
        let desk = Arc::new(Desk {
            state: Arc::default(),
            tell: Mutex::new(tell.clone()),
        });
        let choice = files.as_ref().map(|f| Choice::load(&f.choice));
        let choice = choice.unwrap_or_default();
        // Known before the window opens: it then asks for the guitar.
        if choice.input.is_none() {
            *desk.state.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(AudioState {
                status: AudioStatus::NoInput,
                ..AudioState::default()
            });
        }
        let state = desk.state.clone();
        let thread = std::thread::Builder::new().name("sound card".into());
        let thread = thread.spawn(move || {
            let session = engine.session();
            Worker {
                saved: session.save(),
                session,
                engine: Arc::new(Mutex::new(engine)),
                files,
                choice,
                state,
                tell,
                cards: Cards::default(),
                open: None,
                opened: 0,
                trouble: None,
                looked: Instant::now(),
            }
            .run(&told);
        });
        Self {
            desk,
            thread: thread.ok(),
        }
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        self.desk.send(Message::Quit);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[derive(Default)]
struct Cards {
    systems: Vec<HostId>,
    system: usize,
    inputs: Vec<Card>,
    outputs: Vec<Card>,
    /// The system's own output, among `outputs`.
    usual: Option<usize>,
}

/// The card while it plays.
struct Open {
    /// Dropped first to last: the input, then the output.
    _streams: (Option<Stream>, Stream),
    live: Arc<Live>,
    rate: u32,
    buffer: u32,
    channels: u16,
    heard: bool,
}

/// What the callbacks tell.
#[derive(Default)]
struct Live {
    cuts: AtomicU32,
    /// From the string to the sound, samples at the output's rate.
    delay: AtomicU32,
}

struct Worker {
    engine: Arc<Mutex<Engine>>,
    session: Session,
    saved: String,
    files: Option<Files>,
    choice: Choice,
    state: Arc<RwLock<Arc<AudioState>>>,
    tell: Sender<Message>,
    cards: Cards,
    open: Option<Open>,
    /// How many times a card was opened: what an older one says is over.
    opened: u32,
    trouble: Option<AudioTrouble>,
    looked: Instant,
}

impl Worker {
    fn run(&mut self, told: &Receiver<Message>) {
        self.look();
        self.reopen();
        let mut kept = Instant::now();
        loop {
            self.show();
            match told.recv_timeout(TICK) {
                Ok(Message::Ask(ask)) => self.asked(ask),
                Ok(Message::Stopped(which, trouble)) if which == self.opened => {
                    self.open = None;
                    self.trouble = Some(trouble);
                    self.looked = Instant::now();
                }
                Ok(Message::Stopped(..)) => {}
                Ok(Message::Quit) | Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
            let gone = self.trouble == Some(AudioTrouble::Gone);
            if gone && self.looked.elapsed() > LOOK_EVERY {
                self.look();
                self.reopen();
            }
            if kept.elapsed() > SAVE_EVERY {
                self.keep();
                kept = Instant::now();
            }
        }
        self.open = None;
        self.keep();
    }

    /// Saves what is played, if it changed.
    fn keep(&mut self) {
        let Some(files) = &self.files else { return };
        let now = self.session.save();
        if now != self.saved && write_atomically(&files.session, now.as_bytes()).is_ok() {
            self.saved = now;
        }
    }

    fn asked(&mut self, ask: AudioAsk) {
        let shown = self.shown();
        let choice = &mut self.choice;
        let id = |cards: &[Card], i: usize| cards.get(i).map(|c| c.id.clone());
        match ask {
            AudioAsk::System(i) => {
                let Some(system) = self.cards.systems.get(i) else {
                    return;
                };
                *choice = Choice {
                    system: system.to_string(),
                    ..Choice::default()
                };
                self.look();
            }
            AudioAsk::Input(None) => choice.input = None,
            AudioAsk::Input(Some(i)) => {
                choice.input = id(&self.cards.inputs, i);
                choice.channel = 0;
            }
            AudioAsk::Channel(first) => choice.channel = first,
            AudioAsk::Output(i) => choice.output = id(&self.cards.outputs, i),
            AudioAsk::Rate(i) => choice.rate = shown.rates.get(i).copied(),
            AudioAsk::Buffer(i) => choice.buffer = shown.buffers.get(i).copied(),
            AudioAsk::Again => self.look(),
        }
        if let Some(files) = &self.files {
            // Kept for this time only if it cannot be saved.
            let _ = self.choice.save(&files.choice);
        }
        self.reopen();
    }

    fn shown(&self) -> Arc<AudioState> {
        let state = self.state.read().unwrap_or_else(|e| e.into_inner());
        state.clone()
    }

    fn put(&self, new: AudioState) {
        let mut state = self.state.write().unwrap_or_else(|e| e.into_inner());
        if **state != new {
            *state = Arc::new(new);
        }
    }

    // -------------------------------------------------------------- cards

    /// Finds the cards there are. An ASIO driver only answers while no other
    /// plays, so the sound stops first.
    fn look(&mut self) {
        self.open = None;
        self.looked = Instant::now();
        let systems = cpal::available_hosts();
        let own = cpal::default_host().id();
        let named = |id: &HostId| id.to_string() == self.choice.system;
        let system = systems.iter().position(named);
        let system = system.or_else(|| systems.iter().position(|id| *id == own));
        let mut cards = Cards {
            system: system.unwrap_or(0),
            systems,
            ..Cards::default()
        };
        let id = cards.systems.get(cards.system).copied().unwrap_or(own);
        if let Ok(host) = cpal::host_from_id(id) {
            cards.find(&host);
        }
        self.cards = cards;
    }

    /// The input and the output the player chose. A card that is not there
    /// is not replaced by another: a laptop's microphone would howl.
    fn chosen(&self) -> Result<(Option<usize>, usize), AudioTrouble> {
        let find = |cards: &[Card], id: &str| {
            let at = cards.iter().position(|c| c.id == id);
            at.ok_or(AudioTrouble::Gone)
        };
        let input = self.choice.input.as_deref();
        let input = input.map(|id| find(&self.cards.inputs, id)).transpose()?;
        let output = match (&self.choice.output, input) {
            _ if self.one_card() && input.is_some() => {
                // The driver's other way.
                let id = &self.cards.inputs[input.unwrap_or(0)].id;
                find(&self.cards.outputs, id).map_err(|_| AudioTrouble::NoOutput)?
            }
            (Some(id), _) => find(&self.cards.outputs, id)?,
            (None, _) => self.cards.usual.ok_or(AudioTrouble::NoOutput)?,
        };
        Ok((input, output))
    }

    /// Whether the input and the output are the two ways of one driver.
    fn one_card(&self) -> bool {
        let system = self.cards.systems.get(self.cards.system);
        system.is_some_and(|s| s.to_string().eq_ignore_ascii_case("asio"))
    }

    // --------------------------------------------------------------- state

    /// Tells the window how it goes.
    fn show(&self) {
        let cards = &self.cards;
        let chosen = self.chosen().ok();
        let input = chosen.and_then(|c| c.0);
        let output = chosen.map(|c| c.1);
        let names = |cards: &[Card]| cards.iter().map(|c| c.name.clone()).collect();
        let system = |s: &HostId| s.name().to_owned();
        let mut state = AudioState {
            systems: cards.systems.iter().map(system).collect(),
            system: cards.system,
            one_card: self.one_card(),
            inputs: names(&cards.inputs),
            input,
            outputs: names(&cards.outputs),
            output,
            channel: self.choice.channel,
            ..AudioState::default()
        };
        if let Some(output) = output.map(|i| &cards.outputs[i]) {
            let input = input.map(|i| &cards.inputs[i]);
            state.rates = choice::rates(input, output);
            state.rate = choice::rate(self.choice.rate, &state.rates).unwrap_or(0);
            state.buffers = choice::buffers(input, output, state.rate);
            state.buffer = choice::buffer(self.choice.buffer, &state.buffers);
        }
        if let Some(open) = &self.open {
            (state.rate, state.buffer) = (open.rate, open.buffer);
            state.channels = open.channels;
            state.cuts = open.live.cuts.load(Ordering::Relaxed);
            state.status = if open.heard {
                let samples = open.live.delay.load(Ordering::Relaxed);
                AudioStatus::Playing {
                    delay_ms: samples as f32 * 1000.0 / open.rate as f32,
                }
            } else {
                AudioStatus::NoInput
            };
        }
        if let Some(trouble) = &self.trouble {
            state.status = AudioStatus::Trouble(trouble.clone());
        }
        self.put(state);
    }

    // ------------------------------------------------------------- opening

    /// Opens the card as chosen, in place of the one that plays.
    fn reopen(&mut self) {
        self.open = None;
        self.trouble = None;
        self.put(AudioState {
            status: AudioStatus::Opening,
            ..(*self.shown()).clone()
        });
        self.opened += 1;
        match self.open_card() {
            Ok(open) => self.open = Some(open),
            Err(trouble) => self.trouble = Some(trouble),
        }
        self.looked = Instant::now();
    }

    fn open_card(&self) -> Result<Open, AudioTrouble> {
        let (input, output) = self.chosen()?;
        let input = input.map(|i| &self.cards.inputs[i]);
        let output = &self.cards.outputs[output];
        let unsupported = AudioTrouble::Unsupported;
        let rates = choice::rates(input, output);
        let rate = choice::rate(self.choice.rate, &rates).ok_or(unsupported.clone())?;
        let buffer = choice::buffer(self.choice.buffer, &choice::buffers(input, output, rate));
        let way_out = output.way(rate, true).ok_or(unsupported.clone())?;
        let way_in = match input {
            Some(card) => {
                let own = choice::input_rate(card, rate).ok_or(unsupported.clone())?;
                Some((card, own, card.way(own, false).ok_or(unsupported)?))
            }
            None => None,
        };

        let mono = way_in.is_some_and(|(_, _, way)| way.channels == 1);
        let mut engine = self.engine.lock().unwrap_or_else(|e| e.into_inner());
        engine.prepare(rate as f32, (buffer as usize).max(CHUNK), mono);
        let latency = engine.latency();
        drop(engine);

        let live = Arc::new(Live::default());
        let (mut reader, mut first) = (None, None);
        if let Some((card, own, way)) = way_in {
            let (producer, end) = link(rate, f64::from(own) / f64::from(rate), self.one_card());
            reader = Some(end);
            let last = way.channels.saturating_sub(1);
            let at = self.choice.channel.min(last);
            let pair = [at, (at + 1).min(last)];
            first = Some(self.open_input(card, way, own, buffer, pair, producer)?);
        }
        let player = Player {
            engine: self.engine.clone(),
            reader,
            live: live.clone(),
            // A block of the input fills before it is given.
            before: buffer as usize + link::DELAY + latency,
            since: Instant::now(),
        };
        let last = self.open_output(output, way_out, rate, buffer, player)?;
        if let Some(stream) = &first {
            start(stream)?;
        }
        start(&last)?;
        Ok(Open {
            _streams: (first, last),
            live,
            rate,
            buffer,
            channels: way_in.map_or(0, |(_, _, way)| way.channels),
            heard: way_in.is_some(),
        })
    }

    fn open_input(
        &self,
        card: &Card,
        way: Way,
        rate: u32,
        buffer: u32,
        pair: [u16; 2],
        producer: Producer<Frame>,
    ) -> Result<Stream, AudioTrouble> {
        // Given back by a card that does not take the buffer.
        let producer = Arc::new(Mutex::new(producer));
        with_buffer(buffer, |size| {
            let config = StreamConfig {
                channels: way.channels,
                sample_rate: rate,
                buffer_size: size,
            };
            let producer = producer.clone();
            let wide = usize::from(way.channels);
            let pair = pair.map(usize::from);
            card.device.build_input_stream_raw(
                config,
                way.format,
                move |data: &Data, _: &_| {
                    // Only one stream has it: it never waits.
                    if let Ok(mut to) = producer.try_lock() {
                        take(data, wide, pair, &mut to);
                    }
                },
                self.watch(None),
                None,
            )
        })
    }

    fn open_output(
        &self,
        card: &Card,
        way: Way,
        rate: u32,
        buffer: u32,
        player: Player,
    ) -> Result<Stream, AudioTrouble> {
        let live = player.live.clone();
        let player = Arc::new(Mutex::new(player));
        with_buffer(buffer, |size| {
            let config = StreamConfig {
                channels: way.channels,
                sample_rate: rate,
                buffer_size: size,
            };
            let player = player.clone();
            let wide = usize::from(way.channels);
            card.device.build_output_stream_raw(
                config,
                way.format,
                move |data: &mut Data, _: &_| {
                    if let Ok(mut player) = player.try_lock() {
                        give(data, wide, &mut player);
                    }
                },
                self.watch(Some(live.clone())),
                None,
            )
        })
    }

    /// What a stream calls when something happens to it; `live` counts the
    /// output's cuts.
    fn watch(&self, live: Option<Arc<Live>>) -> impl FnMut(cpal::Error) + Send + 'static {
        let (tell, which) = (self.tell.clone(), self.opened);
        move |error| match error.kind() {
            ErrorKind::Xrun => {
                if let Some(live) = &live {
                    live.cuts.fetch_add(1, Ordering::Relaxed);
                }
            }
            // It goes on.
            ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied => {}
            ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated => {
                let _ = tell.send(Message::Stopped(which, AudioTrouble::Gone));
            }
            _ => {
                let _ = tell.send(Message::Stopped(which, trouble(&error)));
            }
        }
    }
}

impl Cards {
    fn find(&mut self, host: &Host) {
        for device in host.devices().into_iter().flatten() {
            self.inputs.extend(Card::input(&device));
            self.outputs.extend(Card::output(&device));
        }
        choice::tell_apart(&mut self.inputs);
        choice::tell_apart(&mut self.outputs);
        let usual = host.default_output_device().and_then(|d| d.id().ok());
        let usual = usual.map(|id| id.to_string());
        let at = usual.and_then(|id| self.outputs.iter().position(|c| c.id == id));
        self.usual = at.or((!self.outputs.is_empty()).then_some(0));
    }
}

/// Opens with `buffer`, or with the card's own when it does not take that
/// one.
fn with_buffer(
    buffer: u32,
    mut open: impl FnMut(BufferSize) -> Result<Stream, cpal::Error>,
) -> Result<Stream, AudioTrouble> {
    open(BufferSize::Fixed(buffer))
        .or_else(|error| match error.kind() {
            ErrorKind::UnsupportedConfig | ErrorKind::InvalidInput => open(BufferSize::Default),
            _ => Err(error),
        })
        .map_err(|e| trouble(&e))
}

fn start(stream: &Stream) -> Result<(), AudioTrouble> {
    match stream.play() {
        Err(e) if e.kind() != ErrorKind::RealtimeDenied => Err(trouble(&e)),
        _ => Ok(()),
    }
}

fn trouble(error: &cpal::Error) -> AudioTrouble {
    match error.kind() {
        ErrorKind::DeviceBusy => AudioTrouble::Busy,
        ErrorKind::DeviceNotAvailable => AudioTrouble::Gone,
        ErrorKind::PermissionDenied => AudioTrouble::Refused,
        ErrorKind::UnsupportedConfig | ErrorKind::InvalidInput => AudioTrouble::Unsupported,
        _ => AudioTrouble::Other(error.to_string()),
    }
}

// ------------------------------------------------------------ the callbacks

/// The output's side: the link, then the engine.
struct Player {
    engine: Arc<Mutex<Engine>>,
    /// `None` without an input.
    reader: Option<Reader>,
    live: Arc<Live>,
    /// Delay besides what waits in the link, samples.
    before: usize,
    since: Instant,
}

impl Player {
    /// The next frames, up to [`CHUNK`].
    fn play(&mut self, left: &mut [f32], right: &mut [f32]) {
        let mut frames = [[0.0; 2]; CHUNK];
        let frames = &mut frames[..left.len()];
        let now = self.since.elapsed().as_secs_f64();
        if let Some(reader) = &mut self.reader
            && !reader.read(frames, now)
        {
            self.live.cuts.fetch_add(1, Ordering::Relaxed);
        }
        for ((l, r), frame) in left.iter_mut().zip(&mut *right).zip(frames) {
            [*l, *r] = *frame;
        }
        // The other end only holds it while no stream plays.
        match self.engine.try_lock() {
            Ok(mut engine) => engine.process(left, right),
            Err(_) => {
                left.fill(0.0);
                right.fill(0.0);
            }
        }
    }
}

/// Runs `$do::<T>` for the type of `$data`.
macro_rules! for_format {
    ($data:expr, $do:ident, $($more:expr),*) => {
        match $data.sample_format() {
            SampleFormat::F32 => $do::<f32>($data, $($more),*),
            SampleFormat::F64 => $do::<f64>($data, $($more),*),
            SampleFormat::I16 => $do::<i16>($data, $($more),*),
            SampleFormat::U16 => $do::<u16>($data, $($more),*),
            SampleFormat::I24 => $do::<I24>($data, $($more),*),
            SampleFormat::I32 => $do::<i32>($data, $($more),*),
            // `choice::best` takes no other.
            _ => {}
        }
    };
}

/// The `pair` of channels of `data`, `wide` of them, into the link. What
/// does not fit is lost: nobody reads.
fn take(data: &Data, wide: usize, pair: [usize; 2], to: &mut Producer<Frame>) {
    fn from<T>(data: &Data, wide: usize, [a, b]: [usize; 2], to: &mut Producer<Frame>)
    where
        T: SizedSample,
        f32: FromSample<T>,
    {
        for frame in data.as_slice::<T>().unwrap_or(&[]).chunks_exact(wide) {
            let frame = [f32::from_sample(frame[a]), f32::from_sample(frame[b])];
            let _ = to.push(frame);
        }
    }
    for_format!(data, from, wide, pair, to);
}

/// The engine's sound into `data`, `wide` channels: the first two, or their
/// middle in the only one.
fn give(data: &mut Data, wide: usize, player: &mut Player) {
    fn into<T: SizedSample + FromSample<f32>>(data: &mut Data, wide: usize, player: &mut Player) {
        let data = data.as_slice_mut::<T>().unwrap_or(&mut []);
        for part in data.chunks_mut(CHUNK * wide) {
            let n = part.len() / wide;
            let (mut left, mut right) = ([0.0; CHUNK], [0.0; CHUNK]);
            player.play(&mut left[..n], &mut right[..n]);
            for ((frame, l), r) in part.chunks_exact_mut(wide).zip(left).zip(right) {
                match frame {
                    [one] => *one = T::from_sample((l + r) / 2.0),
                    [a, b, rest @ ..] => {
                        *a = T::from_sample(l);
                        *b = T::from_sample(r);
                        rest.fill(T::EQUILIBRIUM);
                    }
                    [] => {}
                }
            }
        }
    }
    for_format!(data, into, wide, player);
    if let Some(reader) = &player.reader {
        let delay = player.before + reader.waiting() as usize;
        player.live.delay.store(delay as u32, Ordering::Relaxed);
    }
}
