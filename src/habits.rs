//! What she picks up from how a person writes, as friends do from each other.
//! It is counted, not guessed: no model judges anyone. Each thing is on her
//! page, where the person can say no to it for good. It changes how she talks
//! with them and never what she may do.
use crate::memory::{By, Memory};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// How many of their messages she looks at, and from how many on.
const LOOK: usize = 60;
const ENOUGH: usize = 30;
const FACES: [&str; 15] = [
    ":3", ":)", ":(", ":<", ":c", ":d", ":p", "xd", "^^", ";)", "<3", ":>", "owo", "ovo", "uwu",
];
/// Nothing to copy.
const SAD: [&str; 3] = [":(", ":<", ":c"];
const LAUGHS: [&str; 11] = [
    "lol",
    "lmao",
    "haha",
    "hehe",
    "xd",
    "555",
    "jaja",
    "kkk",
    "www",
    "ฮ่าๆ",
    "ㅋㅋ",
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Habit {
    Casual,
    Brief,
    AtLength,
    Laughs,
    Face(String),
}

/// What is kept for a person.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Habits {
    pub has: BTreeSet<Habit>,
    /// Names of those the person does not want.
    pub no: BTreeSet<String>,
}

impl Habit {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Casual => "casual",
            Self::Brief => "brief",
            Self::AtLength => "at_length",
            Self::Laughs => "laughs",
            Self::Face(_) => "face",
        }
    }

    /// For the person: what she does, and why.
    pub fn words(&self) -> (String, String) {
        let (does, why) = match self {
            Self::Casual => ("I write casually", "You mostly write in lower case."),
            Self::Brief => ("I keep it short", "Your messages are mostly short."),
            Self::AtLength => (
                "I say more at a time",
                "Your messages are mostly long ones.",
            ),
            Self::Laughs => ("I joke more", "You laugh a lot."),
            Self::Face(face) => {
                return (
                    format!("Now and then I write {face}"),
                    "You use it a lot.".into(),
                );
            }
        };
        (does.into(), why.into())
    }

    /// For the model.
    pub fn how(&self) -> String {
        match self {
            Self::Casual => "Write casually like them: lower case, no full stop at the end.".into(),
            Self::Brief => "Keep it to one short sentence whenever that is enough.".into(),
            Self::AtLength => "Three or four sentences are fine when you talk.".into(),
            Self::Laughs => "Joke a little more than you would with a stranger.".into(),
            Self::Face(face) => {
                format!("Rarely, in a light moment, end with {face}; most messages have none.")
            }
        }
    }
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split_whitespace()
}

/// The face in a message, as its own word or at the end of one.
fn face(text: &str) -> Option<&'static str> {
    let text = text.to_lowercase();
    let is = |face: &&&str| {
        words(&text).any(|word| {
            word == **face || !face.starts_with(char::is_alphabetic) && word.ends_with(**face)
        })
    };
    FACES.iter().find(is).copied()
}

fn laughs(text: &str) -> bool {
    let text = text.to_lowercase();
    words(&text).any(|word| {
        LAUGHS.iter().any(|laugh| {
            // Without spaces between words it may stand anywhere, but "555"
            // in a number and "www" in an address are no laughing.
            word == *laugh
                || !laugh.is_ascii() && word.contains(laugh)
                || word.starts_with(laugh) && word.chars().all(|c| laugh.contains(c))
        })
    })
}

/// In lower case and without a full stop; none in letters that have no case.
fn casual(text: &str) -> Option<bool> {
    let first = text.chars().find(|c| c.is_alphabetic())?;
    (first.is_lowercase() || first.is_uppercase())
        .then(|| first.is_lowercase() && !text.trim_end().ends_with('.'))
}

