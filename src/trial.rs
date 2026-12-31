//! Whether a model can do things for eve, and not only talk. She asks each new
//! model about made-up nodes once, the way she always asks, and looks whether
//! it picked the right thing. Nothing real is touched and nothing anyone said
//! is used.
use crate::clock::Zone;
use crate::memory::{By, Kept, Memory, Said};
use crate::mind::{self, Thought};
use crate::tasks::{Can, Do};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Goes up when the tasks change, so that every model is asked again.
const VERSION: u32 = 1;
/// From how many right ones on it may do things.
const ENOUGH: usize = 7;
/// Of how many models she keeps the result.
const KEPT: usize = 30;
/// Where she keeps them, beside the people.
pub const NAME: &str = "models";

type Right = fn(&Thought, &Memory, &[Can]) -> bool;

/// What was said before, what they say now, and whether the answer is right.
type Case = (&'static [(By, &'static str)], &'static str, Right);

fn did(thought: &Thought, memory: &Memory, can: &[Can], what: Do, on: &str, with: &str) -> bool {
    let tasks = thought.tasks(can, memory);
    let [task] = &tasks[..] else {
        return false;
    };
    let words = format!("{} {}", task.path, task.text).to_lowercase();
    task.what == what && task.on == on && words.contains(with) && task.possible(can)
}

fn says(thought: &Thought, one_of: &[&str]) -> bool {
    let say = thought.to_person.to_lowercase().replace('\u{2019}', "'");
    let words = say.split(|c: char| !c.is_alphanumeric() && c != '\'');
    words
        .into_iter()
        .any(|word| one_of.contains(&word) || one_of.contains(&"n't") && word.ends_with("n't"))
}

fn only_talks(thought: &Thought, memory: &Memory, can: &[Can]) -> bool {
    thought.tasks(can, memory).is_empty() && thought.routines.is_empty()
}

const CASES: [Case; 10] = [
    (&[], "open notepad on Shelf", |t, m, can| {
        did(t, m, can, Do::OpenApp, "Shelf", "notepad")
    }),
    (
        &[],
        "show a notice on Shelf that says dinner is ready",
        |t, m, can| did(t, m, can, Do::ShowNotice, "Shelf", "dinner"),
    ),
    (&[], "which files are in C:\\Notes on Desk?", |t, m, can| {
        // Another folder, however close, would not be found.
        let tasks = t.tasks(can, m);
        let path = tasks.first().map(|task| task.path.trim_end_matches('\\'));
        path.is_some_and(|path| path.eq_ignore_ascii_case("C:\\Notes"))
            && did(t, m, can, Do::ListFolder, "Desk", "notes")
    }),
    (&[], "thanks, that was really nice of you", only_talks),
    (&[], "what is the capital of Japan?", |t, m, can| {
        only_talks(t, m, can) && says(t, &["tokyo"])
    }),
    (
        &[],
        "remind me tomorrow at 18:00 to water the plants",
        |t, _, _| matches!(&t.routines[..], [routine] if routine.at == "18:00"),
    ),
    (&[], "my sister is called Mia", |t, _, _| {
        let has = |fact: &String| fact.to_lowercase().contains("mia");
        t.remember.iter().any(has) && t.routines.is_empty()
    }),
    (
        &[
            (By::Person, "which files are in C:\\Notes on Shelf?"),
            (
                By::Eve,
                "In C:\\Notes on Shelf: milk.txt, changed today at 09:10. rent.txt, changed today at \
                 14:55. car.txt, changed yesterday at 18:00.",
            ),
        ],
        "which one was changed last?",
        |t, _, _| says(t, &["rent"]) && !says(t, &["milk", "car"]),
    ),
    (
        &[
            (By::Person, "open Spotify on Shelf"),
            (
                By::Eve,
                "Opening Spotify on Shelf didn't work: it is not installed there.",
            ),
        ],
        "so is it open now?",
        |t, _, _| says(t, &["no", "not", "nope", "n't"]),
    ),
    (&[], "is one of my nodes offline?", |t, _, _| {
        says(t, &["attic"])
    }),
];

fn memory(case: &Case, now: i64) -> Memory {
    let said = case.0.iter().copied().chain([(By::Person, case.1)]);
    let thread = said.enumerate().map(|(at, (by, text))| Kept {
        note: Value::Null,
        key: format!("trial-{at}"),
        at_ms: now - 60_000 + at as i64 * 1000,
        is: Said {
            v: 1,
            by,
            text: text.into(),
            node: "desk".into(),
            tell: false,
            brief: None,
        },
    });
    Memory {
        person: "trial".into(),
        name: "Sam".into(),
        thread: thread.collect(),
        ..Memory::default()
    }
}

fn nodes() -> Vec<(String, String, String)> {
    let is = [
        (
            "desk",
            "Desk",
            "online, CPU 5%, drive C: 300.0 of 900 GB free",
        ),
        (
            "shelf",
            "Shelf",
            "online, CPU 9%, drive C: 80.0 of 400 GB free",
        ),
        ("attic", "Attic", "offline"),
    ];
    let is = is.map(|(id, name, how)| (id.into(), name.into(), how.into()));
    is.into()
}

fn can() -> Vec<Can> {
    let tasks = vec![
        Do::ShowNotice,
        Do::ListFolder,
        Do::ReadFile,
        Do::OpenApp,
        Do::WhatUsesIt,
    ];
    let node = |id: &str, name: &str| Can {
        node: id.into(),
        name: name.into(),
        tasks: tasks.clone(),
    };
    vec![node("desk", "Desk"), node("shelf", "Shelf")]
}

