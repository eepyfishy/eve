//! What eve keeps for one person, in the store eef shares between the nodes
//! of the network. It does not depend on any model. Everything says who it
//! came from; so far that is only what was claimed, never checked.
use crate::clock::When;
use crate::eef::Eef;
use crate::settings::Change;
use crate::tasks::{Job, Task};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const VERSION: u32 = 1;
const THREAD: u32 = 200;
const KEPT: u32 = 200;
/// What she knows is the last thing to run out: as many as eef gives at once.
const FACTS: u32 = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum By {
    Person,
    Eve,
}

/// In the brief of an answer that came from a picture.
pub const LOOKED: &str = "and told you what I saw";

/// One thing said in the one thread with a person.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Said {
    pub v: u32,
    pub by: By,
    pub text: String,
    /// The node it was said on.
    pub node: String,
    /// eve said it by herself: worth a notice where the person is.
    #[serde(default)]
    pub tell: bool,
    /// What a model reads instead, when the text holds what someone else wrote.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brief: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Fact {
    pub v: u32,
    pub text: String,
    /// How sure it is that this came from the person: "claimed".
    pub from: String,
    /// The node it was told on.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub node: String,
    /// When it was told, for one that was written down again since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since_ms: Option<i64>,
    /// When it stopped being true. It is kept: it is part of who they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub over_ms: Option<i64>,
}

impl Kept<Fact> {
    pub fn since(&self) -> i64 {
        self.is.since_ms.unwrap_or(self.at_ms)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Routine {
    pub title: String,
    /// What eve says then, in the person's own language.
    pub say: String,
    pub when: When,
}

/// Something eve would like to do, waiting for a yes.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Wish {
    Routine {
        routine: Routine,
    },
    ForgetFact {
        note: Value,
        text: String,
    },
    StopRoutine {
        note: Value,
        title: String,
    },
    /// On another node than they are at, which they did not name. The words of
    /// each task go along here, because a task does not keep them.
    Do {
        tasks: Vec<Task>,
        texts: Vec<String>,
    },
    /// A setting of the node they were at, when it was not plain that they
    /// wanted that.
    Change {
        change: Change,
        node: String,
        /// The node's name, for words.
        on: String,
    },
}

/// The reminder she gave last, for when they answer "later".
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Reminded {
    /// The entry in the thread.
    pub key: String,
    pub title: String,
    pub say: String,
}

/// A note with what the store knows about it.
#[derive(Clone, Debug)]
pub struct Kept<T> {
    pub note: Value,
    pub key: String,
    pub at_ms: i64,
    pub is: T,
}

/// A short name for a note, for buttons and moments.
pub fn key(note: &Value) -> String {
    let author = note["author"].as_str().unwrap_or_default();
    let hash = author
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("{hash:016x}-{}", note["number"])
}

#[cfg_attr(test, derive(Default))]
pub struct Memory {
    pub person: String,
    pub name: String,
    pub thread: Vec<Kept<Said>>,
    /// What is true now, the newest last.
    pub facts: Vec<Kept<Fact>>,
    /// What was true once, the one that ended last at the end.
    pub past: Vec<Kept<Fact>>,
    pub routines: Vec<Kept<Routine>>,
    pub wishes: Vec<Kept<Wish>>,
    /// What she asked eef to do and has not heard the end of.
    pub jobs: Vec<Kept<Job>>,
    /// Which question a node without a model asked the others to answer.
    pub help: Option<String>,
    /// What this person calls her, when it is not eve.
    pub called: Option<String>,
    /// How the person wants her to be with them, in their own words.
    pub manner: Option<String>,
    /// What she picked up from how they write.
    pub habits: crate::habits::Habits,
    pub reminded: Option<Reminded>,
}

fn notes<T: for<'a> Deserialize<'a>>(
    eef: &mut dyn Eef,
    person: &str,
    kind: &str,
    limit: u32,
) -> Result<Vec<Kept<T>>, String> {
    let ask = json!({"person": person, "kind": kind, "limit": limit});
    let answer = eef.call("store.notes", ask)?;
    let notes = answer["notes"].as_array().into_iter().flatten();
    // What a newer eve wrote and this one cannot read is left alone.
    Ok(notes
        .filter_map(|note| {
            Some(Kept {
                note: note["id"].clone(),
                key: key(&note["id"]),
                at_ms: note["at_ms"].as_i64()?,
                is: serde_json::from_value(note["change"]["data"].clone()).ok()?,
            })
        })
        .collect())
}

impl Memory {
    /// Her name with this person.
    pub fn her(&self) -> &str {
        self.called.as_deref().unwrap_or(crate::name::EVE)
    }

