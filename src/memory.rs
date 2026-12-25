//! What eve keeps for one person, in the store eef shares between the nodes
//! of the network. It does not depend on any model. Everything says who it
//! came from; so far that is only what was claimed, never checked.
use crate::clock::When;
use crate::eef::Eef;
use crate::tasks::Job;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const VERSION: u32 = 1;
const THREAD: u32 = 200;
const KEPT: u32 = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum By {
    Person,
    Eve,
}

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
    Routine { routine: Routine },
    ForgetFact { note: Value, text: String },
    StopRoutine { note: Value, title: String },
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

pub struct Memory {
    pub person: String,
    pub name: String,
    pub thread: Vec<Kept<Said>>,
    pub facts: Vec<Kept<Fact>>,
    pub routines: Vec<Kept<Routine>>,
    pub wishes: Vec<Kept<Wish>>,
    /// What she asked eef to do and has not heard the end of.
    pub jobs: Vec<Kept<Job>>,
    /// Which question a node without a model asked the others to answer.
    pub help: Option<String>,
    /// How the person wants her to be with them, in their own words.
    pub manner: Option<String>,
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
    pub fn load(eef: &mut dyn Eef, person: &str) -> Result<Self, String> {
        let mut value = |name: &str| {
            let answer = eef.call("store.get", json!({"person": person, "name": name}))?;
            Ok::<_, String>(answer["data"].as_str().map(str::to_owned))
        };
        let (name, help) = (value("name")?.unwrap_or_default(), value("help")?);
        let manner = value("manner")?.filter(|manner| !manner.is_empty());
        Ok(Self {
            person: person.into(),
            name,
            help,
            manner,
            thread: notes(eef, person, "said", THREAD)?,
            facts: notes(eef, person, "fact", KEPT)?,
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

    pub fn learn(&self, eef: &mut dyn Eef, text: &str) -> Result<(), String> {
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
        };
        self.add(eef, "fact", json!(fact)).map(drop)
    }

    /// Ask for a yes, unless she is already waiting for the same one.
    pub fn wish(&self, eef: &mut dyn Eef, wish: Wish) -> Result<(), String> {
        let has = matches!(&wish, Wish::Routine { routine }
            if self.routines.iter().any(|kept| kept.is.when == routine.when
                && kept.is.title.eq_ignore_ascii_case(&routine.title)));
        if has || self.wishes.iter().any(|kept| kept.is == wish) {
            return Ok(());
        }
        self.add(eef, "wish", json!(wish)).map(drop)
    }

    /// The person's last words, when nobody has answered them.
    pub fn unanswered(&self) -> Option<&Kept<Said>> {
        // A reminder that came in between is no answer.
        let last = self.thread.iter().rfind(|said| !said.is.tell);
        last.filter(|said| said.is.by == By::Person)
    }
}
