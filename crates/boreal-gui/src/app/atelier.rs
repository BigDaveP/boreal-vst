//! The link between L'atelier and the rest: the board and the parameters
//! that play the pedal on the bench, the player's files, and a bench of the
//! website.

use super::BorealUi;
use crate::atelier::{Atelier, Open, Shown, Thrown, id_of, starts, work_of};
use crate::board::{ATELIER, Board, GUEST_KNOBS, GUEST_PARAMS};
use crate::bridge::Bridge;
use crate::catalog::intern;
use crate::views::atelier::Action;
use crate::widgets::set_once;
use boreal_atelier::{Account, Bench, OnBench, Seen, Work};

/// A change is written to the player's files once nothing has moved for
/// this long.
const SAVE_AFTER_S: f64 = 0.4;

/// Leaves the bench: its thread may be waiting for the server, the window
/// does not.
fn leave(bench: Option<Bench>) {
    if let Some(bench) = bench {
        std::thread::spawn(move || drop(bench));
    }
}

impl BorealUi {
    /// L'atelier, when it is open.
    pub fn atelier(&self) -> Option<&Atelier> {
        self.at_work.then_some(&self.atelier)
    }

    /// Opens L'atelier with `pedal`, or on its first page.
    pub fn open_atelier(&mut self, pedal: Option<&'static str>) {
        self.close_browser();
        self.at_work = true;
        self.atelier.thrown = None;
        // What the bench of the website has comes back.
        self.atelier.turn = None;
        if let Some(shop) = &self.shop {
            shop.news();
        }
        if let Some(pedal) = pedal {
            self.bring_to_bench(pedal);
        }
    }

    /// Shows the part `name` of the pedal on the bench (tests).
    #[doc(hidden)]
    pub fn look_at(&mut self, name: &str) {
        if let Some(open) = &mut self.atelier.open {
            open.pick(Some(name.to_owned()));
        }
    }

    pub(super) fn close_atelier(&mut self) {
        self.save_work();
        self.atelier.open = None;
        self.at_work = false;
        if self.board.trying() {
            self.board.try_out(None);
        }
        self.trial = None;
    }

    /// The window closes: the bench of the website too.
    pub(super) fn end_atelier(&mut self) {
        self.close_atelier();
        leave(self.atelier.link.take());
        self.atelier = Atelier::default();
    }

    /// Escape, one step at a time.
    pub(super) fn atelier_back(&mut self) {
        match &mut self.atelier.open {
            Some(open) if open.popup.is_some() => open.popup = None,
            Some(open) if open.carried.is_some() => open.carried = None,
            Some(_) => {
                self.save_work();
                self.atelier.open = None;
            }
            None if self.atelier.market && !self.atelier.stall.query.is_empty() => {
                self.atelier.stall.query.clear();
            }
            None => self.close_atelier(),
        }
    }

    pub(super) fn account(&self) -> Account {
        self.shop.as_ref().map(|s| s.account()).unwrap_or_default()
    }

    pub(super) fn bench_seen(&self) -> Option<Seen> {
        self.atelier.link.as_ref().map(Bench::seen)
    }

    /// Whether one of the player's pedals has this name.
    fn named(&self, name: &str) -> bool {
        self.shop.as_ref().is_some_and(|s| s.library().named(name))
    }