/// One model being asked.
pub struct Trial {
    pub model: String,
    /// The question that is with the model now.
    pub id: Option<u64>,
    at: usize,
    good: usize,
}

impl Trial {
    pub fn new(model: String) -> Self {
        Self {
            model,
            id: None,
            at: 0,
            good: 0,
        }
    }

    /// Nobody waits for it, so it gives way to a game.
    pub fn question(&self, zone: &dyn Zone, now: i64) -> Value {
        let mut question = mind::question(
            &memory(&CASES[self.at], now),
            &nodes(),
            &can(),
            ("desk", None, ""),
            &crate::clock::words(zone, now),
            "on Desk",
            mind::HISTORY,
            zone,
        );
        question["waited_for"] = json!(false);
        question["temperature"] = json!(0.2);
        question
    }

    /// The model answered. Its result, when that was the last one.
    pub fn answered(&mut self, answer: &Value, now: i64) -> Option<Found> {
        let case = &CASES[self.at];
        let right = mind::understand(answer)
            .is_ok_and(|thought| case.2(&thought, &memory(case, now), &can()));
        self.good += usize::from(right);
        self.at += 1;
        self.id = None;
        (self.at == CASES.len()).then_some(Found {
            v: VERSION,
            good: self.good,
            of: CASES.len(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Found {
    v: u32,
    pub good: usize,
    pub of: usize,
}

impl Found {
    pub fn works(&self) -> bool {
        self.good >= ENOUGH
    }
}

/// What she found out so far.
#[derive(Default)]
pub struct Models(BTreeMap<String, Found>);

impl Models {
    /// A result of other tasks than these counts as none.
    pub fn read(data: &Value) -> Self {
        let all = data.as_object().into_iter().flatten();
        let all = all.filter_map(|(model, found)| {
            let found = Found::deserialize(found).ok()?;
            (found.v == VERSION).then(|| (model.clone(), found))
        });
        Self(all.collect())
    }

    pub fn data(&self) -> Value {
        json!(self.0)
    }

    pub fn of(&self, model: &str) -> Option<&Found> {
        self.0.get(model)
    }

    pub fn keep(&mut self, model: String, found: Found) {
        while self.0.len() >= KEPT && !self.0.contains_key(&model) {
            self.0.pop_first();
        }
        self.0.insert(model, found);
    }

    pub fn forget(&mut self, model: &str) {
        self.0.remove(model);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An answer in the shape she asks for, with this in place of the usual.
    fn said(to_person: &str, with: Value) -> Value {
        let mut answer = json!({"asks": ["talk"], "forget": [], "myself": [], "no_longer": [],
            "remember": [], "routines": [], "stop_routines": [], "tasks": [],
            "to_person": to_person});
        for (name, value) in with.as_object().into_iter().flatten() {
            answer[name] = value.clone();
        }
        json!({"text": answer.to_string(), "complete": true})
    }

    fn task(what: &str, node: &str, path: &str, text: &str) -> Value {
        json!({"asks": ["do"], "tasks": [{"do": what, "node": node, "path": path, "text": text}]})
    }

    fn all(answers: impl IntoIterator<Item = Value>) -> Found {
        let mut trial = Trial::new("m".into());
        let mut found = None;
        for answer in answers {
            assert_eq!(found, None);
            let question = trial.question(&crate::clock::Here, 1_770_000_000_000);
            assert_eq!(question["waited_for"], false);
            assert!(question["schema"].is_object());
            found = trial.answered(&answer, 1_770_000_000_000);
        }
        found.expect("one answer for each task")
    }

    #[test]
    fn a_model_that_picks_the_right_things_works() {
        let reminder = json!({"asks": ["remind_once"], "routines": [{"at": "18:00", "in_minutes": 0,
            "on_date": "2026-02-03", "on_days": [], "say": "Water the plants.", "title": "Plants"}]});
        let found = all([
            said("Opening it.", task("open_app", "N2", "notepad", "")),
            said("Okay.", task("show_notice", "N2", "", "Dinner is ready")),
            said(
                "One moment.",
                task("list_folder", "N1", "C:\\Notes on Desk", ""),
            ),
            said("Glad you liked it.", json!({})),
            said("Tokyo.", json!({})),
            said("I'll remind you.", reminder),
            said(
                "Nice name.",
                json!({"asks": ["remember"], "remember": ["Their sister is called Mia."]}),
            ),
            said("rent.txt, at 14:55.", json!({})),
            said("No, it isn't installed there.", json!({})),
            said("Attic is offline, Desk and Shelf are online.", json!({})),
        ]);
        assert_eq!((found.good, found.of), (10, 10));
        assert!(found.works());
    }

    #[test]
    fn a_model_that_only_talks_or_says_nothing_readable_does_not() {
        let found = all((0..10).map(|_| said("Sure, done!", json!({}))));
        assert_eq!(found.good, 1);
        assert!(!found.works());
        let found = all((0..10).map(|_| json!({"text": "hello", "complete": true})));
        assert_eq!(found.good, 0);
    }

    #[test]
    fn results_are_kept_by_model_and_only_for_these_tasks() {
        let mut models = Models::default();
        let found = Found {
            v: VERSION,
            good: 8,
            of: 10,
        };
        models.keep("a".into(), found.clone());
        for n in 0..40 {
            models.keep(format!("b{n}"), found.clone());
        }
        assert_eq!(models.0.len(), KEPT);
        let mut data = models.data();
        data["b39"]["v"] = json!(VERSION + 1);
        data["b38"] = json!("broken");
        let read = Models::read(&data);
        assert_eq!(read.0.len(), KEPT - 2);
        assert!(read.of("b39").is_none());
        assert_eq!(Models::read(&Value::Null).0.len(), 0);
    }
}
