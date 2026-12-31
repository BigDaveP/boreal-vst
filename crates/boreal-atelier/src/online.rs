//! The link with the workshop of the website: the player's pedals follow
//! their account, and a bench opened by its key is the same here and there.
//! Everything happens on threads of its own. Nothing is asked before the
//! player types a code or a key, or opens the marketplace, and only a code
//! or a key makes a pedal leave the computer.

use crate::library::{Answer, Library, random};
use crate::market::{Item, Market, Refusal, Sending, Sent, for_shop};
use crate::{Both, Made, Work};
use serde::Deserialize;
use serde_json::{Value as Json, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const SERVER: &str = "https://atelier-production-1dbe9af2.up.railway.app";
/// Another server, for those who work on the website.
const SERVER_VAR: &str = "BOREAL_ATELIER_URL";
const ACCOUNT: &str = "account.json";
/// A host waits this long at worst when it closes the plugin.
const PATIENCE: Duration = Duration::from_secs(5);
/// The server plays a pedal many times before it takes it: a few seconds,
/// more when others wait. The program that closes meanwhile waits too.
const LISTENING: Duration = Duration::from_secs(30);
/// Between two looks at what was answered to the pedals sent.
const NEWS: Duration = Duration::from_secs(300);
/// Between two looks at the account; after a change here; at a bench.
const EVERY: Duration = Duration::from_secs(30);
const SOON: Duration = Duration::from_millis(1200);
const BENCH_EVERY: Duration = Duration::from_secs(1);

const DOWN: Both = [
    "Le serveur ne répond pas. Tes changements suivront.",
    "The server does not answer. Your changes will follow.",
];
const UNREAD: Both = [
    "Le marketplace ne répond pas. Réessaie dans un moment.",
    "The marketplace does not answer. Try again in a moment.",
];
const UNSENT: Both = [
    "Le serveur ne répond pas. Ta pédale n’est pas partie.",
    "The server does not answer. Your pedal was not sent.",
];
const FULL: Both = [
    "Ton compte est plein : une pédale reste seulement ici.",
    "Your account is full: a pedal stays only here.",
];
const EXPIRED: Both = [
    "La connexion a pris fin. Demande un autre code sur le site.",
    "The sign-in ended. Ask the website for another code.",
];
const BAD_CODE: Both = [
    "Ce code ne marche pas. Demandes-en un autre.",
    "This code does not work. Ask for another one.",
];
const NO_BENCH: Both = ["Aucun établi n’a cette clé.", "No bench has this key."];
const NOT_TAKEN: Both = [
    "L’établi en ligne refuse ce changement. Il reste ici.",
    "The online bench refuses this change. It stays here.",
];

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Asks the server. `Err`: no answer that is one of ours.
struct Server {
    agent: ureq::Agent,
    url: String,
}

impl Server {
    fn new(url: &str) -> Self {
        Self::patient(url, PATIENCE)
    }

    fn patient(url: &str, patience: Duration) -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(patience))
            .http_status_as_error(false)
            .user_agent(concat!("Boreal/", env!("CARGO_PKG_VERSION")))
            .build();
        Self {
            agent: config.into(),
            url: url.trim_end_matches('/').to_owned(),
        }
    }

    fn ask(
        &self,
        path: &str,
        token: Option<&str>,
        body: Option<(&str, &Json)>,
    ) -> Option<(u16, Json)> {
        let url = format!("{}/api/atelier/{path}", self.url);
        let sign = token.map(|t| format!("Bearer {t}"));
        let answer = match body {
            None => {
                let mut ask = self.agent.get(&url);
                if let Some(sign) = &sign {
                    ask = ask.header("Authorization", sign);
                }
                ask.call()
            }
            Some(("DELETE", _)) => {
                let mut ask = self.agent.delete(&url);
                if let Some(sign) = &sign {
                    ask = ask.header("Authorization", sign);
                }
                ask.call()
            }
            Some((method, json)) => {
                let mut ask = match method {
                    "PUT" => self.agent.put(&url),
                    _ => self.agent.post(&url),
                };
                if let Some(sign) = &sign {
                    ask = ask.header("Authorization", sign);
                }
                ask.send_json(json)
            }
        };
        let mut answer = answer.ok()?;
        let status = answer.status().as_u16();
        // The whole account fits: 200 pedals of 64 KiB.
        let body = answer.body_mut().with_config().limit(16 << 20);
        Some((status, body.read_json().ok()?))
    }
}