    /// The name that a new pedal takes on the board.
    fn fresh(&self) -> &'static str {
        let id = match &self.shop {
            Some(shop) => shop.library().fresh(),
            None => boreal_atelier::library::random(12),
        };
        intern(&format!("{ATELIER}{id}"))
    }

    /// Puts `pedal` on the bench: the project's version when it is on the
    /// board, else the player's.
    fn bring_to_bench(&mut self, pedal: &'static str) {
        self.save_work();
        let draft = self.shop.as_ref().and_then(|shop| {
            let library = shop.library();
            let draft = library.get(id_of(pedal))?;
            Some((draft.from.clone(), draft.work.clone()))
        });
        let from = draft.as_ref().map_or("vide", |(from, _)| from).to_owned();
        let seated = self.board.read().guest(pedal).cloned();
        let on_board = seated.is_some();
        let work = match (seated, &draft) {
            (Some(mut guest), _) => {
                let knobs = guest.made.knobs.clone();
                let params: Vec<_> = guest.knob_params().collect();
                for (knob, param) in knobs.iter().zip(params) {
                    let v = 10.0 * f64::from(self.bridge.normalized(param));
                    guest.values.insert(knob.id.clone(), v);
                }
                work_of(&guest)
            }
            (None, Some((_, work))) => work.clone(),
            (None, None) => match self.guest_of(pedal) {
                Some(guest) => work_of(&guest),
                None => return,
            },
        };
        let mine = draft.map(|(_, mine)| mine);
        let mine = mine.filter(|mine| on_board && mine.pedal != work.pedal);
        if let Some(mut open) = Open::new(pedal, from, work) {
            open.mine = mine;
            self.atelier.open = Some(open);
        }
    }

    pub(super) fn atelier_action(&mut self, action: Action) {
        let now = self.last_time;
        match action {
            Action::Close => self.close_atelier(),
            Action::Home => {
                self.save_work();
                self.atelier.open = None;
            }
            Action::Open(pedal) => {
                self.atelier.thrown = None;
                self.bring_to_bench(pedal);
            }
            Action::Start(from) => {
                let Some((_, guest)) = starts().iter().find(|(id, _)| *id == from) else {
                    return;
                };
                self.atelier.thrown = None;
                let work = work_of(guest).copy(|name| self.named(name));
                self.atelier.open = Open::new(self.fresh(), from.to_owned(), work);
            }
            Action::Delete => {
                let Some(open) = self.atelier.open.take() else {
                    return;
                };
                if self.board.read().holds(open.pedal) {
                    self.edit_seated(&open, |board| {
                        board.take(open.pedal);
                    });
                }
                if let Some(shop) = &self.shop {
                    // One that cannot be written is gone until next time.
                    let _ = shop.library().delete(open.id());
                    shop.changed();
                }
                self.atelier.thrown = Some(Thrown {
                    from: open.from,
                    work: open.work,
                });
            }
            Action::PutBack => {
                let id = self.fresh();
                if let (Some(thrown), Some(shop)) = (self.atelier.thrown.take(), &self.shop) {
                    let _ = (shop.library()).put(id_of(id), &thrown.from, thrown.work);
                    shop.changed();
                }
            }
            Action::Shelves(market) => {
                self.atelier.market = market;
                self.atelier.thrown = None;
                self.atelier.stall.popup = None;
                if let (true, Some(shop)) = (market, &self.shop) {
                    shop.browse();
                }
            }
            Action::Browse => {
                if let Some(shop) = &self.shop {
                    shop.browse();
                }
            }
            Action::Try(id) => self.try_on_bench(&id),
            Action::Keep => self.keep_shown(),
            Action::Publish => {
                if let (Some(open), Some(shop)) = (&mut self.atelier.open, &self.shop) {
                    open.pick(None);
                    open.publishing = true;
                    open.added = false;
                    open.asked = false;
                    // What was answered, and what its source allows.
                    shop.news();
                    shop.browse();
                }
            }
            Action::Send => {
                let Some(open) = &mut self.atelier.open else {
                    return;
                };
                open.unsaved = Some(now);
                let id = open.id().to_owned();
                self.save_work();
                let lost = self.atelier.open.as_ref().is_some_and(|o| o.lost.is_some());
                if let (false, Some(shop)) = (lost, &self.shop) {
                    shop.send(&id);
                }
            }
            Action::Withdraw(sent) => {
                if let Some(shop) = &self.shop {
                    shop.withdraw(&sent);
                }
            }
            Action::Board(on) => {
                self.keep_shown();
                let Some(open) = self.atelier.open.take() else {
                    return;
                };
                self.edit_seated(&open, |board| {
                    if on {
                        let place = board.usual_place_of(&open.guest);
                        board.put_guest(open.pedal, open.guest.clone(), place);
                    } else {
                        board.take(open.pedal);
                    }
                });
                self.atelier.open = Some(open);
                if let Some(open) = &mut self.atelier.open {
                    // A project's pedal is one of the player's.
                    open.unsaved = Some(now);
                }
            }
            Action::Mine => {
                if let Some(open) = &mut self.atelier.open
                    && let Some(mine) = open.mine.take()
                {
                    open.put("mine", now, |w| *w = mine);
                    open.moves_knobs = true;
                }
            }
            Action::Join(code) => {
                if let Some(shop) = &self.shop {
                    shop.join(&code);
                    self.atelier.code.clear();
                }
            }
            Action::Leave => {
                if let Some(shop) = &self.shop {
                    shop.leave();
                }
            }
            Action::Link(key) => {
                if let Some(shop) = &self.shop {
                    leave(self.atelier.link.replace(shop.bench(&key)));
                    self.atelier.key.clear();
                    self.atelier.over = None;
                    self.atelier.turn = None;
                    self.atelier.told = None;
                }
            }
            Action::Unlink => leave(self.atelier.link.take()),
        }
    }

    /// Puts a pedal of the marketplace on the bench, as it is there.
    fn try_on_bench(&mut self, id: &str) {
        let Some(shop) = &self.shop else { return };
        let market = shop.market();
        let Some(item) = market.items.iter().find(|i| i.id == id) else {
            return;
        };
        let Some(work) = boreal_atelier::market::taken(item) else {
            return;
        };
        let words = |at: &str| item.pedal.get(at).and_then(|v| v.as_str());
        let credits = item.pedal.get("credits").and_then(|c| c.as_array());
        let credits = credits.into_iter().flatten().filter_map(|c| c.as_str());
        let shown = Shown {
            by: item.by.clone(),
            about: boreal_atelier::market::about(&work).to_owned(),
            licence: words("licence").unwrap_or_default().to_owned(),
            credits: credits.map(str::to_owned).collect(),
        };
        self.save_work();
        if let Some(mut open) = Open::new(self.fresh(), id.to_owned(), work) {
            open.pick(None);
            open.shown = Some(shown);
            self.atelier.open = Some(open);
        }
    }

    /// The pedal being tried is one of the player's from now on.
    fn keep_shown(&mut self) {
        let Some(mut open) = self.atelier.open.take() else {
            return;
        };
        if open.shown.is_some() {
            open.adopt(|name| self.named(name));
            open.unsaved = None;
            self.write_work(&mut open);
        }
        self.atelier.open = Some(open);
    }

    /// What the marketplace calls each of the player's pedals that went
    /// there.
    pub(super) fn sent_as(&self) -> Vec<(String, String)> {
        let Some(shop) = &self.shop else {
            return Vec::new();
        };
        let library = shop.library();
        let all = library.drafts().into_iter();
        all.filter_map(|(id, d)| Some((id.to_owned(), d.sent.clone()?)))
            .collect()
    }

    /// Changes the board around the pedal on the bench, and lets the host
    /// know by its switch that there is something to save.
    fn edit_seated(&self, open: &Open, change: impl FnOnce(&mut Board)) {
        self.board.edit(change);
        self.tell_host(open);
    }

    fn tell_host(&self, open: &Open) {
        let switch = open.guest.switch_param();
        set_once(&self.bridge, switch, self.bridge.normalized(switch));
    }

    /// One frame of L'atelier: what changed elsewhere comes in, what the
    /// player changed is heard, then saved.
    pub(super) fn step_atelier(&mut self, now: f64) {
        if !self.at_work {
            return;
        }
        if let (true, Some(shop)) = (self.atelier.market, &self.shop) {
            self.atelier.stall.follow(&shop.market());
        }
        self.take_from_bench(now);
        self.take_from_library(now);
        self.take_from_project();
        self.play_work(now);
        self.give_bring_to_bench();
        let idle = |open: &Open| open.unsaved.is_some_and(|t| now - t >= SAVE_AFTER_S);
        if self.atelier.open.as_ref().is_some_and(idle) {
            self.save_work();
        }
    }

    /// The bench of the website has something new.
    fn take_from_bench(&mut self, now: f64) {
        let Some(seen) = self.bench_seen() else {
            return;
        };
        if seen.gone {
            let over = [
                "Cet établi n’existe plus.",
                "This bench is no longer there.",
            ];
            self.atelier.over = Some(seen.trouble.unwrap_or(over));
            leave(self.atelier.link.take());
            return;
        }
        let Some(OnBench { id, from, work }) = seen.pedal else {
            return;
        };
        if self.atelier.turn == Some(seen.turn) || !boreal_atelier::library::is_id(&id) {
            return;
        }
        self.atelier.turn = Some(seen.turn);
        let pedal = intern(&format!("{ATELIER}{id}"));
        if self.atelier.open.as_ref().is_none_or(|o| o.pedal != pedal) {
            self.save_work();
            let known = self.board.read().holds(pedal)
                || (self.shop.as_ref()).is_some_and(|s| s.library().get(&id).is_some());
            if known {
                self.bring_to_bench(pedal);
            } else if let Some(mut open) = Open::new(pedal, from, work.clone()) {
                open.unsaved = Some(now);
                self.atelier.open = Some(open);
            }
        }
        let Some(open) = self.atelier.open.as_mut().filter(|o| o.pedal == pedal) else {
            return;
        };
        // The paint is not on the bench: it stays.
        let face = open.work.pedal.get("face").cloned();
        open.put("bench", now, |w| {
            *w = work;
            if let Some(face) = face {
                w.pedal["face"] = face;
            }
        });
        open.moves_knobs = true;
        self.atelier.told = Some((id, open.work.clone()));
    }

    /// The player's changes go to the bench of the website.
    fn give_bring_to_bench(&mut self) {
        let atelier = &mut self.atelier;
        let (Some(link), Some(open)) = (&atelier.link, &atelier.open) else {
            return;
        };
        // What is only tried stays here.
        if open.shown.is_some() {
            return;
        }
        // Its first news come before.
        if link.seen().turn == 0 && atelier.turn.is_none() {
            return;
        }
        let same = |(id, work): &(String, Work)| id == open.id() && *work == open.work;
        if atelier.told.as_ref().is_some_and(same) {
            return;
        }
        link.put(OnBench {
            id: open.id().to_owned(),
            from: open.from.clone(),
            work: open.work.clone(),
        });
        atelier.told = Some((open.id().to_owned(), open.work.clone()));
    }

    /// The account or another window changed the pedal in the player's
    /// files.
    fn take_from_library(&mut self, now: f64) {
        let (Some(shop), Some(open)) = (&self.shop, &mut self.atelier.open) else {
            return;
        };
        let library = shop.library();
        let turn = Some(library.turn());
        if open.turn == turn || open.unsaved.is_some() {
            return;
        }
        let first = open.turn.is_none();
        open.turn = turn;
        let Some(draft) = library.get(open.id()) else {
            return;
        };
        if first || open.mine.is_some() || draft.work.pedal == open.work.pedal {
            return;
        }
        let theirs = draft.work.clone();
        drop(library);
        open.put("files", now, |w| *w = theirs);
        open.moves_knobs = true;
        open.unsaved = None;
    }

    /// The host went back to another state of the project.
    fn take_from_project(&mut self) {
        let Some(open) = &self.atelier.open else {
            return;
        };
        let board = self.board.read();
        let other = open.version == open.heard
            && (board.guest(open.pedal)).is_some_and(|g| g.made.json() != open.guest.made.json());
        drop(board);
        if other {
            let pedal = open.pedal;
            self.atelier.open = None;
            self.bring_to_bench(pedal);
        }
    }

    /// The pedal on the bench is heard as it is, on its seat, or on a free
    /// one for as long as it is there.
    fn play_work(&mut self, now: f64) {
        let Some(open) = &mut self.atelier.open else {
            return;
        };
        let (seat, on_board) = {
            let board = self.board.read();
            let own = board.guest(open.pedal).map(|g| g.seat);
            (own.or_else(|| board.free_seat()), own.is_some())
        };
        let Some(seat) = seat else {
            open.seated = false;
            open.heard = open.version;
            return;
        };
        let moved = !open.seated || open.guest.seat != seat;
        open.seated = true;
        open.guest.seat = seat;
        let params = GUEST_PARAMS[seat];
        if moved && !on_board {
            set_once(&self.bridge, params[0], 1.0);
        }
        let knobs: Vec<String> = open.guest.made.knobs.iter().map(|k| k.id.clone()).collect();
        let knobs = &knobs[..knobs.len().min(GUEST_KNOBS)];
        if open.version == open.heard && !moved {
            // The host and the player turn the knobs by their parameters.
            for (i, (knob, param)) in knobs.iter().zip(&params[1..]).enumerate() {
                let v = self.bridge.normalized(param);
                if (v - (open.guest.value(i) / 10.0) as f32).abs() > 1e-6 {
                    open.followed(knob, 10.0 * f64::from(v), now);
                }
            }
            return;
        }
        if moved || open.moves_knobs || open.heard_knobs != knobs {
            for (i, param) in params[1..].iter().take(knobs.len()).enumerate() {
                let v = (open.guest.value(i) / 10.0) as f32;
                if (self.bridge.normalized(param) - v).abs() > 1e-6 {
                    set_once(&self.bridge, param, v);
                }
            }
            open.moves_knobs = false;
            open.heard_knobs = knobs.to_vec();
        }
        open.heard = open.version;
        if on_board {
            let (pedal, guest) = (open.pedal, open.guest.clone());
            self.board.edit(|board| {
                if let Some(seated) = board.guest_mut(pedal) {
                    *seated = guest;
                }
            });
        }
    }

    /// The board with the pedal on the bench, whether it is kept or not.
    pub(super) fn board_at_work(&self, saved: &Board) -> Board {
        let mut board = saved.clone();
        if let Some(open) = self.atelier.open.as_ref().filter(|o| o.seated) {
            let place = saved.usual_place_of(&open.guest);
            board.put_guest(open.pedal, open.guest.clone(), place);
        }
        board
    }

    /// What is heard while a pedal is on the bench and not on the board.
    pub(super) fn trial_at_work(&self) -> Option<Board> {
        let open = self.atelier.open.as_ref().filter(|o| o.seated)?;
        let saved = self.board.read();
        (!saved.holds(open.pedal)).then(|| self.board_at_work(&saved))
    }

    /// Writes what the player changed to their files.
    pub(super) fn save_work(&mut self) {
        let Some(mut open) = self.atelier.open.take() else {
            return;
        };
        if open.unsaved.take().is_some() {
            self.write_work(&mut open);
        }
        self.atelier.open = Some(open);
    }

    fn write_work(&mut self, open: &mut Open) {
        if open.shown.is_some() {
            if open.work.pedal == open.was.pedal && open.work.muted == open.was.muted {
                // Its knobs were turned: that is trying it.
                return;
            }
            open.adopt(|name| self.named(name));
        }
        let on_board = self.board.read().holds(open.pedal);
        if open.mine.is_some() {
            if open.work.pedal == open.was.pedal {
                // Its knobs were turned: that is the project's.
                self.tell_host(open);
                return;
            }
            // The project's version becomes a pedal of its own.
            open.mine = None;
            let (old, new) = (open.pedal, self.fresh());
            let mut work = open.work.clone();
            work.rename_apart(|name| self.named(name));
            open.becomes(new, work);
            self.board.edit(|board| {
                board.rename(old, new);
                if let Some(guest) = board.guest_mut(new) {
                    guest.made = open.guest.made.clone();
                }
            });
            open.heard = open.version;
        }
        if let Some(shop) = &self.shop {
            let mut library = shop.library();
            let saved = library.put(open.id(), &open.from, open.work.clone());
            open.lost = saved.err().map(|e| e.to_string());
            open.turn = Some(library.turn());
            drop(library);
            shop.changed();
        }
        if on_board {
            self.tell_host(open);
        }
    }
}