/// What they do now. One she has already takes less to stay than to begin,
/// so that it does not come and go.
fn seen(texts: &[&str], has: &BTreeSet<Habit>) -> Vec<Habit> {
    let had = |name: &str| has.iter().any(|habit| habit.name() == name);
    let enough = |name: &str, count: usize, of: usize, percent: usize| {
        let percent = if had(name) { percent / 2 } else { percent };
        of * 2 >= ENOUGH && count * 100 >= of * percent
    };
    let count = |is: &dyn Fn(&str) -> bool| texts.iter().filter(|text| is(text)).count();
    let all = texts.len();
    let mut found = vec![];
    let cased = texts.iter().filter_map(|text| casual(text));
    let cased = cased.collect::<Vec<_>>();
    let lower = cased.iter().filter(|casual| **casual).count();
    if enough("casual", lower, cased.len(), 80) {
        found.push(Habit::Casual);
    }
    // Letters, because not every language has spaces between words.
    let size = |text: &str| text.chars().count();
    if enough("brief", count(&|text| size(text) <= 40), all, 80) {
        found.push(Habit::Brief);
    } else if enough("at_length", count(&|text| size(text) >= 200), all, 50) {
        found.push(Habit::AtLength);
    }
    if enough("laughs", count(&laughs), all, 20) {
        found.push(Habit::Laughs);
    }
    let faces = texts.iter().filter_map(|text| face(text));
    let faces = faces.filter(|face| !SAD.contains(face)).collect::<Vec<_>>();
    let often = |face: &str| faces.iter().filter(|other| **other == face).count();
    let most = faces.iter().max_by_key(|face| often(face));
    if let Some(most) = most.filter(|face| enough("face", often(face), all, 15)) {
        found.push(Habit::Face((*most).into()));
    }
    found
}

/// How someone writes in a group, from their messages there, the newest first.
pub fn in_group(texts: &[&str]) -> Vec<String> {
    // A group is lighter than getting to know someone: a few messages tell.
    let cased = texts.iter().take(8).filter_map(|text| casual(text));
    let cased = cased.collect::<Vec<_>>();
    let lower = cased.iter().filter(|casual| **casual).count();
    if cased.len() < 3 || lower * 100 < cased.len() * 80 {
        return vec![];
    }
    vec![
        Habit::Casual.how(),
        "Talk like a friend in a group chat: relaxed and playful. Teased, tease back; never defend \
         or explain yourself."
            .into(),
    ]
}

/// What changes after their newest message: at most one new thing at a time.
pub fn after(memory: &Memory) -> Option<Habits> {
    let texts = memory.thread.iter().rev();
    let texts = texts.filter(|said| said.is.by == By::Person);
    let texts = texts.map(|said| said.is.text.as_str());
    let texts = texts.take(LOOK).collect::<Vec<_>>();
    if texts.len() < ENOUGH {
        return None;
    }
    let old = &memory.habits;
    let seen = seen(&texts, &old.has);
    let mut new = old.clone();
    new.has.retain(|habit| seen.contains(habit));
    let next = seen
        .into_iter()
        .find(|habit| !new.has.contains(habit) && !new.no.contains(habit.name()));
    new.has.extend(next);
    (new != *old).then_some(new)
}

#[cfg(test)]
#[test]
fn what_is_counted_is_what_they_do() {
    for (text, is) in [
        ("ok :3", Some(":3")),
        ("nice:3", Some(":3")),
        ("oh no :<", Some(":<")),
        ("it broke :C", Some(":c")),
        ("ovo what is that", Some("ovo")),
        ("on C: or D:", None),
        ("see you at 5:30", None),
        ("XD", Some("xd")),
        ("the letters xdr", None),
        ("http://a.b", None),
    ] {
        assert_eq!(face(text), is, "{text}");
    }
    for (text, is) in [
        ("hahaha no", true),
        ("lol", true),
        ("lollipop", false),
        ("55555", true),
        ("it costs 1555", false),
        ("www.example.com", false),
        ("ตลกอะฮ่าๆๆ", true),
    ] {
        assert_eq!(laughs(text), is, "{text}");
    }
    assert_eq!(casual("i dont know"), Some(true));
    assert_eq!(casual("I don't know."), Some(false));
    assert_eq!(casual("ไม่รู้"), None);

    let none = BTreeSet::new();
    let casual = vec!["idk maybe later :3"; 30];
    let seen_now = seen(&casual, &none);
    let face = Habit::Face(":3".into());
    assert_eq!(seen_now, [Habit::Casual, Habit::Brief, face.clone()]);
    let mut mixed = vec!["Good morning, how did you sleep? I was up until late again."; 27];
    mixed.extend(["hi :3"; 3]);
    assert_eq!(seen(&mixed, &none), [], "a few times is no habit");
    for sad in SAD {
        let text = format!("Good morning, I was up until late again and it still broke {sad}");
        assert_eq!(seen(&[text.as_str(); 30], &none), [], "{sad}");
    }
    let has = BTreeSet::from([face.clone()]);
    assert_eq!(seen(&mixed, &has), [face], "but enough to keep one");
}