    pub fn load(eef: &mut dyn Eef, person: &str) -> Result<Self, String> {
        let mut value = |name: &str| {
            let answer = eef.call("store.get", json!({"person": person, "name": name}))?;
            Ok::<_, String>(answer["data"].as_str().map(str::to_owned))
        };
        let (name, help) = (value("name")?.unwrap_or_default(), value("help")?);
        let facts = notes::<Fact>(eef, person, "fact", FACTS)?;
        let (mut facts, mut past): (Vec<_>, Vec<_>) = facts
            .into_iter()
            .partition(|fact| fact.is.over_ms.is_none());
        facts.sort_by_key(Kept::since);
        past.sort_by_key(|fact| fact.is.over_ms);
        let mut value = |name: &str| {
            let answer = eef.call("store.get", json!({"person": person, "name": name}))?;
            Ok::<_, String>(answer["data"].as_str().map(str::to_owned))
        };
        let manner = value("manner")?.filter(|manner| !manner.is_empty());
        let called = value("called")?.filter(|name| !name.is_empty());
        let habits = eef.call("store.get", json!({"person": person, "name": "habits"}))?;
        // Those of a newer eve that this one cannot read count as none.
        let habits = serde_json::from_value(habits["data"].clone()).unwrap_or_default();
        let reminded = eef.call("store.get", json!({"person": person, "name": "reminded"}))?;
        Ok(Self {
            person: person.into(),
            name,
            help,
            called,
            manner,
            habits,
            reminded: serde_json::from_value(reminded["data"].clone()).ok(),
            thread: notes(eef, person, "said", THREAD)?,
            facts,
            past,
            routines: notes(eef, person, "routine", KEPT)?,
            wishes: notes(eef, person, "wish", KEPT)?,
            jobs: notes(eef, person, "job", KEPT)?,
        })
    }

    pub fn add(&self, eef: &mut dyn Eef, kind: &str, data: Value) -> Result<String, String> {
        let ask = json!({"person": self.person, "kind": kind, "data": data});
        Ok(key(&eef.call("store.add", ask)?["note"]))
    }

    pub fn set(&self, eef: &mut dyn Eef, name: &str, data: Value) -> Result<(), String> {
        let ask = json!({"person": self.person, "name": name, "data": data});
        eef.call("store.set", ask).map(drop)
    }

    /// A list of words under a name.
    pub fn listed(&self, eef: &mut dyn Eef, name: &str) -> Result<BTreeSet<String>, String> {
        let answer = eef.call("store.get", json!({"person": self.person, "name": name}))?;
        Ok(serde_json::from_value(answer["data"].clone()).unwrap_or_default())
    }

    pub fn forget(&self, eef: &mut dyn Eef, note: &Value) -> Result<(), String> {
        let ask = json!({"person": self.person, "note": note});
        eef.call("store.forget", ask).map(drop)
    }

    pub fn say(
        &self,
        eef: &mut dyn Eef,
        by: By,
        text: &str,
        node: &str,
        tell: bool,
    ) -> Result<String, String> {
        let said = Said {
            v: VERSION,
            by,
            text: text.trim().into(),
            node: node.into(),
            tell,
            brief: None,
        };
        self.add(eef, "said", json!(said))
    }

    /// Her answer, with what a model may know of it later.
    pub fn answer(
        &self,
        eef: &mut dyn Eef,
        text: &str,
        brief: Option<String>,
        node: &str,
    ) -> Result<String, String> {
        let said = Said {
            v: VERSION,
            by: By::Eve,
            text: text.trim().into(),
            node: node.into(),
            tell: false,
            brief,
        };
        self.add(eef, "said", json!(said))
    }

    /// How something she was asked to do ended.
    pub fn report(
        &self,
        eef: &mut dyn Eef,
        text: String,
        brief: Option<String>,
        node: &str,
    ) -> Result<String, String> {
        let said = Said {
            v: VERSION,
            by: By::Eve,
            text,
            node: node.into(),
            tell: true,
            brief,
        };
        self.add(eef, "said", json!(said))
    }