/// The account, as a window shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Account {
    /// Whose it is; `None` when none is linked.
    pub pseudo: Option<String>,
    /// A code is on its way.
    pub joining: bool,
    pub trouble: Option<Both>,
    /// The account and this computer have the same pedals.
    pub settled: bool,
    /// The pedals sent to the marketplace, the last one first; `None`
    /// until the server answers.
    pub sent: Option<Arc<Vec<Sent>>>,
    /// The one on its way there, or that it refused.
    pub sending: Option<Sending>,
}

impl Account {
    /// The pedal that the marketplace calls `id`.
    pub fn sent(&self, id: Option<&str>) -> Option<&Sent> {
        let id = id?;
        self.sent.as_ref()?.iter().find(|s| s.id == id)
    }
}

#[derive(Clone, Deserialize, serde::Serialize)]
struct Session {
    token: String,
    pseudo: String,
    server: String,
}

enum Task {
    Changed,
    Join(String),
    Leave,
    /// The marketplace is looked at.
    Market,
    /// What was answered to the pedals sent.
    News,
    /// This pedal of the folder goes to the marketplace.
    Send(String),
    /// The version that waits comes back.
    Withdraw(String),
    Stop,
}

struct Shared {
    dir: PathBuf,
    url: String,
    library: Mutex<Library>,
    account: Mutex<Account>,
    market: Mutex<Market>,
}

/// The player's pedals, and their account. One for the whole process.
pub struct Workshop {
    shared: Arc<Shared>,
    /// Runs once an account is linked, or about to be.
    service: Mutex<Option<(Sender<Task>, JoinHandle<()>)>>,
}

/// The workshops open in this process, by their folder.
static OPEN: Mutex<Vec<(PathBuf, Weak<Workshop>)>> = Mutex::new(Vec::new());

impl Workshop {
    /// The workshop kept in `dir`: the same one for every instance of the
    /// plugin in this process.
    pub fn open(dir: &Path) -> Arc<Self> {
        let url = std::env::var(SERVER_VAR).unwrap_or_else(|_| SERVER.to_owned());
        Self::at(dir, &url)
    }

    pub fn at(dir: &Path, url: &str) -> Arc<Self> {
        let mut open = lock(&OPEN);
        open.retain(|(_, w)| w.strong_count() > 0);
        if let Some(there) = open
            .iter()
            .find_map(|(d, w)| (d == dir).then(|| w.upgrade())?)
        {
            return there;
        }
        let shared = Arc::new(Shared {
            dir: dir.to_owned(),
            url: url.to_owned(),
            library: Mutex::new(Library::open(dir)),
            account: Mutex::default(),
            market: Mutex::default(),
        });
        let session = shared.session();
        lock(&shared.account).pseudo = session.as_ref().map(|s| s.pseudo.clone());
        let workshop = Arc::new(Self {
            shared,
            service: Mutex::default(),
        });
        if session.is_some() {
            workshop.tell(Task::Changed);
        }
        open.push((dir.to_owned(), Arc::downgrade(&workshop)));
        workshop
    }

    pub fn library(&self) -> MutexGuard<'_, Library> {
        lock(&self.shared.library)
    }

    pub fn account(&self) -> Account {
        lock(&self.shared.account).clone()
    }

    /// The pedals changed here: the account hears of it soon.
    pub fn changed(&self) {
        if self.account().pseudo.is_some() {
            self.tell(Task::Changed);
        }
    }

    /// Links the account that gave `code`.
    pub fn join(&self, code: &str) {
        let mut account = lock(&self.shared.account);
        (account.joining, account.trouble) = (true, None);
        drop(account);
        self.tell(Task::Join(code.to_owned()));
    }

    /// Unlinks the account; the pedals stay here.
    pub fn leave(&self) {
        self.tell(Task::Leave);
    }

    /// The marketplace as it was last seen.
    pub fn market(&self) -> Market {
        lock(&self.shared.market).clone()
    }

    /// Looks at the marketplace again.
    pub fn browse(&self) {
        let mut market = lock(&self.shared.market);
        if !std::mem::replace(&mut market.asking, true) {
            drop(market);
            self.tell(Task::Market);
        }
    }

    /// Asks what was answered to the pedals sent.
    pub fn news(&self) {
        if self.account().pseudo.is_some() {
            self.tell(Task::News);
        }
    }

    /// Sends the pedal `id` of the folder to the marketplace, as it is
    /// there now.
    pub fn send(&self, id: &str) {
        let mut account = lock(&self.shared.account);
        let busy = matches!(&account.sending, Some(s) if s.refused.is_none());
        if busy || account.pseudo.is_none() {
            return;
        }
        account.sending = Some(Sending {
            draft: id.to_owned(),
            refused: None,
        });
        drop(account);
        self.tell(Task::Send(id.to_owned()));
    }

    /// Takes back the version of `sent` that waits to be listened to.
    pub fn withdraw(&self, sent: &str) {
        self.tell(Task::Withdraw(sent.to_owned()));
    }

    fn tell(&self, task: Task) {
        let mut service = lock(&self.service);
        let (tasks, _) = service.get_or_insert_with(|| {
            let (tasks, asked) = channel();
            let shared = self.shared.clone();
            let run = move || shared.follow(&asked);
            (tasks, std::thread::spawn(run))
        });
        let _ = tasks.send(task);
    }

    /// Opens the bench that has this key, or the address that holds it.
    pub fn bench(&self, key: &str) -> Bench {
        Bench::open(&self.shared.url, key)
    }
}

