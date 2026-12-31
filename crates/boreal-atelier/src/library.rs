//! The player's pedals, one file each in a folder: every instance of the
//! plugin and the application share them. A pedal deleted while an account
//! is linked is remembered until the account knows.

use crate::Work;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use std::collections::{BTreeMap, HashMap};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// A pedal in progress. The website keeps the same fields.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Draft {
    /// The pedal it was copied from.
    pub from: String,
    /// What the marketplace calls it, once sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sent: Option<String>,
    /// When it last changed, in milliseconds since 1970.
    pub touched: u64,
    pub work: Work,
    /// Whose account it follows, the revision there, and `touched` as the
    /// account has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rev: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved: Option<u64>,
}

impl Draft {
    /// The account does not have it as it is here.
    fn waits(&self) -> bool {
        self.saved != Some(self.touched)
    }
}

/// A pedal deleted here that the account still has.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Gone {
    id: String,
    rev: i64,
    of: String,
}

/// What the account answers.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Answer {
    pub now: i64,
    #[serde(default)]
    pub took: HashMap<String, i64>,
    #[serde(default)]
    pub left: Vec<String>,
    #[serde(default)]
    pub drafts: Vec<Row>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Row {
    pub id: String,
    pub rev: i64,
    pub draft: Option<Json>,
}

/// What is sent to the account.
pub struct Parcel {
    pub put: Vec<Json>,
    /// `touched` of each pedal as it was sent.
    pub said: HashMap<String, u64>,
    /// There is more than one request can carry.
    pub more: bool,
}

/// The server refuses more than 256 KiB at once.
const HEAVIEST: usize = 180_000;
/// A file larger than this is not one of ours.
const LARGEST: u64 = 4 << 20;
const GONE: &str = "gone.json";

pub struct Library {
    dir: PathBuf,
    drafts: BTreeMap<String, Draft>,
    /// Each file as it was last read.
    seen: HashMap<String, (SystemTime, u64)>,
    /// Counts the changes.
    turn: u64,
}

pub fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| d.as_millis() as u64)
}

/// `n` letters at random.
pub fn random(n: usize) -> String {
    const LETTERS: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";
    let mut bytes = vec![0_u8; n];
    if getrandom::fill(&mut bytes).is_err() {
        let mut t = now();
        for b in &mut bytes {
            *b = t as u8;
            t = t.rotate_right(5).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        }
    }
    let letter = |b: u8| char::from(LETTERS[usize::from(b & 31)]);
    bytes.into_iter().map(letter).collect()
}

/// What the server and a file's name accept.
pub fn is_id(id: &str) -> bool {
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    id.len() <= 60
        && id.starts_with(plain)
        && id.chars().all(|c| plain(c) || c == '.' || c == '-')
        && !id.ends_with('.')
}

fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temp = path.with_extension(format!("{}.tmp", random(6)));
    let done = std::fs::write(&temp, bytes).and_then(|()| std::fs::rename(&temp, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    done
}

impl Library {
    pub fn open(dir: &Path) -> Self {
        let mut library = Self {
            dir: dir.to_owned(),
            drafts: BTreeMap::new(),
            seen: HashMap::new(),
            turn: 0,
        };
        library.refresh();
        library
    }

    /// Grows with each change.
    pub fn turn(&self) -> u64 {
        self.turn
    }

    /// The last one touched first.
    pub fn drafts(&self) -> Vec<(&str, &Draft)> {
        let mut all: Vec<_> = self.drafts.iter().map(|(id, d)| (id.as_str(), d)).collect();
        all.sort_by_key(|(_, d)| std::cmp::Reverse(d.touched));
        all
    }

    pub fn get(&self, id: &str) -> Option<&Draft> {
        self.drafts.get(id)
    }

    /// A pedal has this name.
    pub fn named(&self, name: &str) -> bool {
        self.drafts.values().any(|d| d.work.name() == name)
    }

    /// An identifier that no pedal has.
    pub fn fresh(&self) -> String {
        loop {
            let id = random(8);
            if !self.drafts.contains_key(&id) && id.starts_with(|c: char| c.is_ascii_lowercase()) {
                return id;
            }
        }
    }

    /// Reads what another instance wrote or deleted. A damaged file is left
    /// alone.
    pub fn refresh(&mut self) {
        let mut there = HashMap::new();
        for entry in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let Some(id) = name.to_str().and_then(|n| n.strip_suffix(".json")) else {
                continue;
            };
            let Ok(meta) = entry.metadata() else { continue };
            if is_id(id) && name != GONE && meta.is_file() && meta.len() <= LARGEST {
                let time = meta.modified().unwrap_or(UNIX_EPOCH);
                there.insert(id.to_owned(), (time, meta.len()));
            }
        }
        if there == self.seen {
            return;
        }
        for (id, stamp) in &there {
            if self.seen.get(id) == Some(stamp) {
                continue;
            }
            let text = std::fs::read(self.file(id)).unwrap_or_default();
            if let Ok(draft) = serde_json::from_slice::<Draft>(&text)
                && self.drafts.get(id) != Some(&draft)
            {
                self.drafts.insert(id.clone(), draft);
                self.turn += 1;
            }
        }
        let count = self.drafts.len();
        self.drafts.retain(|id, _| there.contains_key(id));
        self.turn += u64::from(self.drafts.len() != count);
        self.seen = there;
    }

    fn file(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    /// In force even when it cannot be written.
    fn keep(&mut self, id: &str, draft: Draft) -> io::Result<()> {
        let text = serde_json::to_vec(&draft).map_err(io::Error::other)?;
        self.drafts.insert(id.to_owned(), draft);
        self.turn += 1;
        std::fs::create_dir_all(&self.dir)?;
        let path = self.file(id);
        write(&path, &text)?;
        let meta = std::fs::metadata(&path)?;
        let time = meta.modified().unwrap_or(UNIX_EPOCH);
        self.seen.insert(id.to_owned(), (time, meta.len()));
        Ok(())
    }

    /// Saves a pedal as it is now; `from` is what it was copied from, for a
    /// new one.
    pub fn put(&mut self, id: &str, from: &str, work: Work) -> io::Result<()> {
        let draft = match self.drafts.get(id) {
            Some(d) if d.work == work => return Ok(()),
            Some(d) => Draft {
                touched: now().max(d.touched + 1),
                work,
                ..d.clone()
            },
            None => Draft {
                from: if is_id(from) { from } else { "vide" }.to_owned(),
                sent: None,
                touched: now(),
                work,
                of: None,
                rev: None,
                saved: None,
            },
        };
        self.keep(id, draft)
    }

    /// The marketplace calls the pedal `id` by the name `sent` from now on.
    pub fn set_sent(&mut self, id: &str, sent: &str) -> io::Result<()> {
        match self.drafts.get(id) {
            Some(d) if d.sent.as_deref() != Some(sent) => {
                let draft = Draft {
                    sent: Some(sent.to_owned()),
                    touched: now().max(d.touched + 1),
                    ..d.clone()
                };
                self.keep(id, draft)
            }
            _ => Ok(()),
        }
    }

    pub fn delete(&mut self, id: &str) -> io::Result<()> {
        let Some(draft) = self.drafts.get(id) else {
            return Ok(());
        };
        if let (Some(rev), Some(of)) = (draft.rev, draft.of.clone()) {
            let mut gone = self.gone();
            gone.push(Gone {
                id: id.to_owned(),
                rev,
                of,
            });
            self.keep_gone(&gone)?;
        }
        self.forget(id)
    }

    fn forget(&mut self, id: &str) -> io::Result<()> {
        match std::fs::remove_file(self.file(id)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        self.drafts.remove(id);
        self.seen.remove(id);
        self.turn += 1;
        Ok(())
    }

    fn gone(&self) -> Vec<Gone> {
        let text = std::fs::read(self.dir.join(GONE)).unwrap_or_default();
        serde_json::from_slice(&text).unwrap_or_default()
    }

    fn keep_gone(&self, gone: &[Gone]) -> io::Result<()> {
        let text = serde_json::to_vec(gone).map_err(io::Error::other)?;
        write(&self.dir.join(GONE), &text)
    }

    // The account ------------------------------------------------------------

    /// Something here is not in the account of `pseudo` yet.
    pub fn waits(&self, pseudo: &str) -> bool {
        self.drafts
            .values()
            .any(|d| d.waits() && d.of.as_deref().is_none_or(|of| of == pseudo))
            || self.gone().iter().any(|g| g.of == pseudo)
    }

    /// What to send to the account of `pseudo`; `left` is what it would not
    /// keep, as it was touched then.
    pub fn parcel(&self, pseudo: &str, left: &HashMap<String, u64>) -> Parcel {
        let mut parcel = Parcel {
            put: Vec::new(),
            said: HashMap::new(),
            more: false,
        };
        for g in self.gone().iter().filter(|g| g.of == pseudo) {
            parcel
                .put
                .push(serde_json::json!({ "id": g.id, "base": g.rev, "draft": null }));
        }
        let mut weight = 0;
        for (id, d) in &self.drafts {
            let other = d.of.as_deref().is_some_and(|of| of != pseudo);
            if !d.waits() || other || left.get(id) == Some(&d.touched) {
                continue;
            }
            let mut draft = serde_json::json!({
                "from": d.from, "touched": d.touched, "work": d.work,
            });
            if let Some(sent) = &d.sent {
                draft["sent"] = sent.as_str().into();
            }
            let one = serde_json::json!({ "id": id, "base": d.rev.unwrap_or(0), "draft": draft });
            let size = one.to_string().len();
            if weight > 0 && weight + size > HEAVIEST {
                parcel.more = true;
                break;
            }
            weight += size;
            parcel.said.insert(id.clone(), d.touched);
            parcel.put.push(one);
        }
        parcel
    }

    /// Takes in what the account of `pseudo` answered. `whole`: it told all
    /// it has. A pedal changed on both sides becomes two; a change outlives
    /// a deletion made elsewhere. The rules of the website (`follow.ts`).
    pub fn merge(
        &mut self,
        answer: &Answer,
        said: &HashMap<String, u64>,
        whole: bool,
        pseudo: &str,
    ) -> io::Result<()> {
        let of = Some(pseudo.to_owned());
        let ids: Vec<String> = self.drafts.keys().cloned().collect();
        for id in ids {
            let mut d = self.drafts[&id].clone();
            if let (Some(rev), Some(touched)) = (answer.took.get(&id), said.get(&id)) {
                d.of = of.clone();
                d.rev = Some(*rev);
                d.saved = Some(*touched);
            } else if whole && d.of == of && !answer.drafts.iter().any(|r| r.id == id) {
                // The account lost it: it goes there again.
                (d.rev, d.saved) = (None, None);
            }
            if d != self.drafts[&id] {
                self.keep(&id, d)?;
            }
        }
        let was = self.gone();
        let mut gone = was.clone();
        gone.retain(|g| g.of != pseudo || !answer.took.contains_key(&g.id));
        // Deleted while it was on its way there.
        for id in said.keys() {
            if let Some(rev) = answer.took.get(id)
                && !self.drafts.contains_key(id)
            {
                gone.push(Gone {
                    id: id.clone(),
                    rev: *rev,
                    of: pseudo.to_owned(),
                });
            }
        }
        for Row { id, rev, draft } in &answer.drafts {
            if !is_id(id) {
                continue;
            }
            if gone
                .iter()
                .any(|g| g.id == *id && g.of == pseudo && g.rev == *rev)
            {
                continue; // the next request takes it away
            }
            gone.retain(|g| !(g.id == *id && g.of == pseudo));
            let here = self.drafts.get(id).cloned();
            if here.as_ref().is_some_and(|d| d.rev == Some(*rev)) {
                continue;
            }
            let Some(draft) = draft else {
                match here {
                    Some(d) if d.waits() => self.keep(
                        id,
                        Draft {
                            of: of.clone(),
                            rev: Some(*rev),
                            ..d
                        },
                    )?,
                    _ => self.forget(id)?,
                }
                continue;
            };
            let Ok(mut next) = serde_json::from_value::<Draft>(draft.clone()) else {
                continue;
            };
            if crate::Made::read(next.work.pedal.clone()).is_err() {
                continue;
            }
            next.of = of.clone();
            next.rev = Some(*rev);
            next.saved = Some(next.touched);
            if let Some(d) = here.filter(|d| d.waits() && d.work != next.work) {
                let taken = |n: &str| {
                    let others = self.drafts.iter().filter(|(i, _)| *i != id);
                    let mut names = others.map(|(_, d)| d.work.name());
                    n == next.work.name() || names.any(|name| name == n)
                };
                let mut both = d.clone();
                both.work.rename_apart(taken);
                (both.sent, both.rev, both.saved) = (None, None, None);
                let id = self.fresh();
                self.keep(&id, both)?;
            }
            self.keep(id, next)?;
        }
        if gone != was {
            self.keep_gone(&gone)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Dir(PathBuf);
    impl Dir {
        fn new() -> Self {
            Self(std::env::temp_dir().join(format!("boreal-library-{}", random(10))))
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn named(name: &str) -> Work {
        let mut w = Work::empty();
        w.set_name(name);
        w
    }

    fn row(id: &str, rev: i64, work: &Work) -> Row {
        let draft = json!({ "from": "vide", "touched": 5, "work": work });
        Row {
            id: id.into(),
            rev,
            draft: Some(draft),
        }
    }

    #[test]
    fn two_instances_share_the_pedals() {
        let dir = Dir::new();
        let (mut a, mut b) = (Library::open(&dir.0), Library::open(&dir.0));
        a.put("one", "ember", named("FROST")).unwrap();
        b.refresh();
        assert_eq!(b.get("one").unwrap().work.name(), "FROST");
        let turn = b.turn();
        b.refresh();
        assert_eq!(b.turn(), turn, "nothing new");
        std::fs::write(dir.0.join("two.json"), "{").unwrap();
        b.put("three", "../x", named("BIRCH")).unwrap();
        a.refresh();
        assert_eq!(a.drafts().len(), 2, "the damaged one is left alone");
        assert_eq!(a.get("three").unwrap().from, "vide");
        a.delete("one").unwrap();
        b.refresh();
        assert!(b.get("one").is_none());
        assert!(dir.0.join("two.json").exists());
        for bad in ["", "../x", "A", ".a", "a.", "é"] {
            assert!(!is_id(bad), "{bad}");
        }
    }

    #[test]
    fn a_pedal_goes_to_the_account_and_back() {
        let dir = Dir::new();
        let mut here = Library::open(&dir.0);
        here.put("one", "vide", named("FROST")).unwrap();
        assert!(here.waits("sam"));
        let p = here.parcel("sam", &HashMap::new());
        assert_eq!((p.put.len(), p.put[0]["base"].as_i64()), (1, Some(0)));
        let took = HashMap::from([("one".to_owned(), 7)]);
        let answer = Answer {
            now: 7,
            took,
            ..Answer::default()
        };
        here.merge(&answer, &p.said, true, "sam").unwrap();
        assert!(!here.waits("sam"));
        // Changed elsewhere only: it is replaced.
        let there = Answer {
            now: 8,
            drafts: vec![row("one", 8, &named("ICE"))],
            ..Answer::default()
        };
        here.merge(&there, &HashMap::new(), false, "sam").unwrap();
        assert_eq!(here.get("one").unwrap().work.name(), "ICE");
        assert!(!here.waits("sam"));
        // Changed on both sides: two pedals.
        here.put("one", "", named("SNOW")).unwrap();
        let there = Answer {
            now: 9,
            drafts: vec![row("one", 9, &named("RAIN"))],
            ..Answer::default()
        };
        here.merge(&there, &HashMap::new(), false, "sam").unwrap();
        let mut names: Vec<_> = here.drafts().iter().map(|(_, d)| d.work.name()).collect();
        names.sort_unstable();
        assert_eq!(names, ["RAIN", "SNOW"]);
        // Deleted here: the account is told, then it is over.
        here.delete("one").unwrap();
        let p = here.parcel("sam", &HashMap::new());
        assert_eq!(p.put[0], json!({ "id": "one", "base": 9, "draft": null }));
        let took = p
            .said
            .keys()
            .map(|k| (k.clone(), 11))
            .chain([("one".into(), 10)]);
        let answer = Answer {
            now: 11,
            took: took.collect(),
            ..Answer::default()
        };
        here.merge(&answer, &p.said, false, "sam").unwrap();
        assert!(!here.waits("sam"));
        // Deleted elsewhere: it goes, unless it changed here since.
        let id = here.drafts()[0].0.to_owned();
        let away = |rev| Answer {
            now: rev,
            drafts: vec![Row {
                id: id.clone(),
                rev,
                draft: None,
            }],
            ..Answer::default()
        };
        here.put(&id, "", named("HAIL")).unwrap();
        here.merge(&away(12), &HashMap::new(), false, "sam")
            .unwrap();
        assert_eq!(here.get(&id).unwrap().work.name(), "HAIL");
        let sent = here.parcel("sam", &HashMap::new());
        let answer = Answer {
            now: 13,
            took: HashMap::from([(id.clone(), 13)]),
            ..Answer::default()
        };
        here.merge(&answer, &sent.said, false, "sam").unwrap();
        here.merge(&away(14), &HashMap::new(), false, "sam")
            .unwrap();
        assert!(here.drafts().is_empty());
    }

    /// Somebody else's pedals on the same computer stay out of an account.
    #[test]
    fn accounts_do_not_mix() {
        let dir = Dir::new();
        let mut here = Library::open(&dir.0);
        here.put("one", "vide", named("FROST")).unwrap();
        let took = HashMap::from([("one".to_owned(), 1)]);
        let answer = Answer {
            now: 1,
            took,
            ..Answer::default()
        };
        let said = here.parcel("sam", &HashMap::new()).said;
        here.merge(&answer, &said, true, "sam").unwrap();
        here.put("one", "", named("ICE")).unwrap();
        assert!(here.waits("sam") && !here.waits("alex"));
        assert!(here.parcel("alex", &HashMap::new()).put.is_empty());
    }
}