    /// It is over since then, or true again. What is written stays written:
    /// first the new note, then the old one goes.
    pub fn over(
        &self,
        eef: &mut dyn Eef,
        fact: &Kept<Fact>,
        over_ms: Option<i64>,
    ) -> Result<(), String> {
        let mut is = fact.is.clone();
        is.since_ms = Some(fact.since());
        is.over_ms = over_ms;
        self.add(eef, "fact", json!(is))?;
        self.forget(eef, &fact.note)
    }

    pub fn learn(&self, eef: &mut dyn Eef, text: &str, node: &str) -> Result<(), String> {
        // Models like to repeat what they were told they know.
        let plain = |text: &str| {
            let letters = text.chars().filter(|c| c.is_alphanumeric());
            letters.flat_map(char::to_lowercase).collect::<String>()
        };
        // "F1: likes tea" is a line of the list itself, copied.
        let text = match text.trim().split_once(':') {
            Some((name, rest))
                if name
                    .strip_prefix('F')
                    .is_some_and(|n| n.parse::<usize>().is_ok()) =>
            {
                rest.trim()
            }
            _ => text.trim(),
        };
        let known = self
            .facts
            .iter()
            .any(|fact| plain(&fact.is.text) == plain(text));
        if plain(text).is_empty() || known {
            return Ok(());
        }
        let fact = Fact {
            v: VERSION,
            text: text.into(),
            from: "claimed".into(),
            node: node.into(),
            since_ms: None,
            over_ms: None,
        };
        self.add(eef, "fact", json!(fact)).map(drop)
    }

    /// Whether she has this very routine already.
    pub fn has(&self, routine: &Routine) -> bool {
        self.routines.iter().any(|kept| {
            kept.is.when == routine.when && kept.is.title.eq_ignore_ascii_case(&routine.title)
        })
    }

    /// Ask for a yes, unless she is already waiting for the same one.
    pub fn wish(&self, eef: &mut dyn Eef, wish: Wish) -> Result<(), String> {
        let has = matches!(&wish, Wish::Routine { routine } if self.has(routine));
        if has || self.wishes.iter().any(|kept| kept.is == wish) {
            return Ok(());
        }
        self.add(eef, "wish", json!(wish)).map(drop)
    }

    /// What her newest message asked them to decide, while that is still the
    /// newest thing in the conversation.
    pub fn asked_last(&self) -> impl Iterator<Item = &Kept<Wish>> {
        let mut talk = self.thread.iter().rev().filter(|said| !said.is.tell);
        let hers = talk.next().is_some_and(|said| said.is.by == By::Eve);
        let since = talk
            .find(|said| said.is.by == By::Person)
            .map_or(i64::MAX, |said| said.at_ms);
        self.wishes
            .iter()
            .filter(move |wish| hers && wish.at_ms >= since)
    }

    /// The reminder their newest message comes right after.
    pub fn just_reminded(&self) -> Option<&Reminded> {
        let reminded = self.reminded.as_ref()?;
        let newest = self
            .thread
            .iter()
            .rposition(|said| said.is.by == By::Person)?;
        let before = self.thread.get(newest.checked_sub(1)?)?;
        let soon = self.thread[newest].at_ms - before.at_ms < 60 * crate::clock::MINUTE;
        (soon && before.key == reminded.key).then_some(reminded)
    }

    /// Whether she looked at the screen (else through the camera) last, and
    /// whether that was her last answer.
    pub fn looked(&self) -> Option<(bool, bool)> {
        let mut hers = self.thread.iter().rev();
        let mut hers = hers
            .by_ref()
            .filter(|said| said.is.by == By::Eve && !said.is.tell)
            .take(10)
            .enumerate();
        hers.find_map(|(at, said)| {
            let brief = said.is.brief.as_deref()?;
            brief
                .contains(LOOKED)
                .then(|| (brief.contains("at your screen"), at == 0))
        })
    }

    /// The person's last words, when nobody has answered them.
    pub fn unanswered(&self) -> Option<&Kept<Said>> {
        // A reminder that came in between is no answer.
        let last = self.thread.iter().rfind(|said| !said.is.tell);
        last.filter(|said| said.is.by == By::Person)
    }
}