impl Drop for Workshop {
    fn drop(&mut self) {
        let service = lock(&self.service).take();
        if let Some((tasks, thread)) = service {
            let _ = tasks.send(Task::Stop);
            let _ = thread.join();
        }
    }
}

/// Only the player may read what opens their account.
fn write_secret(path: &Path, text: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let _ = std::fs::remove_file(path);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(text)
}

/// Where the account and this computer were at the last look.
struct Round {
    by: String,
    since: i64,
    left: HashMap<String, u64>,
}

impl Shared {
    fn session(&self) -> Option<Session> {
        let text = std::fs::read(self.dir.join(ACCOUNT)).ok()?;
        let session: Session = serde_json::from_slice(&text).ok()?;
        // Its token is not shown to another server.
        (session.server == self.url).then_some(session)
    }

    fn forget(&self) {
        let _ = std::fs::remove_file(self.dir.join(ACCOUNT));
    }

    fn follow(&self, tasks: &Receiver<Task>) {
        let server = Server::new(&self.url);
        let fresh = || Round {
            by: random(12),
            since: 0,
            left: HashMap::new(),
        };
        let mut session = self.session();
        let mut round = fresh();
        let mut next = Instant::now();
        let mut news = Instant::now();
        loop {
            let task = match &session {
                Some(_) => tasks.recv_timeout(next.saturating_duration_since(Instant::now())),
                None => tasks.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match task {
                Ok(Task::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(Task::Changed) => {
                    lock(&self.account).settled = false;
                    // The last change of a gesture is what matters.
                    next = Instant::now() + SOON;
                }
                Ok(Task::Market) => self.browse(&server),
                Ok(Task::News) => {
                    news = Instant::now();
                    next = next.min(news);
                }
                Ok(Task::Send(id)) => {
                    let asked = session.as_ref().map(|s| self.send(s, &id));
                    match asked.unwrap_or(Err(Refusal::plain(EXPIRED))) {
                        Ok(()) => next = Instant::now(),
                        Err(refused) => {
                            // An account that ended is noticed by the next look.
                            next = next.min(Instant::now());
                            lock(&self.account).sending = Some(Sending {
                                draft: id,
                                refused: Some(refused),
                            });
                        }
                    }
                }
                Ok(Task::Withdraw(id)) => {
                    if let Some(s) = &session {
                        let path = format!("shop/pedals/{id}?waiting");
                        let ask = Some(("DELETE", &Json::Null));
                        let said = server.ask(&path, Some(&s.token), ask);
                        match said {
                            Some((200, me)) => self.told_of(&me),
                            _ => lock(&self.account).trouble = Some(DOWN),
                        }
                    }
                }
                Ok(Task::Leave) => {
                    self.forget();
                    session = None;
                    *lock(&self.account) = Account::default();
                }
                Ok(Task::Join(code)) => {
                    let joined = self.join(&server, &code);
                    let mut account = lock(&self.account);
                    account.joining = false;
                    match joined {
                        Ok(s) => {
                            *account = Account {
                                pseudo: Some(s.pseudo.clone()),
                                ..Account::default()
                            };
                            session = Some(s);
                            round = fresh();
                            next = Instant::now();
                            news = next;
                        }
                        Err(why) => account.trouble = Some(why),
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    let Some(s) = &session else { continue };
                    let done = self.once(&server, s, &mut round);
                    if done.is_ok() && Instant::now() >= news {
                        news = Instant::now() + NEWS;
                        if let Some((200, me)) = server.ask("shop/me", Some(&s.token), None) {
                            self.told_of(&me);
                        }
                    }
                    let mut account = lock(&self.account);
                    next = Instant::now() + EVERY;
                    match done {
                        Ok(true) => next = Instant::now() + Duration::from_millis(50),
                        Ok(false) => {
                            account.settled = true;
                            account.trouble = (!round.left.is_empty()).then_some(FULL);
                        }
                        Err(why) => {
                            account.trouble = Some(why);
                            account.settled = false;
                            if why == EXPIRED {
                                account.pseudo = None;
                                account.sent = None;
                                session = None;
                                self.forget();
                            }
                        }
                    }
                }
            }
        }
    }

    fn browse(&self, server: &Server) {
        let answer = server.ask("shop/market", None, None);
        let items = match answer {
            Some((200, list)) => serde_json::from_value::<Vec<Json>>(list).ok(),
            _ => None,
        };
        let mut market = lock(&self.market);
        market.asking = false;
        let Some(items) = items else {
            market.trouble = Some(UNREAD);
            return;
        };
        // One that is not understood does not hide the others.
        let read = items
            .into_iter()
            .filter_map(|i| serde_json::from_value::<Item>(i).ok());
        let items: Vec<Item> = read.filter(|i| crate::library::is_id(&i.id)).collect();
        market.trouble = None;
        if market.turn == 0 || *market.items != items {
            market.items = Arc::new(items);
            market.turn += 1;
        }
    }

    /// The server says who the player is, with the pedals they sent.
    fn told_of(&self, me: &Json) {
        let all = me["pedals"].as_array().into_iter().flatten();
        let sent = all.filter_map(|p| serde_json::from_value(p.clone()).ok());
        lock(&self.account).sent = Some(Arc::new(sent.collect()));
    }

    fn send(&self, s: &Session, id: &str) -> Result<(), Refusal> {
        let library = lock(&self.library);
        let draft = library.get(id).cloned();
        drop(library);
        let draft = draft.ok_or(Refusal::plain(UNSENT))?;
        let mut body = for_shop(&draft.work);
        // One that another account sent is new for this one.
        let known = lock(&self.account).sent(draft.sent.as_deref()).is_some();
        let was = draft.sent.filter(|_| known).unwrap_or_default();
        body["id"] = was.into();
        body["from"] = draft.from.into();
        let server = Server::patient(&self.url, LISTENING);
        let answer = server.ask("shop/pedals", Some(&s.token), Some(("POST", &body)));
        let (status, said) = answer.ok_or(Refusal::plain(UNSENT))?;
        match status {
            200 => {}
            401 => return Err(Refusal::plain(EXPIRED)),
            _ => return Err(Refusal::read(&said).unwrap_or(Refusal::plain(UNSENT))),
        }
        self.told_of(&said);
        let mut account = lock(&self.account);
        account.sending = None;
        // The last one sent comes first.
        let first = account
            .sent
            .as_ref()
            .and_then(|l| Some(l.first()?.id.clone()));
        drop(account);
        if let Some(sent) = first {
            // Unwritten, it holds until the program closes.
            let _ = lock(&self.library).set_sent(id, &sent);
        }
        Ok(())
    }

    fn join(&self, server: &Server, code: &str) -> Result<Session, Both> {
        let code: String = code.chars().take(40).collect();
        let answer = server.ask("shop/pair", None, Some(("POST", &json!({ "code": code }))));
        let (status, said) = answer.ok_or(DOWN)?;
        let word = |key: &str| Some(said.get(key)?.as_str()?.to_owned());
        let (200, Some(token), Some(pseudo)) = (status, word("token"), word("pseudo")) else {
            return Err(BAD_CODE);
        };
        let session = Session {
            token,
            pseudo,
            server: self.url.clone(),
        };
        // Unwritten, it holds until the program closes.
        let text = serde_json::to_vec(&session).unwrap_or_default();
        let _ = std::fs::create_dir_all(&self.dir)
            .and_then(|()| write_secret(&self.dir.join(ACCOUNT), &text));
        Ok(session)
    }

    /// Sends what changed here and takes what changed there. `true`: there
    /// is more to send.
    fn once(&self, server: &Server, s: &Session, round: &mut Round) -> Result<bool, Both> {
        let mut library = lock(&self.library);
        library.refresh();
        let parcel = library.parcel(&s.pseudo, &round.left);
        drop(library);
        let body = json!({ "by": round.by, "since": round.since, "put": parcel.put });
        let answer = server.ask("shop/drafts", Some(&s.token), Some(("POST", &body)));
        let (status, said) = answer.ok_or(DOWN)?;
        match status {
            200 => {}
            401 => return Err(EXPIRED),
            _ => return Err(DOWN),
        }
        let answer: Answer = serde_json::from_value(said).map_err(|_| DOWN)?;
        let whole = round.since == 0;
        round.since = answer.now;
        for id in &answer.left {
            if let Some(touched) = parcel.said.get(id) {
                round.left.insert(id.clone(), *touched);
            }
        }
        let mut library = lock(&self.library);
        // What cannot be written is in force until the program closes.
        let _ = library.merge(&answer, &parcel.said, whole, &s.pseudo);
        let sent = !answer.took.is_empty();
        Ok(parcel.more || (sent && !library.parcel(&s.pseudo, &round.left).put.is_empty()))
    }
}

// A bench ----------------------------------------------------------------------

/// The pedal on a bench, by the name of its draft.
#[derive(Clone, Debug, PartialEq)]
pub struct OnBench {
    pub id: String,
    pub from: String,
    pub work: Work,
}

/// A bench as a window shows it.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    /// Grows each time somebody else changed the pedal.
    pub turn: u64,
    pub pedal: Option<OnBench>,
    /// Who changed it last, and why.
    pub said: Option<(String, String)>,
    pub trouble: Option<Both>,
    /// It is over: no bench has this key any more.
    pub gone: bool,
}

enum Say {
    Put(OnBench),
    Stop,
}

/// A bench of the website, open here too.
pub struct Bench {
    pub key: String,
    seen: Arc<Mutex<Seen>>,
    say: Sender<Say>,
    thread: Option<JoinHandle<()>>,
}

/// The key in what the player pasted: the key itself, or the address.
pub fn key_in(text: &str) -> Option<String> {
    let text = text.split("etabli=").last()?.split(['&', '#']).next()?;
    let key: String = text
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let part = |i: usize| &key[4 * i..4 * i + 4];
    (key.len() == 12).then(|| [part(0), part(1), part(2)].join("-"))
}

impl Bench {
    fn open(url: &str, key: &str) -> Self {
        let (say, heard) = channel();
        let seen = Arc::new(Mutex::new(Seen::default()));
        let path = format!("live/benches/{key}");
        let (server, shown) = (Server::new(url), seen.clone());
        let run = move || {
            Guest {
                server,
                path,
                seen: shown,
                state: None,
                revision: -1,
                mine: None,
            }
            .run(&heard);
        };
        Self {
            key: key.to_owned(),
            seen,
            say,
            thread: Some(std::thread::spawn(run)),
        }
    }

    pub fn seen(&self) -> Seen {
        lock(&self.seen).clone()
    }

    /// The player changed the pedal here.
    pub fn put(&self, pedal: OnBench) {
        let _ = self.say.send(Say::Put(pedal));
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = self.say.send(Say::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// This program at the bench.
struct Guest {
    server: Server,
    path: String,
    seen: Arc<Mutex<Seen>>,
    /// The bench as the server last gave it.
    state: Option<Json>,
    revision: i64,
    /// What the player changed and the bench does not have yet.
    mine: Option<OnBench>,
}

impl Guest {
    fn run(mut self, heard: &Receiver<Say>) {
        loop {
            self.look();
            if lock(&self.seen).gone {
                return;
            }
            let until = Instant::now() + BENCH_EVERY;
            loop {
                match heard.recv_timeout(until.saturating_duration_since(Instant::now())) {
                    Ok(Say::Put(pedal)) => self.mine = Some(pedal),
                    Ok(Say::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                    Err(RecvTimeoutError::Timeout) => break,
                }
            }
            self.send();
        }
    }

    fn look(&mut self) {
        let answer = self.server.ask(&self.path, None, None);
        self.hear(answer);
    }

    fn send(&mut self) {
        let (Some(mine), Some(state)) = (&self.mine, &self.state) else {
            return;
        };
        let mut work = onto_bench(mine);
        if let Some(w) = work.as_object_mut() {
            w.insert("face".into(), face_of(mine));
        }
        let body = json!({
            "revision": self.revision, "pedal": mine.id, "work": work,
            "amp": state["amp"], "front": state["front"],
        });
        let answer = self.server.ask(&self.path, None, Some(("PUT", &body)));
        match &answer {
            // Kept for the next try.
            None | Some((500.., _)) => lock(&self.seen).trouble = Some(DOWN),
            // Its answer is this very change: the player may be further.
            Some((200, state)) => {
                self.revision = state["revision"].as_i64().unwrap_or(self.revision);
                self.state = Some(state.clone());
                self.mine = None;
                lock(&self.seen).trouble = None;
            }
            Some((422 | 400, _)) => {
                self.mine = None;
                lock(&self.seen).trouble = Some(NOT_TAKEN);
            }
            _ => {
                // Somebody was faster: theirs stays.
                self.mine = None;
                self.hear(answer);
            }
        }
    }

    fn hear(&mut self, answer: Option<(u16, Json)>) {
        let mut seen = lock(&self.seen);
        let state = match answer {
            Some((200 | 409, state)) => state,
            Some((404, said)) if said.get("error").is_some() => {
                seen.gone = true;
                seen.trouble = Some(NO_BENCH);
                return;
            }
            _ => {
                seen.trouble = Some(DOWN);
                return;
            }
        };
        if seen.trouble == Some(DOWN) {
            seen.trouble = None;
        }
        let revision = state["revision"].as_i64().unwrap_or(0);
        if revision <= self.revision {
            return;
        }
        self.revision = revision;
        let pedal = from_bench(&state, seen.pedal.as_ref());
        self.state = Some(state);
        let Some(pedal) = pedal else { return };
        self.mine = None;
        let last = self
            .state
            .as_ref()
            .and_then(|s| s["steps"].as_array()?.last());
        let word = |key: &str| {
            let text = last?.get(key)?.as_str()?;
            Some(text.chars().take(240).collect::<String>())
        };
        seen.said = word("by")
            .filter(|by| by != "you")
            .zip(word("why"))
            .filter(|(_, why)| !why.is_empty());
        seen.pedal = Some(pedal);
        seen.turn += 1;
    }
}

fn onto_bench(p: &OnBench) -> Json {
    json!({ "sound": p.work.pedal["sound"], "values": p.work.values, "muted": p.work.muted })
}

fn face_of(p: &OnBench) -> Json {
    let knobs = p.work.pedal["knobs"].as_array().into_iter().flatten();
    let knobs: Vec<Json> = knobs
        .map(|k| {
            let label = k["label"].clone();
            let name = match k.get("name") {
                Some(name) => name.clone(),
                None => json!({ "fr": label, "en": label }),
            };
            json!({ "id": k["id"], "label": label, "name": name, "default": k["default"] })
        })
        .collect();
    json!({
        "from": p.from, "name": p.work.name(), "category": p.work.category(),
        "place": p.work.pedal["place"], "knobs": knobs,
    })
}

/// The pedal of a bench; what a bench does not say (the paint) stays as it
/// `was`. `None` for one that the engine refuses.
fn from_bench(state: &Json, was: Option<&OnBench>) -> Option<OnBench> {
    let id = state["pedal"]
        .as_str()
        .filter(|id| crate::library::is_id(id))?;
    let was = was.filter(|w| w.id == id);
    let mut work = was.map_or_else(Work::empty, |w| w.work.clone());
    let face = &state["face"];
    let pedal = work.pedal.as_object_mut()?;
    pedal.insert("id".into(), id.into());
    pedal.insert("sound".into(), state["work"]["sound"].clone());
    for key in ["name", "category", "place", "knobs"] {
        {
            let v = face.get(key)?;
            pedal.insert(key.into(), v.clone());
        }
    }
    work.values = serde_json::from_value(state["work"]["values"].clone()).unwrap_or_default();
    work.muted = serde_json::from_value(state["work"]["muted"].clone()).unwrap_or_default();
    Made::read(work.pedal.clone()).ok()?;
    Some(OnBench {
        id: id.to_owned(),
        from: face["from"].as_str().unwrap_or("vide").to_owned(),
        work,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;

    /// A server that answers with `reply(method, path, token, body)`.
    fn serve(reply: impl Fn(&str, &str, &str, Json) -> (u16, Json) + Send + 'static) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap());
                let mut first = String::new();
                if lines.read_line(&mut first).unwrap_or(0) == 0 {
                    continue;
                }
                let (mut long, mut token) = (0, String::new());
                loop {
                    let mut line = String::new();
                    lines.read_line(&mut line).unwrap();
                    let low = line.to_lowercase();
                    if let Some(n) = low.strip_prefix("content-length:") {
                        long = n.trim().parse().unwrap();
                    }
                    if low.starts_with("authorization:") {
                        token = line["authorization:".len()..].trim().to_owned();
                    }
                    if line.trim().is_empty() {
                        break;
                    }
                }
                let mut body = vec![0; long];
                lines.read_exact(&mut body).unwrap();
                let body = serde_json::from_slice(&body).unwrap_or(Json::Null);
                let mut words = first.split(' ');
                let (method, path) = (words.next().unwrap(), words.next().unwrap());
                let (status, said) = reply(method, path, &token, body);
                let said = said.to_string();
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{said}",
                    said.len()
                );
            }
        });
        url
    }

    fn wait(what: &str, mut done: impl FnMut() -> bool) {
        let end = Instant::now() + Duration::from_secs(10);
        while !done() {
            assert!(Instant::now() < end, "{what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn dir() -> PathBuf {
        std::env::temp_dir().join(format!("boreal-online-{}", random(10)))
    }

    #[test]
    fn pedals_follow_the_account() {
        let url = serve(|_, path, token, body| match path {
            "/api/atelier/shop/pair" if body["code"] == "ABCD-2345" => {
                (200, json!({ "token": "t0k", "pseudo": "sam" }))
            }
            "/api/atelier/shop/pair" => (400, json!({ "says": "Non." })),
            "/api/atelier/shop/drafts" if token != "Bearer t0k" => (401, json!({ "says": "Non." })),
            "/api/atelier/shop/drafts" => {
                let mut took = json!({});
                for p in body["put"].as_array().unwrap() {
                    took[p["id"].as_str().unwrap()] = 2.into();
                }
                let draft = json!({ "from": "vide", "touched": 1, "work": Work::empty() });
                let away = json!([{ "id": "away", "rev": 1, "draft": draft }]);
                let drafts = if body["since"] == 0 { away } else { json!([]) };
                (
                    200,
                    json!({ "now": 2, "took": took, "left": [], "drafts": drafts }),
                )
            }
            _ => (404, json!({})),
        });
        let dir = dir();
        let shop = Workshop::at(&dir, &url);
        assert!(Arc::ptr_eq(&shop, &Workshop::at(&dir, &url)), "one for all");
        shop.library().put("mine", "ember", Work::empty()).unwrap();
        shop.changed();
        assert!(
            lock(&shop.service).is_none(),
            "nothing leaves before a code"
        );
        shop.join("nope");
        wait("the refusal", || shop.account().trouble == Some(BAD_CODE));
        shop.join("ABCD-2345");
        wait("the account", || shop.account().settled);
        assert_eq!(shop.account().pseudo.as_deref(), Some("sam"));
        assert!(shop.library().get("away").is_some());
        assert_eq!(shop.library().get("mine").unwrap().rev, Some(2));
        drop(shop);
        // It is still linked when the program starts again.
        let shop = Workshop::at(&dir, &url);
        assert_eq!(shop.account().pseudo.as_deref(), Some("sam"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.join(ACCOUNT)).unwrap().permissions();
            assert_eq!(mode.mode() & 0o777, 0o600);
        }
        shop.leave();
        wait("the end", || shop.account().pseudo.is_none());
        assert!(!dir.join(ACCOUNT).exists());
        assert_eq!(shop.library().drafts().len(), 2, "the pedals stay");
        drop(shop);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_bench_is_the_same_on_both_sides() {
        let on = |name: &str| {
            let mut work = Work::empty();
            work.set_name(name);
            OnBench {
                id: "k3x9".into(),
                from: "vide".into(),
                work,
            }
        };
        let state = move |rev: i64, p: &OnBench| {
            json!({ "key": "K", "revision": rev, "pedal": p.id, "amp": 3, "front": { "eq": true },
                "work": onto_bench(p), "face": face_of(p),
                "steps": [{ "revision": rev, "by": "Claude", "why": "Plus doux", "pedal": p.id }] })
        };
        let held = Arc::new(Mutex::new((state(1, &on("FROST")), false)));
        let there = held.clone();
        let url = serve(move |method, path, _, body| {
            if path != "/api/atelier/live/benches/ABCD-EFGH-JKLM" {
                return (404, json!({ "error": "no such bench" }));
            }
            let mut held = lock(&there);
            if held.1 {
                return (404, json!({ "error": "no such bench" }));
            }
            if method == "PUT" {
                if body["revision"] != held.0["revision"] {
                    return (409, held.0.clone());
                }
                assert_eq!(
                    (&body["amp"], &body["front"]["eq"]),
                    (&json!(3), &json!(true))
                );
                let mut next = body.clone();
                next["face"] = next["work"]["face"].take();
                next["revision"] = (body["revision"].as_i64().unwrap() + 1).into();
                held.0 = next;
            }
            (200, held.0.clone())
        });
        let bench = Bench::open(&url, "ABCD-EFGH-JKLM");
        wait("the pedal", || bench.seen().turn == 1);
        let seen = bench.seen();
        assert_eq!(seen.pedal.as_ref().unwrap().work.name(), "FROST");
        assert_eq!(seen.said, Some(("Claude".into(), "Plus doux".into())));
        // Changed here: the bench has it, and it does not come back as news.
        bench.put(on("ICE"));
        wait("the change", || lock(&held).0["face"]["name"] == "ICE");
        assert_eq!(bench.seen().turn, 1);
        // Changed there.
        lock(&held).0 = state(9, &on("SNOW"));
        wait("the news", || bench.seen().turn == 2);
        assert_eq!(bench.seen().pedal.unwrap().work.name(), "SNOW");
        lock(&held).1 = true;
        wait("the end", || bench.seen().gone);
    }

    #[test]
    fn a_key_is_read_as_people_paste_it() {
        let key = Some("6YW1-QS5J-N5W2".to_owned());
        for text in [
            "6YW1-QS5J-N5W2",
            " 6yw1qs5jn5w2 ",
            "https://x.app/atelier?etabli=6YW1-QS5J-N5W2#/a",
        ] {
            assert_eq!(key_in(text), key, "{text}");
        }
        assert_eq!(key_in("6YW1"), None);
        assert_eq!(key_in(""), None);
    }

    /// The marketplace is read without an account; a pedal goes there, is
    /// refused, goes again, then waits under the name the server gave it.
    #[test]
    fn a_pedal_goes_to_the_marketplace() {
        let mut frost = Work::empty();
        frost.set_name("FROST");
        frost.set_paint("#24506b");
        crate::market::set_about(&mut frost, "Claire comme un lac.");
        let sheet = frost.pedal.clone();
        let there = Arc::new(Mutex::new(json!([])));
        let sent = there.clone();
        let url = serve(move |method, path, token, body| {
            let me = |sent: &Json| json!({ "pseudo": "sam", "pedals": sent });
            let mut sent = lock(&sent);
            match (method, path) {
                ("GET", "/api/atelier/shop/market") => (
                    200,
                    json!([{ "id": "ana.ice", "by": "ana", "out": 5, "pedal": sheet }, { "odd": 1 }]),
                ),
                (_, "/api/atelier/shop/pair") => (200, json!({ "token": "t0k", "pseudo": "sam" })),
                _ if token != "Bearer t0k" => (401, json!({ "says": "Non." })),
                (_, "/api/atelier/shop/drafts") => (
                    200,
                    json!({ "now": 1, "took": {}, "left": [], "drafts": [] }),
                ),
                ("GET", "/api/atelier/shop/me") => (200, me(&sent)),
                ("POST", "/api/atelier/shop/pedals") if body["name"] == "BOSS" => (
                    422,
                    json!({ "says": "Son nom fait penser à une marque : « boss »." }),
                ),
                ("POST", "/api/atelier/shop/pedals") => {
                    assert_eq!((&body["id"], &body["from"]), (&json!(""), &json!("vide")));
                    *sent = json!([{ "id": "sam.frost", "from": "vide", "state": "sent",
                        "sent": 7, "pedal": sheet }]);
                    (200, me(&sent))
                }
                ("DELETE", "/api/atelier/shop/pedals/sam.frost?waiting") => {
                    *sent = json!([]);
                    (200, me(&sent))
                }
                _ => (404, json!({})),
            }
        });
        let dir = dir();
        let shop = Workshop::at(&dir, &url);
        shop.browse();
        wait("the marketplace", || shop.market().turn == 1);
        let market = shop.market();
        assert_eq!((market.items.len(), market.asking), (1, false));
        assert_eq!(
            crate::market::taken(&market.items[0]).unwrap().name(),
            "FROST"
        );

        let mut boss = frost.clone();
        boss.set_name("BOSS");
        shop.library().put("mine", "vide", boss).unwrap();
        shop.send("mine");
        assert!(shop.account().sending.is_none(), "not without an account");
        shop.join("ABCD-2345");
        wait("the account", || shop.account().sent.is_some());
        shop.send("mine");
        let refused = || shop.account().sending.and_then(|s| s.refused);
        wait("the refusal", || refused().is_some());
        assert_eq!(
            refused().unwrap().says[1],
            "Its name brings a brand to mind: “boss”."
        );
        assert_eq!(shop.library().get("mine").unwrap().sent, None);

        shop.library().put("mine", "vide", frost.clone()).unwrap();
        shop.send("mine");
        wait("the pedal", || shop.account().sending.is_none());
        let name = shop.library().get("mine").unwrap().sent.clone();
        let account = shop.account();
        let sent = account.sent(name.as_deref()).expect("it waits");
        assert_eq!(
            (sent.state, sent.differs(&frost)),
            (crate::State::Sent, false)
        );
        shop.withdraw("sam.frost");
        wait("it is back", || {
            shop.account().sent.is_some_and(|s| s.is_empty())
        });
        drop(shop);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The names of a knob go through a bench and come back.
    #[test]
    fn what_goes_on_a_bench_comes_back() {
        let ember = include_str!("../../../pedals/ember/pedal.json");
        let made = Made::read(serde_json::from_str(ember).unwrap()).unwrap();
        let one = OnBench {
            id: "abc".into(),
            from: "ember".into(),
            work: Work::of(&made).copy(|_| false),
        };
        let state = json!({ "pedal": "abc", "work": onto_bench(&one), "face": face_of(&one) });
        let back = from_bench(&state, Some(&one)).unwrap();
        assert_eq!(back.work.values, one.work.values);
        assert_eq!(back.work.circuit(), one.work.circuit());
        assert_eq!(back.work.pedal["face"], one.work.pedal["face"]);
    }
}
