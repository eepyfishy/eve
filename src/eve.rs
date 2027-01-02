//! eve herself: always there, doing nothing until something happens. What
//! happens comes in one at a time: someone wrote, a moment came, another node
//! remembered something, a model answered.
use crate::clock::{self, MINUTE, Zone};
use crate::eef::{Eef, answer};
use crate::group::Groups;
use crate::memory::{By, Kept, LOOKED, Memory, Reminded, Wish};
use crate::settings::{
    self, Change, Named, asks_figures, asks_state, asks_where, called, looks_again,
    may_want_a_look, meant, names_node, only_names, speaks_of, told_to, told_to_look, told_to_use,
    wants_sense,
};
use crate::tasks::{self, Can, Do, Job, Task};
use crate::trial::{Found, Models, Trial};
use crate::watch::{KINDS, Watch};
use crate::{habits, mind, name, page, sums, trial, units};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// A question that waited longer than this is not answered by itself.
const FRESH: i64 = 60 * MINUTE;
/// How soon she tries again when no model could be asked, such as while the PC
/// that lends one is off; later ones wait as long as the last.
const TRIES: [i64; 4] = [MINUTE / 6, MINUTE / 2, MINUTE, 2 * MINUTE];
/// How long after they talked she tries a new model.
const TRIAL_AFTER: i64 = 2 * MINUTE;
/// And when it could not be asked.
const TRIAL_AGAIN: i64 = 10 * MINUTE;
/// Another node's news is worth a notice only for this long.
const NEWS: i64 = 15 * MINUTE;
/// From how many percent on the page says how full her memory is, and from
/// how many on she says so once by herself.
pub const SOON: u64 = 80;
const NEARLY: u64 = 90;
/// Letters of what a person says about how she should be with them.
const MANNER: usize = 600;

pub struct Thinking {
    id: u64,
    person: String,
    /// The words it is about.
    key: String,
    history: usize,
    /// What was open to her when she asked.
    can: Vec<Can>,
    /// The keys of the facts it was shown, in their order.
    facts: Vec<String>,
    /// The model answered once already, with nothing readable.
    again: bool,
    /// The model is looking or listening for her.
    sense: Option<Do>,
    /// What she did before that, to say with the answer.
    first: String,
    /// She works something out and does not speak yet.
    works: bool,
}

pub struct Eve {
    /// Which of the people she knows uses this PC's account.
    here: PathBuf,
    pub person: Option<String>,
    pub node: String,
    pub uses: BTreeSet<String>,
    pub thinking: Option<Thinking>,
    /// What she worked out, and for which words.
    worked: Option<(String, Option<String>)>,
    /// Why the last question has no answer, and whose question it was.
    pub trouble: Option<(String, String)>,
    /// When she tries again by herself, and how often she did.
    later: Option<i64>,
    tries: usize,
    /// Whether eefn takes a temperature with a question.
    steady: bool,
    /// The model that answered last, by its name.
    pub model: Option<String>,
    /// What each model she thought with can do.
    pub models: Models,
    pub trial: Option<Trial>,
    /// When she goes on with it.
    trial_at: Option<i64>,
    /// What she kept about what she just said she does not know.
    kept: Option<String>,
    /// The person pressed "forget everything about me" once.
    pub sure: bool,
    pub new_name: bool,
    /// Entries this node has already seen, so each is told once.
    told: BTreeSet<String>,
    watch: Watch,
    /// The jobs that have started, as far as this node heard.
    pub running: BTreeSet<String>,
    /// The page as eefn has it.
    shown: Value,
    /// How full her memory of who is here is, in percent.
    pub full: u64,
    /// The entry that was heard and not written. Anyone may have said it.
    heard: Option<String>,
    pub groups: Groups,
    pub zone: Box<dyn Zone>,
    clock: fn() -> i64,
}

/// The home folder of whoever's account she runs in, from where her own is.
fn home(here: &std::path::Path) -> Option<String> {
    let path = here.to_str()?;
    let end = ["\\AppData\\", "/.local/", "/Library/"]
        .into_iter()
        .find_map(|below| path.find(below))?;
    Some(path[..end].into())
}

/// Which time she asks the model about one message.
#[derive(Clone, Copy, PartialEq)]
enum Again {
    First,
    /// It said nothing readable.
    Same,
    /// Without anything to do, only to talk.
    NoTasks,
    /// The same, after she said that she has no data on what anyone knows.
    Knows,
    /// She said she knows nothing of what she did keep.
    Kept,
    /// It took another time for a reminder that waits for their yes as a no.
    Moves,
}

/// Whether her words have what is free, and not only how large the drive is.
fn tells_room(say: &str, real: &str) -> bool {
    let free = real.split("drive ").skip(1).filter_map(|part| {
        let part = part.split(" of ").next()?;
        part.split_whitespace().last()?.split('.').next()
    });
    let said = say.split(|c: char| !c.is_ascii_digit()).collect::<Vec<_>>();
    free.into_iter().all(|free| said.contains(&free))
}

/// Without the heat, which has nothing to do with room.
fn room_only(real: &str) -> String {
    let parts = real.split("graphics card at ");
    let mut parts = parts.map(|part| part.split_once("\u{b0}C, ").map_or(part, |(_, rest)| rest));
    let first = parts.next().unwrap_or_default().to_owned();
    first + &parts.collect::<String>()
}

/// What is kept for a name: nothing for her own.
fn kept_as(her: &str) -> &str {
    if her == name::EVE { "" } else { her }
}

/// Whether every number in her words is one of these.
fn same_figures(say: &str, real: &str) -> bool {
    let numbers = |text: &str| {
        let parts = text.split(|c: char| !c.is_ascii_digit() && c != '.');
        let parts = parts.filter_map(|part| part.trim_matches('.').parse::<f64>().ok());
        parts.collect::<Vec<_>>()
    };
    let real = numbers(real);
    let known = |number: &f64| real.iter().any(|is| (is - number).abs() < 0.6);
    numbers(say).iter().all(known)
}

/// She has no reminder, only something they told her.
fn no_reminder(say: &str) -> String {
    let mut say = say.to_owned();
    for claim in [
        "I have a reminder set for",
        "I have a reminder for",
        "I've set a reminder for",
    ] {
        say = say.replace(claim, "you have");
    }
    say
}

/// The drives and the heat, out of how a node is in words.
fn figures(name: &str, how: &str) -> Option<String> {
    let is = |part: &&str| part.starts_with("drive ") || part.ends_with("\u{b0}C");
    let parts = how.split(", ").filter(is).map(|part| {
        if part.ends_with('C') {
            format!("graphics card at {part}")
        } else {
            part.to_owned()
        }
    });
    let parts = parts.collect::<Vec<_>>().join(", ");
    (!parts.is_empty()).then(|| format!("{name}: {parts}."))
}

#[cfg(test)]
#[test]
fn now_asks_again_where_they_are() {
    let asks = |text: &str, before: &[&str]| asks_where(text, before.iter().copied());
    for text in [
        "eve where am i",
        "what am i usaing",
        "which pc am I on right now?",
        "Where am I",
    ] {
        assert!(asks(text, &[]), "{text}");
    }
    assert!(asks(
        "now",
        &["now?", "what abt now", "eve where am i", "hi"]
    ));
    assert!(!asks("now", &["is it raining", "where am i"]));
    assert!(!asks("now", &[]));
    for text in [
        "where am i in the world",
        "where are my keys",
        "what am i doing wrong",
        "what should i do now",
    ] {
        assert!(!asks(text, &["where am i"]), "{text}");
    }
}

#[cfg(test)]
#[test]
fn only_the_figures_they_ask_for_are_said() {
    let how = "online, CPU 5%, graphics card 4%, 60 \u{b0}C, drive C: 300.0 of 900 GB free";
    let is = "Desk: graphics card at 60 \u{b0}C, drive C: 300.0 of 900 GB free.";
    assert_eq!(figures("Desk", how).as_deref(), Some(is));
    assert_eq!(figures("Desk", "offline"), None);
    assert!(same_figures("You have 300 of 900 GB free.", is));
    assert_eq!(
        room_only("Desk: graphics card at 60 \u{b0}C, drive C: 300.0 of 900 GB free."),
        "Desk: drive C: 300.0 of 900 GB free."
    );
    let real = "Shelf: drive C: 100.0 of 400 GB free.";
    assert!(!tells_room("Shelf hat 400 GB frei.", real));
    assert!(tells_room("Shelf hat 100 GB frei.", real));
    assert!(!same_figures("It has 900.0 of 900 GB, so 100 percent.", is));
    assert_eq!(
        no_reminder("On Thursday, I have a reminder set for your dentist."),
        "On Thursday, you have your dentist."
    );
    assert!(settings::turn_it_on("ok then turn that on"));
    assert!(settings::turn_it_on("enable it pls"));
    for no in [
        "ok",
        "dont turn that on",
        "turn on the camera",
        "what does that turn on",
    ] {
        assert!(!settings::turn_it_on(no), "{no}");
    }
    assert!(settings::means_all(
        "which of my nodes has the most free space"
    ));
    assert!(!settings::means_all("how much space do i have left"));
    assert!(settings::speaks_of_room(
        "whats taking up space on my drive"
    ));
    assert!(settings::speaks_of_room(
        "my drive is almost full what do i do"
    ));
    assert!(!settings::speaks_of_room("i drive to work"));
    assert!(settings::speaks_of_room("Wie viel Platz habe ich noch?"));
    assert!(settings::speaks_of_load("why is my pc so slow"));
    assert!(!settings::speaks_of_load("what is 7+8*2"));
    for (text, asks) in [
        ("is my disk full", true),
        ("how much space do i have left", true),
        ("is my gpu too hot", true),
        ("what is using my disk", false),
        ("i need more space for myself", false),
        ("how do i free up space", false),
        ("whats eating my ram", false),
        ("why is space black", false),
        ("how hot is the sun", false),
    ] {
        assert_eq!(asks_figures(text), asks, "{text}");
    }
}

impl Eve {
    pub fn new(folder: PathBuf, zone: Box<dyn Zone>, clock: fn() -> i64) -> Self {
        Self {
            here: folder.join("here.json"),
            person: None,
            node: String::new(),
            uses: BTreeSet::new(),
            thinking: None,
            worked: None,
            trouble: None,
            later: None,
            tries: 0,
            steady: true,
            model: None,
            models: Models::default(),
            trial: None,
            trial_at: None,
            kept: None,
            sure: false,
            new_name: false,
            told: BTreeSet::new(),
            watch: Watch::default(),
            running: BTreeSet::new(),
            shown: Value::Null,
            full: 0,
            heard: None,
            groups: Groups::new(folder.join("groups.json")),
            zone,
            clock,
        }
    }

    fn people(&self, eef: &mut dyn Eef) -> Result<Vec<String>, String> {
        let people = eef.call("people.list", json!({}))?;
        Ok(serde_json::from_value(people["people"].clone()).unwrap_or_default())
    }

    /// Begin, or begin again: she goes on where she was.
    pub fn start(&mut self, eef: &mut dyn Eef) -> Result<(), String> {
        self.about(eef)?;
        let people = self.people(eef)?;
        let here = std::fs::read(&self.here).ok();
        self.person = here
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .filter(|person| people.contains(person));
        for person in &people {
            let memory = Memory::load(eef, person)?;
            self.told
                .extend(memory.thread.iter().map(|said| said.key.clone()));
            self.think(eef, &memory)?;
        }
        self.in_groups(eef)?;
        self.room(eef)?;
        self.show(eef)
    }

    fn about(&mut self, eef: &mut dyn Eef) -> Result<(), String> {
        let about = eef.call("about", json!({}))?;
        self.node = about["node"].as_str().unwrap_or_default().into();
        self.uses = serde_json::from_value(about["uses"].clone()).unwrap_or_default();
        if !self.uses.contains("status") {
            self.watch.forget();
        }
        Ok(())
    }

    fn is(&mut self, person: Option<String>) -> Result<(), String> {
        let done = match &person {
            Some(person) => std::fs::write(&self.here, json!(person).to_string()),
            None => std::fs::remove_file(&self.here),
        };
        done.map_err(|_| "who is here could not be kept".to_owned())?;
        self.person = person;
        self.sure = false;
        self.new_name = false;
        Ok(())
    }

    /// How long until she tries again by herself.
    pub fn waits(&self) -> Option<std::time::Duration> {
        let next = [self.later, self.trial_at].into_iter().flatten().min()?;
        let left = next - (self.clock)();
        Some(std::time::Duration::from_millis(left.max(0) as u64))
    }

    /// Something happened: a line from eefn.
    pub fn hear(&mut self, eef: &mut dyn Eef, line: &Value) -> Result<(), String> {
        match line["event"].as_str() {
            Some("page") => {
                let text = |name: &str| line[name].as_str().unwrap_or_default();
                self.done(eef, text("name"), text("value"))?;
            }
            Some("time") => self.moment(eef, line)?,
            Some("store") => self.news(eef, line)?,
            Some("status") => self.status(eef, line)?,
            Some("job") => self.job(eef, line)?,
            Some("later") => {
                // Whichever comes first is meant.
                let tries = self
                    .trial_at
                    .filter(|at| self.later.is_none_or(|l| *at < l));
                if tries.is_some() {
                    self.trial_at = None;
                    self.try_model(eef)?;
                } else if self.later.take().is_some()
                    && let Some(person) = self.person.clone()
                {
                    let memory = Memory::load(eef, &person)?;
                    self.think(eef, &memory)?;
                }
            }
            Some("group") => {}
            Some(_) => return Ok(()),
            None if self.tries_with(line) => self.tried(eef, line)?,
            None => match self.groups.thought(eef, line) {
                Ok(false) => self.thought(eef, line)?,
                done => {
                    if let Err(why) = done {
                        self.miss(eef, "group", &why);
                    }
                    // Someone may have written in private meanwhile.
                    for person in self.people(eef)? {
                        let memory = Memory::load(eef, &person)?;
                        self.think(eef, &memory)?;
                    }
                }
            },
        }
        if line["event"] != "status" {
            self.in_groups(eef)?;
        }
        self.room(eef)?;
        self.show(eef)
    }

    /// What is new in the groups. The private chat goes first.
    fn in_groups(&mut self, eef: &mut dyn Eef) -> Result<(), String> {
        self.about(eef)?;
        self.groups.load(eef, self.uses.contains("groups"));
        if self.thinking.is_none() && !self.is_trying() && self.uses.contains("models") {
            let now = (self.clock)();
            let words = clock::words(&*self.zone, now);
            self.groups.think(eef, &self.node, now, &words);
        }
        if let Some(person) = self.person.clone()
            && let Some(say) = self.groups.notice(&self.node)
        {
            self.tell(eef, &person, &say)?;
        }
        Ok(())
    }

    fn done(&mut self, eef: &mut dyn Eef, name: &str, value: &str) -> Result<(), String> {
        let value = value.trim();
        if self.groups.done(eef, name, value) {
            return Ok(());
        }
        match (name, self.person.clone()) {
            ("i-am", _) => {
                if self.people(eef)?.iter().any(|person| person == value) {
                    self.is(Some(value.into()))?;
                }
            }
            ("call-me", _) if !value.is_empty() => {
                let person = eef.call("people.add", json!({}))?;
                let person = person["person"].as_str().ok_or("nobody was added")?;
                let name = value.chars().take(60).collect::<String>();
                Memory::load(eef, person)?.set(eef, "name", json!(name))?;
                self.is(Some(person.into()))?;
            }
            ("someone-new", _) => self.new_name = true,
            ("not-me", _) => self.is(None)?,
            ("say", Some(person)) if !value.is_empty() => {
                let mut memory = Memory::load(eef, &person)?;
                if let Some(her) = crate::name::given(value) {
                    memory.set(eef, "called", json!(kept_as(&her)))?;
                    memory.called = Some(her).filter(|her| her != crate::name::EVE);
                }
                let key = memory.say(eef, By::Person, value, &self.node, false)?;
                self.told.insert(key);
                self.trouble = None;
                let asked = memory.asked_last().cloned().collect::<Vec<_>>();
                let turns_on = |wish: &Kept<Wish>| {
                    let Wish::Change { change, .. } = &wish.is else {
                        return false;
                    };
                    json!(change)["permission"]["on"] == true
                };
                let again = asked.iter().all(turns_on) && settings::turn_it_on(value);
                let value = crate::name::without(value, memory.called.as_deref());
                let short = crate::name::before(value, memory.her());
                if let Some(yes) = mind::yes_or_no(short).or(again.then_some(true)) {
                    if !asked.is_empty() {
                        return self.decided(eef, &memory, &asked, yes);
                    }
                }
                let mut memory = Memory::load(eef, &person)?;
                if let Some(habits) = habits::after(&memory) {
                    memory.set(eef, "habits", json!(habits))?;
                    memory.habits = habits;
                }
                self.think(eef, &memory)?;
            }
            ("try-model", _) => self.try_again(eef)?,
            ("not-that" | "that-again", Some(person)) => {
                let memory = Memory::load(eef, &person)?;
                let mut habits = memory.habits.clone();
                if name == "not-that" {
                    let is = habits
                        .has
                        .iter()
                        .find(|habit| habit.name() == value)
                        .cloned();
                    if let Some(habit) = is {
                        habits.has.remove(&habit);
                        habits.no.insert(value.into());
                    }
                } else {
                    // It comes back by itself when they still do it.
                    habits.no.clear();
                }
                memory.set(eef, "habits", json!(habits))?;
            }
            ("again", Some(person)) => {
                self.trouble = None;
                let memory = Memory::load(eef, &person)?;
                self.think(eef, &memory)?;
            }
            ("yes" | "no", Some(person)) => {
                let memory = Memory::load(eef, &person)?;
                if let Some(wish) = memory.wishes.iter().find(|wish| wish.key == value) {
                    if name == "yes" {
                        let say = self.grant(eef, &memory, wish)?;
                        if matches!(wish.is, Wish::Change { .. }) {
                            let key = memory.say(eef, By::Eve, &say, &self.node, false)?;
                            self.told.insert(key);
                        }
                    }
                    memory.forget(eef, &wish.note)?;
                }
            }
            ("her-name", Some(person)) => {
                let memory = Memory::load(eef, &person)?;
                if value.is_empty() {
                    memory.set(eef, "called", json!(""))?;
                } else if let Some(her) = crate::name::fits(value) {
                    memory.set(eef, "called", json!(kept_as(&her)))?;
                }
            }
            ("manner", Some(person)) => {
                let manner = value.chars().take(MANNER).collect::<String>();
                let memory = Memory::load(eef, &person)?;
                memory.set(eef, "manner", json!(manner))?;
            }
            ("forget-fact", Some(person)) => {
                let memory = Memory::load(eef, &person)?;
                let mut all = memory.facts.iter().chain(&memory.past);
                if let Some(fact) = all.find(|fact| fact.key == value) {
                    memory.forget(eef, &fact.note)?;
                }
            }
            ("fact-over" | "fact-true", Some(person)) => {
                let memory = Memory::load(eef, &person)?;
                let (from, over) = if name == "fact-over" {
                    (&memory.facts, Some((self.clock)()))
                } else {
                    (&memory.past, None)
                };
                if let Some(fact) = from.iter().find(|fact| fact.key == value) {
                    memory.over(eef, fact, over)?;
                }
            }
            ("stop-routine", Some(person)) => {
                let memory = Memory::load(eef, &person)?;
                if let Some(routine) = memory.routines.iter().find(|r| r.key == value) {
                    self.stop(eef, &memory, &routine.key, &routine.note)?;
                }
            }
            ("leave", Some(person)) => {
                let memory = Memory::load(eef, &person)?;
                if memory.jobs.iter().any(|job| job.is.job == value) {
                    // eef says how it ended, also when it was too late.
                    eef.call("job.withdraw", json!({"job": value}))?;
                }
            }
            ("quiet" | "warn", Some(person)) if KINDS.iter().any(|(kind, _)| *kind == value) => {
                let memory = Memory::load(eef, &person)?;
                let mut quiet = memory.listed(eef, "quiet")?;
                if name == "quiet" {
                    quiet.insert(value.into());
                } else {
                    quiet.remove(value);
                }
                memory.set(eef, "quiet", json!(quiet))?;
            }
            ("forget-me", Some(_)) => self.sure = true,
            ("keep-me", _) => self.sure = false,
            ("forget-me-now", Some(person)) if self.sure => {
                eef.call("people.remove", json!({"person": person}))?;
                self.is(None)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// They answered her question in the thread, which counts like the buttons.
    fn decided(
        &mut self,
        eef: &mut dyn Eef,
        memory: &Memory,
        asked: &[Kept<Wish>],
        yes: bool,
    ) -> Result<(), String> {
        let mut say = Vec::new();
        for wish in asked {
            if yes {
                say.push(self.grant(eef, memory, wish)?);
            }
            memory.forget(eef, &wish.note)?;
        }
        if !yes {
            say.push("Okay, I won't.".into());
        }
        let key = memory.say(eef, By::Eve, &say.join("\n"), &self.node, false)?;
        self.told.insert(key);
        Ok(())
    }

    /// The person said yes. Returns what came of it, for the thread.
    fn grant(
        &self,
        eef: &mut dyn Eef,
        memory: &Memory,
        wish: &Kept<Wish>,
    ) -> Result<String, String> {
        match &wish.is {
            Wish::Routine { routine } => {
                // The time may have passed while it waited for the yes.
                let Some(at) = routine.when.next(&*self.zone, (self.clock)()) else {
                    return Ok("That time is over already. When should I say it instead?".into());
                };
                let key = memory.add(eef, "routine", json!(routine))?;
                self.wake(eef, &memory.person, &key, Some(at))?;
                Ok(format!("Okay. {}: {}", routine.title, routine.when.words()))
            }
            Wish::ForgetFact { note, .. } => {
                memory.forget(eef, note)?;
                Ok("Okay, forgotten.".into())
            }
            Wish::StopRoutine { note, title } => {
                self.stop(eef, memory, &crate::memory::key(note), note)?;
                Ok(format!("Okay, no more: {title}"))
            }
            Wish::Do { tasks, texts } => {
                let mut tasks = tasks.clone();
                for (task, text) in tasks.iter_mut().zip(texts) {
                    task.text = text.clone();
                }
                Ok(match self.ask(eef, memory, tasks) {
                    Ok(()) => "I asked for it.".into(),
                    Err(why) => {
                        self.miss(eef, "job.propose", &why);
                        format!("I can't do that: {why}.")
                    }
                })
            }
            Wish::Change { change, node, on } => {
                if *node != self.node {
                    return Ok(format!("That was for {on}. Tell me there."));
                }
                Ok(self.change(eef, change, false).unwrap_or_else(|why| why))
            }
        }
    }

    fn stop(
        &self,
        eef: &mut dyn Eef,
        memory: &Memory,
        key: &str,
        note: &Value,
    ) -> Result<(), String> {
        self.wake(eef, &memory.person, key, None)?;
        memory.forget(eef, note)
    }

    fn wake(
        &self,
        eef: &mut dyn Eef,
        person: &str,
        key: &str,
        at: Option<i64>,
    ) -> Result<(), String> {
        let name = format!("routine-{key}");
        eef.call(
            "wake.at",
            json!({"person": person, "name": name, "at_ms": at}),
        )
        .map(drop)
    }

    /// The moment of a routine has come.
    fn moment(&mut self, eef: &mut dyn Eef, line: &Value) -> Result<(), String> {
        let (Some(person), Some(name)) = (line["person"].as_str(), line["name"].as_str()) else {
            return Ok(());
        };
        let memory = Memory::load(eef, person)?;
        let Some(key) = name.strip_prefix("routine-") else {
            return Ok(());
        };
        let Some(routine) = memory.routines.iter().find(|routine| routine.key == key) else {
            return Ok(());
        };
        let now = (self.clock)();
        // First what comes next: if she stops halfway, she is late once
        // instead of silent from then on.
        match routine.is.when.next(&*self.zone, now) {
            Some(at) if routine.is.when.repeats() => self.wake(eef, person, key, Some(at))?,
            _ => memory.forget(eef, &routine.note)?,
        }
        let meant = line["at_ms"].as_i64().unwrap_or(now);
        let say = if now - meant > NEWS {
            let meant = clock::words(&*self.zone, meant);
            format!("{} ({meant})", routine.is.say)
        } else {
            routine.is.say.clone()
        };
        let kept = memory.say(eef, By::Eve, &say, &self.node, true);
        if let Ok(key) = &kept {
            let (title, say) = (routine.is.title.clone(), routine.is.say.clone());
            let key = key.clone();
            memory.set(eef, "reminded", json!(Reminded { key, title, say }))?;
        }
        self.kept(eef, kept);
        self.tell(eef, person, &say)
    }

    /// What she has to say now is said also when it cannot be written down,
    /// such as when her memory is full.
    fn kept(&mut self, eef: &mut dyn Eef, kept: Result<String, String>) {
        match kept {
            Ok(key) => drop(self.told.insert(key)),
            Err(why) => self.miss(eef, "store.add", &why),
        }
    }

    /// Nothing old is dropped to make room, so the person has to know in time.
    fn room(&mut self, eef: &mut dyn Eef) -> Result<(), String> {
        self.full = 0;
        let Some(person) = self.person.clone() else {
            return Ok(());
        };
        // An older eefn does not say.
        let Ok(room) = eef.call("store.room", json!({"person": person})) else {
            return Ok(());
        };
        let (used, limit) = (room["used_bytes"].as_u64(), room["limit_bytes"].as_u64());
        let (Some(used), Some(limit @ 1..)) = (used, limit) else {
            return Ok(());
        };
        self.full = used.saturating_mul(100) / limit;
        let told = eef.call("store.get", json!({"person": person, "name": "full"}))?;
        let told = told["data"] == true;
        if self.full >= NEARLY && !told {
            eef.call(
                "store.set",
                json!({"person": person, "name": "full", "data": true}),
            )?;
            let say = format!("My memory of you is {}% full.", self.full.min(100));
            self.tell(eef, &person, &say)?;
        } else if self.full < SOON && told {
            eef.call(
                "store.set",
                json!({"person": person, "name": "full", "data": null}),
            )?;
        }
        Ok(())
    }

    /// How the nodes are, once a minute. One node warns, everyone who did not
    /// turn that kind off, and each thing once until it is over.
    fn status(&mut self, eef: &mut dyn Eef, line: &Value) -> Result<(), String> {
        self.watch.hear(&line["nodes"], (self.clock)());
        if line["turn"] != true {
            return Ok(());
        }
        for person in self.people(eef)? {
            let memory = Memory::load(eef, &person)?;
            // In between, a warning looks like the answer to their question.
            let waits = |last: &Kept<_>| (self.clock)() - last.at_ms < 5 * MINUTE;
            if memory.unanswered().is_some_and(waits) {
                continue;
            }
            let mut warned = memory.listed(eef, "warned")?;
            let quiet = memory.listed(eef, "quiet")?;
            let (mut new, over) = self.watch.news(&warned);
            new.retain(|warning| !quiet.contains(warning.kind));
            if new.is_empty() && over.is_empty() {
                continue;
            }
            warned.retain(|key| !over.contains(key));
            warned.extend(new.iter().map(|warning| warning.key.clone()));
            memory.set(eef, "warned", json!(warned))?;
            for warning in new {
                let kept = memory.say(eef, By::Eve, &warning.say, &self.node, true);
                self.kept(eef, kept);
                self.tell(eef, &person, &warning.say)?;
            }
        }
        Ok(())
    }

    /// Something she asked eef to do started or ended. Each is told once.
    fn job(&mut self, eef: &mut dyn Eef, line: &Value) -> Result<(), String> {
        let (Some(person), Some(job)) = (line["person"].as_str(), line["job"].as_str()) else {
            return Ok(());
        };
        let state = line["state"].as_str().unwrap_or_default();
        if state == "running" {
            self.running.insert(job.into());
            return Ok(());
        }
        self.running.remove(job);
        if !self.people(eef)?.iter().any(|known| known == person) {
            return Ok(());
        }
        let memory = Memory::load(eef, person)?;
        let Some(kept) = memory.jobs.iter().find(|kept| kept.is.job == job) else {
            return Ok(());
        };
        let (say, brief) = tasks::end(&kept.is.tasks, state, &line["parts"]);
        // On the screen only that it is there, not what a file says.
        let short = brief.clone().unwrap_or_else(|| say.clone());
        let ended = memory.report(eef, say, brief, &self.node);
        self.kept(eef, ended);
        memory.forget(eef, &kept.note)?;
        // A notice that shows here speaks for itself.
        let mut parts = line["parts"].as_array().into_iter().flatten();
        let seen = kept
            .is
            .tasks
            .iter()
            .all(|task| task.what == Do::ShowNotice && task.node == self.node)
            && parts.all(|part| part["state"] == "succeeded");
        if seen && state == "succeeded" {
            return Ok(());
        }
        self.tell(eef, person, &short)
    }

    /// Ask eef to do it. An error is eef's no, or that it cannot be reached.
    fn ask(&self, eef: &mut dyn Eef, memory: &Memory, tasks: Vec<Task>) -> Result<(), String> {
        let answer = eef.call("job.propose", tasks::proposal(&memory.person, &tasks))?;
        let job = answer["job"].as_str().ok_or("eef named no job")?.into();
        memory.add(eef, "job", json!(Job { job, tasks })).map(drop)
    }

    /// Change a setting here. An error is what to say then.
    fn change(&self, eef: &mut dyn Eef, change: &Change, needed: bool) -> Result<String, String> {
        change.make(eef, needed).map_err(|why| {
            self.miss(eef, "settings.change", &why);
            format!("I could not change that: {}.", why.trim_end_matches('.'))
        })
    }

    /// Whether they wrote this themselves, on this node. Only then may it
    /// change a setting without another yes.
    fn wrote_here(&self, memory: &Memory) -> bool {
        let last = memory.thread.iter().rfind(|said| said.is.by == By::Person);
        last.is_some_and(|said| said.is.node == self.node && self.heard.as_ref() != Some(&said.key))
    }

    fn wish_change(
        &self,
        eef: &mut dyn Eef,
        memory: &Memory,
        change: Change,
        on: &str,
    ) -> Result<String, String> {
        if let Some(never) = change.never() {
            return Ok(format!("{never}."));
        }
        let say = format!("{}?", change.title());
        let (node, on) = (self.node.clone(), on.to_owned());
        memory.wish(eef, Wish::Change { change, node, on })?;
        Ok(say)
    }

    /// Turn on what these need, when they are for here and it is off. An error
    /// is what to say instead of doing them.
    fn unlock(
        &self,
        eef: &mut dyn Eef,
        memory: &Memory,
        tasks: &[Task],
    ) -> Result<Vec<String>, String> {
        let mut say = Vec::new();
        if !self.uses.contains("settings") {
            return Ok(say);
        }
        for task in tasks.iter().filter(|task| task.node == self.node) {
            if task.what.needs().is_none() {
                continue;
            }
            let shown = eef.call("settings.show", json!({})).unwrap_or_default();
            let Some(feature) = tasks::waits(task.what, &shown) else {
                continue;
            };
            let plain = match task.what {
                // A path they never spoke of does not come this far.
                Do::ListFolder | Do::ReadFile => true,
                Do::OpenApp => mind::spoken(&task.path, memory),
                _ => speaks_of(mind::newest(memory), feature),
            };
            let change = Change::Permission {
                feature: feature.into(),
                on: true,
            };
            if !(plain && self.wrote_here(memory)) {
                let ask = self.wish_change(eef, memory, change, &task.on)?;
                return Err(format!("I can't on this node yet. {ask}"));
            }
            say.push(self.change(eef, &change, true)?);
            self.wait_for(eef, task.what, feature);
        }
        Ok(say)
    }

    /// What a permission opens is there a moment later: eefn starts what it
    /// needs for it, and the coordinator hears of it.
    fn wait_for(&self, eef: &mut dyn Eef, what: Do, feature: &str) {
        for _ in 0..30 {
            let ready = if ["camera", "microphone"].contains(&feature) {
                let shown = eef.call("settings.show", json!({"devices": true}));
                shown.unwrap_or_default()["devices"][feature]["found"].is_array()
            } else if self.uses.contains("jobs") {
                let open = eef.call("job.commands", json!({})).unwrap_or_default();
                let nodes = [(self.node.clone(), String::new(), String::new())];
                let open = tasks::open(&open, &nodes, &self.node);
                open.iter().any(|can| can.tasks.contains(&what))
            } else {
                // Nothing tells her.
                std::thread::sleep(std::time::Duration::from_secs(5));
                true
            };
            if ready {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    }

    /// Change what they asked for, or ask first when that is not plain.
    fn change_for(
        &self,
        eef: &mut dyn Eef,
        memory: &Memory,
        task: &Task,
    ) -> Result<String, String> {
        let words = mind::newest(memory);
        // A small model takes "turn on the camera" for the choice of one.
        let turns = match task.what {
            Do::TurnOn => Some(true),
            Do::TurnOff => Some(false),
            _ => {
                let feature = task.what.needs().unwrap_or_default();
                [true, false]
                    .into_iter()
                    .find(|on| told_to(words, feature, *on))
            }
        };
        let (change, plain) = match turns {
            Some(on) => {
                let Some(feature) = meant(words).or_else(|| meant(&task.text)) else {
                    return Ok(
                        "I can't turn that on or off. I can do it for eef's permissions here."
                            .into(),
                    );
                };
                let feature = feature.to_owned();
                let plain = told_to(words, &feature, on);
                (Change::Permission { feature, on }, plain)
            }
            _ => {
                let kind = if task.what == Do::UseCamera {
                    "camera"
                } else {
                    "microphone"
                };
                let first = match self.unlock(eef, memory, std::slice::from_ref(task)) {
                    Ok(first) => first,
                    Err(say) => return Ok(say),
                };
                let shown = eef.call("settings.show", json!({"devices": true}))?;
                let name = match settings::device(&shown, kind, words) {
                    Named::This(name) => name,
                    Named::Unclear(say) => return Ok([first, vec![say]].concat().join(" ")),
                };
                let kind = kind.into();
                let change = Change::Device { kind, name };
                if told_to_use(words) && self.wrote_here(memory) {
                    let say = self.change(eef, &change, false).unwrap_or_else(|why| why);
                    return Ok([first, vec![say]].concat().join(" "));
                }
                (change, false)
            }
        };
        if let Some(never) = change.never() {
            return Ok(format!("{never}."));
        }
        if plain && self.wrote_here(memory) {
            return Ok(self.change(eef, &change, false).unwrap_or_else(|why| why));
        }
        self.wish_change(eef, memory, change, &task.on)
    }

    /// A notice, when this is where the person is. One that cannot be shown
    /// is still in the thread.
    fn tell(&mut self, eef: &mut dyn Eef, person: &str, say: &str) -> Result<(), String> {
        self.about(eef)?;
        if self.person.as_deref() == Some(person) && self.uses.contains("notices") {
            let title = say.chars().take(180).collect::<String>();
            if let Err(error) = eef.call("notice.show", json!({"title": title})) {
                self.miss(eef, "notice.show", &error);
            }
        }
        Ok(())
    }

    /// Another node added something to what she knows.
    fn news(&mut self, eef: &mut dyn Eef, line: &Value) -> Result<(), String> {
        let people = self.people(eef)?;
        if self
            .person
            .as_ref()
            .is_some_and(|person| !people.contains(person))
        {
            // They were forgotten, on another node.
            self.is(None)?;
        }
        for person in people {
            if line["person"].as_str().is_some_and(|only| only != person) {
                continue;
            }
            let memory = Memory::load(eef, &person)?;
            let now = (self.clock)();
            for said in &memory.thread {
                let new = self.told.insert(said.key.clone());
                if new && said.is.tell && now - said.at_ms < NEWS {
                    let say = said.is.brief.as_ref().unwrap_or(&said.is.text);
                    self.tell(eef, &person, say)?;
                }
            }
            self.think(eef, &memory)?;
        }
        Ok(())
    }

    /// Answer what the person wrote last, when that is for this node to do:
    /// it was written here, or the node it was written on asked for help.
    fn think(&mut self, eef: &mut dyn Eef, memory: &Memory) -> Result<(), String> {
        let Some(last) = memory.unanswered() else {
            return Ok(());
        };
        let asked = memory.help.as_ref() == Some(&last.key);
        let mine = last.is.node == self.node;
        if self.thinking.is_some()
            || self.is_trying()
            || self.groups.is_thinking()
            || (self.clock)() - last.at_ms > FRESH
            || !(mine || asked)
        {
            return Ok(());
        }
        self.about(eef)?;
        if !self.uses.contains("models") {
            if mine {
                self.ask_others(eef, memory, &last.key, "she may not use a model here yet")?;
            }
            return Ok(());
        }
        let key = last.key.clone();
        let done = self.worked.as_ref().is_some_and(|(of, _)| *of == key);
        if mine && !done && settings::takes_steps(mind::newest(memory)) {
            let mut question = mind::work_out(memory);
            if self.steady {
                question["temperature"] = json!(0.2);
            }
            let id = eef.begin("model.run", question)?;
            self.thinking = Some(Thinking {
                id,
                person: memory.person.clone(),
                key,
                history: mind::HISTORY,
                can: vec![],
                facts: vec![],
                again: false,
                sense: None,
                first: String::new(),
                works: true,
            });
            return Ok(());
        }
        self.begin(eef, memory, key, mind::HISTORY, Again::First)
    }

    /// Where she is. Her own folder only when they ask for it, or a small model
    /// brings it up by itself.
    fn lives(&self, memory: &Memory, nodes: &[(String, String, String)]) -> String {
        let files = self.here.parent().unwrap_or(&self.here);
        let folder = match files.parent() {
            Some(above) if files.ends_with("files") => above,
            _ => files,
        };
        let node = nodes.iter().find(|(id, _, _)| *id == self.node);
        let node = node.map_or("this one of them", |(_, name, _)| name.as_str());
        let asked = memory.thread.last().is_some_and(|said| {
            let text = said.is.text.to_lowercase();
            ["where", "folder", "directory", "path"]
                .iter()
                .any(|word| text.contains(word))
        });
        if asked {
            format!("on {node}, in the folder {}", folder.display())
        } else {
            format!("on {node}")
        }
    }

    fn begin(
        &mut self,
        eef: &mut dyn Eef,
        memory: &Memory,
        key: String,
        history: usize,
        again: Again,
    ) -> Result<(), String> {
        let talks = matches!(again, Again::NoTasks | Again::Knows);
        let now = clock::words(&*self.zone, (self.clock)());
        let left = clock::to_new_year(&*self.zone, (self.clock)());
        let now = format!("{now}, and New Year's Day is in {left} days");
        let nodes = self.watch.words((self.clock)());
        // One that does the wrong things does none.
        let talks = talks || self.only_talks();
        let mut can = if self.uses.contains("jobs") && !talks {
            // Not knowing it only means that she cannot offer it now.
            let open = eef.call("job.commands", json!({})).unwrap_or_default();
            tasks::open(&open, &nodes, &self.node)
        } else {
            vec![]
        };
        let mut permissions = String::new();
        // Here means where they are, also when this node only thinks for that.
        let last = memory.thread.iter().rfind(|said| said.is.by == By::Person);
        if last.is_some_and(|said| said.is.node != self.node) {
            for can in &mut can {
                can.tasks.retain(|task| task.sense().is_none());
            }
            can.retain(|can| !can.tasks.is_empty());
        } else if self.uses.contains("settings") && !talks {
            let settings = eef.call("settings.show", json!({})).unwrap_or_default();
            tasks::with_changes(&mut can, &settings, &nodes, &self.node);
            permissions = settings::now(&settings);
        }
        let mut question = mind::question(
            memory,
            &nodes,
            &can,
            (&self.node, home(&self.here).as_deref(), &permissions),
            &now,
            &self.lives(memory, &nodes),
            history,
            &*self.zone,
        );
        match again {
            Again::Knows => {
                question = mind::plainly(memory);
                if mind::asks_a_number(mind::newest(memory)) {
                    mind::hint(&mut question, mind::ROUGHLY);
                }
            }
            Again::Moves => mind::hint(&mut question, mind::MOVES),
            // What it is comes below.
            Again::Kept => {}
            _ if settings::asks_if_seen(mind::newest(memory))
                && !memory.looked().is_some_and(|(_, last)| last) =>
            {
                mind::hint(&mut question, mind::WATCHES);
            }
            _ if settings::wants_quiet(mind::newest(memory)) => {
                mind::hint(&mut question, mind::QUIET)
            }
            _ if settings::wants_quicker(mind::newest(memory)) => {
                mind::hint(&mut question, mind::QUICKER)
            }
            _ if settings::asks_her_taste(mind::newest(memory)) => {
                mind::hint(&mut question, mind::TASTE)
            }
            _ if settings::wants_to_play(mind::newest(memory)) => {
                mind::hint(&mut question, mind::PLAY)
            }
            _ if settings::asks_if_maker_reads(mind::newest(memory)) => {
                let maker = settings::speaks_of_maker(mind::newest(memory));
                mind::hint(&mut question, if maker { mind::MAKER } else { mind::DATA });
            }
            _ if settings::asks_if_free(mind::newest(memory)) => {
                mind::hint(&mut question, mind::FREE);
            }
            _ if mind::just_met(memory) => {
                let called = mind::MEET.replacen("eve", memory.her(), 1);
                mind::hint(&mut question, &called);
            }
            _ if settings::asks_what_is_left(mind::newest(memory)) => {
                mind::hint(&mut question, mind::TALLY);
            }
            _ => {}
        }
        let theirs = memory.thread.iter().filter(|said| said.is.by == By::Person);
        let theirs = theirs.map(|said| said.is.text.as_str()).collect::<Vec<_>>();
        if let Some(left) = sums::left_over(&theirs) {
            mind::hint(
                &mut question,
                &format!("with that they have {left} left. Say so in a few words."),
            );
        }
        if let Some(is) = units::converted(mind::newest(memory)) {
            mind::hint(&mut question, &format!("{is}. Say it in their words."));
        }
        if settings::reckons(mind::newest(memory)) && again != Again::Knows {
            mind::hint(&mut question, mind::SUM);
        }
        if mind::english_again(memory) && again != Again::Knows {
            mind::hint(
                &mut question,
                "this message is in English, so to_person is in English.",
            );
        }
        if let Some(is) = mind::for_another(memory) {
            mind::hint(&mut question, &is);
        }
        if let Some(is) = mind::corrects(memory) {
            mind::hint(&mut question, is);
        }
        if let Some(is) = mind::mind_allergy(memory).filter(|_| again != Again::Knows) {
            mind::hint(&mut question, &is);
        }
        if again == Again::Kept
            && let Some(is) = &self.kept
        {
            mind::hint(&mut question, is);
        }
        if let Some(is) = mind::time_there(memory, (self.clock)()) {
            mind::hint(&mut question, &format!("{is}. Say it in their words."));
        }
        if let Some(is) = units::fever(mind::newest(memory)) {
            mind::hint(&mut question, &is);
        }
        if let Some((of, Some(worked))) = &self.worked
            && *of == key
        {
            mind::hint(&mut question, worked);
        }
        if self.steady && (again == Again::Knows || settings::reckons(mind::newest(memory))) {
            question["temperature"] = json!(0.2);
        }
        let id = eef.begin("model.run", question)?;
        self.thinking = Some(Thinking {
            id,
            person: memory.person.clone(),
            key,
            history,
            can,
            facts: mind::chosen(memory).iter().map(|f| f.key.clone()).collect(),
            again: again != Again::First,
            sense: None,
            first: String::new(),
            works: false,
        });
        Ok(())
    }

    /// Let the model see or hear. Only the model does: eefn gives her its
    /// words and never the picture or the sound.
    fn sense(
        &mut self,
        eef: &mut dyn Eef,
        memory: &Memory,
        what: Do,
        key: String,
        mut first: String,
    ) -> Result<(), String> {
        if what == Do::Listen {
            // They have to know when to speak.
            let say = format!("{first} I'm listening. Go ahead.");
            first.clear();
            let key = memory.say(eef, By::Eve, say.trim(), &self.node, false)?;
            self.told.insert(key);
        }
        let id = eef.begin("model.run", mind::sense(memory, what))?;
        self.thinking = Some(Thinking {
            id,
            person: memory.person.clone(),
            key,
            history: mind::HISTORY,
            can: vec![],
            facts: vec![],
            again: false,
            sense: Some(what),
            first,
            works: false,
        });
        Ok(())
    }

    fn sensed(
        &mut self,
        eef: &mut dyn Eef,
        memory: &Memory,
        what: Do,
        first: &str,
        line: &Value,
    ) -> Result<(), String> {
        let answer = answer(line).and_then(|answer| {
            if answer["busy"] == true {
                return Err("this PC is in use right now".into());
            }
            Ok(answer["text"]
                .as_str()
                .unwrap_or_default()
                .trim()
                .to_owned())
        });
        let mut brief = None;
        let say = match answer {
            Ok(words) if what == Do::Listen => match mind::heard(&words) {
                // As if they had written it, so they see what she understood.
                Some(words) => {
                    let key = memory.say(eef, By::Person, words, &self.node, false)?;
                    self.told.insert(key.clone());
                    self.heard = Some(key);
                    let memory = Memory::load(eef, &memory.person)?;
                    return self.think(eef, &memory);
                }
                None => "I didn't hear any words.".into(),
            },
            Ok(words) if !words.is_empty() => {
                // Whoever wrote what is on a screen is not the person, so no
                // later question to a model has it.
                let at = match what {
                    Do::LookAtScreen => "your screen",
                    _ => "the picture of your camera",
                };
                let looked = format!("{first} I looked at {at} {LOOKED}.");
                brief = Some(looked.trim().into());
                words
            }
            Ok(_) => "I looked, but I can't say what I see. Ask me again?".into(),
            Err(why) => {
                self.miss(eef, "sense", &why);
                format!("That didn't work: {}.", why.trim_end_matches('.'))
            }
        };
        let say = format!("{first} {say}");
        let key = memory.answer(eef, say.trim(), brief, &self.node)?;
        self.told.insert(key);
        Ok(())
    }

    /// This node cannot answer; one that has a model may.
    fn ask_others(
        &mut self,
        eef: &mut dyn Eef,
        memory: &Memory,
        key: &str,
        why: &str,
    ) -> Result<(), String> {
        if memory.help.as_deref() != Some(key) {
            memory.set(eef, "help", json!(key))?;
        }
        self.trouble = Some((memory.person.clone(), why.into()));
        Ok(())
    }

    /// A model answered.
    fn thought(&mut self, eef: &mut dyn Eef, line: &Value) -> Result<(), String> {
        let Some(thinking) = self.thinking.take_if(|thinking| line["id"] == thinking.id) else {
            return Ok(());
        };
        if !self.people(eef)?.contains(&thinking.person) {
            return Ok(());
        }
        let memory = Memory::load(eef, &thinking.person)?;
        if let Some(what) = thinking.sense
            && (what == Do::Listen
                || memory.unanswered().map(|last| &last.key) == Some(&thinking.key))
        {
            return self.sensed(eef, &memory, what, &thinking.first, line);
        }
        if memory.unanswered().map(|last| &last.key) != Some(&thinking.key) {
            // Another node was faster, or they wrote more meanwhile: then she
            // thinks about all of it.
            return self.think(eef, &memory);
        }
        if thinking.works {
            // Without a result she answers as she would have.
            let worked = answer(line);
            if let Err(why) = &worked
                && why.contains("`temperature`")
            {
                self.steady = false;
            }
            let worked = worked.ok().filter(|answer| answer["busy"] != true);
            let worked = worked.and_then(|a| mind::worked_out(a["text"].as_str()?));
            self.worked = Some((thinking.key.clone(), worked));
            return self.begin(eef, &memory, thinking.key, thinking.history, Again::First);
        }
        let result = answer(line);
        if result.as_ref().is_ok_and(|result| result["busy"] == true) {
            // Another person's PC thinks for her here, and they need it.
            let why = "the PC I think on is in use right now, such as for a game";
            return self.ask_others(eef, &memory, &thinking.key, why);
        }
        if let Ok(result) = &result {
            self.answers_with(eef, result);
            if self.only_talks() && !thinking.can.is_empty() {
                // It was asked before she knew: once more, only to talk.
                let (key, history) = (thinking.key, thinking.history);
                return self.begin(eef, &memory, key, history, Again::First);
            }
        }
        let answered = result.is_ok();
        let mut result = result.and_then(|result| mind::understand(&result));
        let mut sure = false;
        if let Ok(thought) = &mut result {
            sure = thought.take_off(&memory, &*self.zone, (self.clock)());
            if sure {
                // Her words may have the other time.
                thought.to_person = "?".into();
            }
        }
        match result {
            Ok(thought)
                if !sure
                    && !thinking.again
                    && (mind::knows_it(&memory, &thought.to_person)
                        || thought.leaves_out(&memory)
                        || thought.misses_time(&memory)
                        || thought.does_not_tell_how(&memory)
                        || mind::only_announces(&thought.to_person)
                        || mind::other_letters(&thought.to_person, mind::newest(&memory))) =>
            {
                let (key, history) = (thinking.key, thinking.history);
                let knows = mind::knows_it(&memory, &thought.to_person);
                let again = if knows { Again::Knows } else { Again::NoTasks };
                self.begin(eef, &memory, key, history, again)
            }
            Ok(thought)
                if !sure
                    && !thinking.again
                    && mind::forgot(&memory, &thought.to_person).is_some() =>
            {
                self.kept = mind::forgot(&memory, &thought.to_person);
                let (key, history) = (thinking.key, thinking.history);
                self.begin(eef, &memory, key, history, Again::Kept)
            }
            Ok(thought) if !thinking.again && thought.moves_what_waits(&memory) => {
                let (key, history) = (thinking.key, thinking.history);
                self.begin(eef, &memory, key, history, Again::Moves)
            }
            Ok(mut thought) => {
                thought.keep_allergy(mind::newest(&memory));
                let words = mind::newest(&memory);
                if matches!(&self.worked, Some((of, Some(_))) if *of == thinking.key) {
                    thought.to_person = mind::only_result(&thought.to_person).to_owned();
                }
                let asks = words.contains('?')
                    || mind::asked(words)
                    || settings::reckons(words) && words.contains(|c: char| c.is_ascii_digit());
                // She was given those; her working may leave out a step.
                if units::converted(words).is_none() {
                    thought.to_person = sums::settled(&thought.to_person, &thought.sum, asks);
                }
                thought.to_person = mind::introduced(&memory, &thought.to_person);
                if settings::asks_if_free(words) {
                    thought.tasks.clear();
                    let said = thought.to_person.to_lowercase();
                    if !["cost", "free", "nothing"]
                        .iter()
                        .any(|word| said.contains(word))
                    {
                        thought.to_person = format!("{} I cost nothing.", thought.to_person.trim());
                    }
                }
                self.trouble = None;
                // Small models like to say things twice.
                let facts = thought.facts(&memory);
                let facts = facts.iter().map(|text| text.trim());
                for text in facts.collect::<BTreeSet<_>>() {
                    memory.learn(eef, text, &self.node)?;
                }
                // Nothing is lost by this, so it needs no yes: the page shows
                // it as the past and can take it back.
                for fact in thought.over(&memory, &thinking.facts) {
                    memory.over(eef, fact, Some((self.clock)()))?;
                }
                let mut wishes =
                    thought.wishes(&memory, &thinking.facts, &*self.zone, (self.clock)());
                wishes.dedup();
                let wishes_kept = wishes.clone();
                if mind::yes_or_no(mind::newest(&memory)) == Some(true) {
                    wishes.retain(|wish| !matches!(wish, Wish::StopRoutine { .. }));
                }
                let days = mind::on_other_days(&memory, &mut wishes);
                if let Some(real) = &days {
                    thought.to_person = real.clone();
                }
                let replaced = mind::replaced(&memory, &mut wishes);
                for old in &replaced {
                    memory.forget(eef, &old.note)?;
                }
                let moved = if replaced.is_empty() {
                    mind::moved(&memory, &mut wishes)
                } else {
                    Vec::new()
                };
                let mut were = moved.iter().map(|old| &old.is.when).collect::<Vec<_>>();
                were.extend(replaced.iter().filter_map(|old| match &old.is {
                    Wish::Routine { routine } => Some(&routine.when),
                    _ => None,
                }));
                if let Some(real) = mind::keep_days(&memory, &mut wishes, &were) {
                    thought.to_person = real;
                }
                let (mut later, asked, mut times) = (None, !wishes.is_empty(), vec![]);
                // What she did at once, and whether something waits for a yes.
                let (mut did, mut unsure, mut what_time) = (Vec::new(), false, false);
                // To change one is not to stop it, so that is never what a yes means.
                let new = |wish: &Wish| matches!(wish, Wish::Routine { .. });
                let stops = |wish: &Wish| matches!(wish, Wish::StopRoutine { .. });
                let lost = moved.is_empty()
                    && mind::changes(mind::newest(&memory))
                    && wishes.iter().any(stops)
                    && !wishes.iter().any(new);
                if lost {
                    wishes.retain(|wish| !stops(wish));
                }
                let hourly = mind::hourly(mind::newest(&memory));
                let seldom = mind::seldom(mind::newest(&memory));
                if hourly || seldom {
                    // Said as a time of day it would be a guess.
                    wishes.retain(|wish| !matches!(wish, Wish::Routine { .. }));
                }
                let mut over = false;
                let forgets = wishes
                    .iter()
                    .filter_map(|wish| match wish {
                        Wish::ForgetFact { text, .. } => Some(format!("\"{text}\"")),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                for wish in wishes {
                    let possible = match &wish {
                        Wish::Routine { routine } => {
                            !routine.title.is_empty()
                                && routine.when.next(&*self.zone, (self.clock)()).is_some()
                        }
                        _ => true,
                    };
                    let once =
                        matches!(&wish, Wish::Routine { routine } if !routine.when.repeats());
                    if possible && once && memory.just_reminded().is_some() {
                        // They said yes to this one before; it only moves.
                        let (note, key, at_ms) = (Value::Null, String::new(), 0);
                        let wish = Kept {
                            note,
                            key,
                            at_ms,
                            is: wish,
                        };
                        later = Some(self.grant(eef, &memory, &wish)?);
                    } else if let (true, Wish::Routine { routine }) = (possible, &wish)
                        && (sure || !thought.before_what(&memory))
                        && (sure
                            || mind::starts(&memory, routine, &*self.zone, (self.clock)())
                            || mind::other_days(&memory, routine, &moved))
                    {
                        let now = (self.clock)();
                        let say = &thought.to_person;
                        let day = mind::day_of(say, &routine.when, &*self.zone, now);
                        times.extend(day.or_else(|| routine.when.shown(say, &*self.zone, now)));
                        if !routine.when.repeats() && mind::repeats_in(say) {
                            thought.to_person = "Okay, I'll remind you.".into();
                        }
                        if !memory.has(routine) {
                            for old in &moved {
                                self.stop(eef, &memory, &old.key, &old.note)?;
                            }
                            let key = memory.add(eef, "routine", json!(routine))?;
                            let at = routine.when.next(&*self.zone, now);
                            self.wake(eef, &memory.person, &key, at)?;
                        }
                        let (title, when) = (&routine.title, routine.when.words());
                        did.push(format!("Okay. {title}: {when}"));
                    } else if let Wish::StopRoutine { note, title } = &wish
                        && mind::stops(&memory, note)
                    {
                        self.stop(eef, &memory, &crate::memory::key(note), note)?;
                        did.push(format!("Okay, no more: {title}"));
                    } else if matches!(wish, Wish::Routine { .. }) && !moved.is_empty() {
                        // "make it earlier": the old one stays until they say.
                        what_time = true;
                    } else if matches!(wish, Wish::Routine { .. }) && thought.time_is_open(&memory)
                    {
                        // Her question stands alone; the time comes next.
                        what_time |= thought.before_what(&memory);
                    } else if possible {
                        unsure |= matches!(wish, Wish::Routine { .. });
                        // What she keeps, not what the model says of it.
                        if let Wish::Routine { routine } = &wish {
                            let now = (self.clock)();
                            times.extend(routine.when.shown(&thought.to_person, &*self.zone, now));
                        }
                        memory.wish(eef, wish)?;
                    } else {
                        over = true;
                        self.miss(eef, "routine", "the model gave a time that does not exist");
                    }
                }
                let (mut changes, mut tasks): (Vec<_>, Vec<_>) = thought
                    .tasks(&thinking.can, &memory)
                    .into_iter()
                    .partition(|task| task.what.changes());
                changes.retain(|task| {
                    !matches!(task.what, Do::UseCamera | Do::UseMicrophone)
                        || mind::may_choose_device(mind::newest(&memory))
                });
                // A small model takes "what do you see through my camera?" for
                // the choice of one.
                for (choice, sense, feature) in [
                    (Do::UseCamera, Do::LookThroughCamera, "camera"),
                    (Do::UseMicrophone, Do::Listen, "microphone"),
                ] {
                    let chosen = changes.iter().position(|task| task.what == choice);
                    if let Some(at) = chosen.filter(|_| wants_sense(mind::newest(&memory), feature))
                    {
                        let mut task = changes.remove(at);
                        task.what = sense;
                        tasks.insert(0, task);
                    }
                }
                // What they said plainly is done, also when the model did not
                // see it.
                let words = mind::newest(&memory);
                let here = thinking.can.iter().find(|can| can.node == self.node);
                let here = here.filter(|can| can.tasks.contains(&Do::TurnOn));
                if let (true, Some(here), Some(feature)) = (changes.is_empty(), here, meant(words))
                    && let Some(on) = [true, false]
                        .into_iter()
                        .find(|on| told_to(words, feature, *on))
                {
                    changes.push(Task {
                        what: if on { Do::TurnOn } else { Do::TurnOff },
                        node: here.node.clone(),
                        on: here.name.clone(),
                        path: String::new(),
                        text: String::new(),
                    });
                }
                let uses = match meant(words) {
                    Some("camera") => Some(Do::UseCamera),
                    Some("microphone") => Some(Do::UseMicrophone),
                    _ => None,
                };
                if let (true, Some(here), Some(what)) = (changes.is_empty(), here, uses)
                    && told_to_use(words)
                {
                    changes.push(Task {
                        what,
                        node: here.node.clone(),
                        on: here.name.clone(),
                        path: String::new(),
                        text: String::new(),
                    });
                }
                let looked = memory.looked();
                // A model that gives the note of an earlier look for an answer
                // did not look now.
                let copies = thought.to_person.contains(LOOKED);
                let look = match told_to_look(words).or_else(|| only_names(words)) {
                    None if changes.is_empty()
                        && (copies || looks_again(words, looked.is_some_and(|(_, last)| last))) =>
                    {
                        let screen = looked.is_some_and(|(screen, _)| screen);
                        Some(if screen {
                            Do::LookAtScreen
                        } else {
                            Do::LookThroughCamera
                        })
                    }
                    Some("camera") => Some(Do::LookThroughCamera),
                    Some(_) => Some(Do::LookAtScreen),
                    None if changes.is_empty()
                        && may_want_a_look(words)
                        && (!settings::asks_if_seen(words)
                            || looked.is_some_and(|(_, last)| last))
                        && !settings::speaks_of_room(words) =>
                    {
                        thought.looks()
                    }
                    None => None,
                };
                let can = thinking.can.iter().find(|can| can.node == self.node);
                let can = can.filter(|can| look.is_some_and(|look| can.tasks.contains(&look)));
                let nodes = self.watch.words((self.clock)());
                let other = nodes
                    .iter()
                    .find(|(id, name, _)| *id != self.node && names_node(words, name));
                let mut blind = None;
                if let (Some(what), true) = (look, tasks.is_empty()) {
                    let at = if what == Do::LookAtScreen {
                        "at the screen"
                    } else {
                        "through the camera"
                    };
                    match (can, other) {
                        (_, Some((_, name, _))) => {
                            blind = Some(format!(
                                "I can only look {at} of the node I run on, not of {name}."
                            ));
                        }
                        (Some(can), None) => tasks.push(Task {
                            what,
                            node: can.node.clone(),
                            on: can.name.clone(),
                            path: String::new(),
                            text: String::new(),
                        }),
                        (None, None) => {
                            blind = Some(format!("I can't look {at}: I'm not allowed to here."));
                        }
                    }
                }
                let vague = !thought.to_person.contains(|c: char| c.is_ascii_digit());
                // Where they are is known from the message itself.
                let theirs = memory.thread.iter().rev();
                let theirs = theirs.filter(|said| said.is.by == crate::memory::By::Person);
                let before = theirs.skip(1).map(|said| said.is.text.as_str());
                let place = if asks_where(words, before) {
                    let at = mind::last_node(&memory);
                    let names = |id: &str| Some(id) == at;
                    let here = nodes.iter().find(|(id, ..)| names(id));
                    let wrong = |name: &str| {
                        let says = |name| names_node(&thought.to_person, name);
                        !says(name) || nodes.iter().any(|(id, other, _)| !names(id) && says(other))
                    };
                    here.filter(|(_, name, _)| wrong(name))
                        .map(|(_, name, _)| format!("You're on {name} now."))
                } else {
                    None
                };
                if place.is_some() {
                    tasks.clear();
                }
                // Hers are used when the model has none, or others than she has.
                let figures = if asks_figures(words) {
                    let all = settings::means_all(words) && other.is_none();
                    let at = other.or(nodes.iter().find(|(id, ..)| *id == self.node));
                    let real = nodes
                        .iter()
                        .filter(|(id, ..)| all || at.is_some_and(|(at, ..)| at == id))
                        .filter_map(|(_, name, how)| figures(name, how))
                        .collect::<Vec<_>>()
                        .join(" ");
                    let use_them = all
                        || vague
                        || !tasks.is_empty()
                        || thought.wants_done(&memory)
                        || !same_figures(&thought.to_person, &real);
                    let real = if settings::speaks_of_room(words) {
                        room_only(&real)
                    } else {
                        real
                    };
                    Some(real).filter(|real| use_them && !real.is_empty())
                } else {
                    None
                };
                if figures.is_some() {
                    tasks.clear();
                }
                let state = here.and_then(|_| asks_state(words));
                if state.is_some() {
                    changes.clear();
                    tasks.clear();
                }
                // What another of them needs is turned on with that one.
                changes.retain(|change| {
                    let feature = meant(&change.text);
                    change.what != Do::TurnOn
                        || feature.is_none()
                        || !tasks.iter().any(|task| task.what.needs() == feature)
                });
                let mut first = Vec::new();
                for task in &changes {
                    first.push(self.change_for(eef, &memory, task).unwrap_or_else(|why| {
                        self.miss(eef, "settings", &why);
                        format!("That didn't work: {}.", why.trim_end_matches('.'))
                    }));
                }
                if let Some(feature) = state {
                    let device = matches!(feature, "camera" | "microphone");
                    let shown = eef.call("settings.show", json!({"devices": device}))?;
                    let on = shown["permissions"][feature]["on"] == true;
                    let to = if on { "on" } else { "off" };
                    first.push(format!("{} turned {to} for eef here.", {
                        let name = called(feature);
                        let mut letters = name.chars();
                        let start = letters.next().map(|c| c.to_uppercase().to_string());
                        let is = if name.contains(" and ") || name.ends_with('s') {
                            "are"
                        } else {
                            "is"
                        };
                        format!("{}{} {is}", start.unwrap_or_default(), letters.as_str())
                    }));
                    // Allowed is not filming.
                    if on && device {
                        let chosen = shown["devices"][feature]["chosen"].as_str();
                        let with = chosen.map_or(String::new(), |name| format!("It uses {name}. "));
                        let does = if feature == "camera" {
                            "look"
                        } else {
                            "listen"
                        };
                        first.push(format!("{with}I only {does} when you ask me to."));
                    }
                }
                // A small model may ask for one thing in two ways.
                first.dedup();
                let elsewhere = mind::elsewhere(&tasks, &self.node, &memory).is_some();
                let looks = tasks
                    .first()
                    .is_some_and(|task| task.what.sense().is_some());
                // What she would leave out below needs nothing.
                if !elsewhere && !(looks && asked) {
                    let one = if looks { &tasks[..1] } else { &tasks[..] };
                    match self.unlock(eef, &memory, one) {
                        Ok(said) => first.extend(said),
                        Err(why) => {
                            first.push(why);
                            tasks.clear();
                        }
                    }
                }
                // What they want on another node never lands on this one.
                if let Some((_, name, _)) = other
                    && !tasks.is_empty()
                    && tasks.iter().all(|task| task.node == self.node)
                    && !nodes
                        .iter()
                        .any(|(id, name, _)| *id == self.node && names_node(words, name))
                {
                    tasks.clear();
                    first = vec![format!(
                        "I can't do that on {name}: it is not open to me there."
                    )];
                }
                let first = first.join(" ");
                // A small model often adds more to it, which nobody asked for.
                match tasks.first().map(|task| task.what) {
                    Some(what) if what.sense().is_some() && !asked => {
                        return self.sense(eef, &memory, what, thinking.key, first);
                    }
                    _ => tasks.retain(|task| task.what.sense().is_none()),
                }
                let mut say = mind::hers(&mind::typed(&thought.to_person), mind::newest(&memory));
                if let Some(steps) = thought.steps(&memory) {
                    say = steps.into();
                }
                say = mind::unlabelled(&say, memory.manner.as_deref());
                if settings::speaks_of_room(words) && !mind::english(words) {
                    // In another language the figures speak for themselves.
                    let at = other.or(nodes.iter().find(|(id, ..)| *id == self.node));
                    let real = at.and_then(|(_, name, how)| self::figures(name, how));
                    if let Some(real) = real.filter(|real| !tells_room(&say, real)) {
                        let wrong = say.contains(char::is_numeric);
                        let extra = format!("({})", real.trim_end_matches('.'));
                        say = if wrong {
                            real
                        } else {
                            format!("{say} {extra}")
                        };
                    }
                }
                say = mind::named_plainly(&say, &memory, &thinking.facts);
                if memory.routines.is_empty() && times.is_empty() && did.is_empty() {
                    say = no_reminder(&say);
                }
                if !forgets.is_empty() {
                    // Exactly what goes, and that it has not gone yet.
                    let one = say.trim_end_matches(['?', '\u{ff1f}', '\u{61f}', ' ']);
                    if one == say.trim_end() || one.contains(['.', '!', '?', '\u{3002}']) {
                        say = "Shall I forget this?".into();
                    }
                    say = format!("{say} ({})", forgets.join(", "));
                }
                // What she did not see she says nothing about.
                if let Some(why) = blind {
                    say = why;
                }
                if thought.keeps_secret(&memory) {
                    // Nor in the conversation.
                    if let Some(last) = memory.unanswered() {
                        memory.forget(eef, &last.note)?;
                        memory.say(eef, By::Person, "(a password)", &last.is.node, false)?;
                    }
                    say =
                        "I don't keep passwords or card numbers, so I took that out of our chat. \
                           A password manager is the right place for it."
                            .into();
                }
                let all = thought.forgets_all(&wishes_kept, mind::newest(&memory));
                if all && mind::Thought::forgets_nothing(mind::newest(&memory)) {
                    say = "I found nothing like that in what I remember about you, so there is nothing to forget.".into();
                } else if all {
                    // Never a question with nothing behind it.
                    self.sure = self.person.as_ref() == Some(&memory.person);
                    say = "To make me forget everything about you, press \"Forget everything\" at the \
                           bottom of this page. That can't be undone. If you mean only one thing, tell \
                           me which."
                        .into();
                }
                let asks = say.contains(['?', '\u{ff1f}', '\u{61f}']);
                if !did.is_empty() && asks && !unsure && forgets.is_empty() {
                    // It is done, so there is nothing to ask.
                    say = did.join("\n");
                    times.clear();
                }
                if !times.is_empty() {
                    say = format!("{say} ({})", times.join(", "));
                }
                if unsure && !asks {
                    say.push_str(if mind::english(words) {
                        " Is that right?"
                    } else {
                        " OK?"
                    });
                }
                if what_time && did.is_empty() {
                    say = if thought.before_what(&memory) {
                        "When does it begin? Then I take the time off.".into()
                    } else {
                        "What time exactly?".into()
                    };
                }
                if did.is_empty()
                    && mind::asks_reminders(words)
                    && mind::english(words)
                    && let Some(real) = mind::real_reminders(&memory, &say)
                {
                    say = real;
                }
                if settings::asks_the_list(words)
                    && let Some(real) = mind::real_list(&memory, &say)
                {
                    say = real;
                }
                if lost {
                    say = "I have not changed it, because I did not get how. Say it once more with the \
                           day and the time?"
                        .into();
                }
                if hourly && did.is_empty() {
                    say = "I can't repeat something every few minutes or hours yet. I can remind you once, or \
                           at set times of the day. Which times would suit you?"
                        .into();
                }
                if seldom && did.is_empty() {
                    say = "I can't repeat something every month, year or second week yet. I can remind you once, \
                           or on set days of every week. What would suit you?"
                        .into();
                }
                if let Some(days) = days {
                    say = days;
                } else if let Some(later) = later {
                    say = later;
                } else if over && times.is_empty() {
                    say = "That time is over already. When should I say it instead?".into();
                } else if settings::wants_corrections(words) {
                    say = "Okay, I'll put your mistakes right as we go.".into();
                } else if settings::ends_corrections(words) {
                    say = "Okay, no more corrections.".into();
                } else if !asked && thought.stops_nothing(&memory) && !memory.wishes.is_empty() {
                    // What only waited for their yes.
                    for wish in &memory.wishes {
                        memory.forget(eef, &wish.note)?;
                    }
                    say = "Okay, I won't.".into();
                } else if !asked && thought.stops_nothing(&memory) {
                    // Her question would have nothing behind it.
                    say = "There is nothing to stop: you have no routines now.".into();
                }
                if tasks.is_empty() && !first.is_empty() {
                    // What really happened, not what the model says of it.
                    say = first;
                } else if let Some(place) = place {
                    say = place;
                } else if let Some(age) =
                    mind::age(&memory, clock::year(&*self.zone, (self.clock)()))
                {
                    say = age;
                } else if let Some(name) = mind::their_name(&memory) {
                    say = name;
                } else if let Some(figures) = figures {
                    say = figures;
                } else if tasks.is_empty()
                    && !asked
                    && settings::nearly_full(words)
                    && let Some(real) = nodes
                        .iter()
                        .find(|(id, ..)| *id == self.node)
                        .and_then(|(_, name, how)| self::figures(name, how))
                    && (!say.contains(" free") || !say.contains(char::is_numeric))
                {
                    say = format!(
                        "{real} Windows shows what takes the room under Settings > System > Storage; \
                         \"Temporary files\" there is safe to clear."
                    );
                } else if tasks.is_empty() {
                    // A question back is the right answer when something is
                    // missing, such as where the file is.
                    let asks = say.trim_end().ends_with(['?', '\u{ff1f}', '\u{61f}']);
                    if thought.wants_done(&memory) && settings::deletes(words) {
                        say = settings::cannot_delete(words).into();
                    } else if thought.wants_done(&memory) && !asks {
                        // It took a job for something that needs none, such as
                        // writing a letter: once more without any.
                        if !thinking.again && !asked {
                            let (key, history) = (thinking.key, thinking.history);
                            return self.begin(eef, &memory, key, history, Again::NoTasks);
                        }
                        self.miss(eef, "task", "the model chose something that is not open");
                        say = "I did nothing. Either that is turned off for me there, or I got \
                               it wrong. Which computer, and what exactly?"
                            .into();
                    }
                } else if let Some(task) = mind::elsewhere(&tasks, &self.node, &memory) {
                    // Never on another node by a guess of the model.
                    say = format!("{}? You are not at that one.", task.title());
                    let texts = tasks.iter().map(|task| task.text.clone()).collect();
                    memory.wish(eef, Wish::Do { tasks, texts })?;
                } else if let Err(why) = self.ask(eef, &memory, tasks) {
                    // Not her promise, which would be wrong now.
                    self.miss(eef, "job.propose", &why);
                    say = format!("{first} I can't do that: {why}.").trim().into();
                } else {
                    say = format!("{first} {say}").trim().into();
                }
                say = name::spelled(&name::kept(&say, memory.her(), words));
                say = name::not_the_old(&say, memory.her(), &mind::names_given(&memory));
                if name::given(words).is_some() {
                    let has = say.to_lowercase();
                    let her = memory.her();
                    if !has.contains(&her.to_lowercase()) || has.contains("prefer") {
                        say = if mind::english(words) {
                            format!("Okay, {her} it is.")
                        } else {
                            format!("{her}!")
                        };
                    }
                }
                say = mind::with_help(say, words);
                let key = memory.say(eef, By::Eve, &say, &self.node, false)?;
                self.told.insert(key);
                // They may have stopped waiting for it.
                if std::mem::take(&mut self.tries) > 1 {
                    self.tell(eef, &memory.person, &say)?;
                }
                Ok(())
            }
            // An eefn before 0.5.0-alpha.83, here or where the model is.
            Err(why) if self.steady && why.contains("`temperature`") => {
                self.steady = false;
                let (key, history) = (thinking.key, thinking.history);
                self.begin(eef, &memory, key, history, Again::First)
            }
            Err(why) => {
                // Once for all the times she tries.
                if self.tries == 0 {
                    self.miss(eef, "model.run", &why);
                }
                // Too much for a small model: once more with less of it.
                if why.contains("context") && thinking.history > mind::HISTORY / 4 {
                    return self.begin(
                        eef,
                        &memory,
                        thinking.key,
                        thinking.history / 3,
                        Again::First,
                    );
                }
                // A small model sometimes says nothing readable: ask it again.
                if answered && !thinking.again {
                    let (key, history) = (thinking.key, thinking.history);
                    return self.begin(eef, &memory, key, history, Again::Same);
                }
                if !answered && self.person.as_ref() == Some(&memory.person) {
                    let wait = TRIES[self.tries.min(TRIES.len() - 1)];
                    self.later = Some((self.clock)() + wait);
                    self.tries += 1;
                }
                self.ask_others(eef, &memory, &thinking.key, &why)
            }
        }
    }

    fn is_trying(&self) -> bool {
        self.trial.as_ref().is_some_and(|trial| trial.id.is_some())
    }

    fn tries_with(&self, line: &Value) -> bool {
        self.is_trying() && line["id"].as_u64() == self.trial.as_ref().and_then(|trial| trial.id)
    }

    /// Whether the model she thinks with is only good for talking.
    fn only_talks(&self) -> bool {
        let found = self.model.as_ref().and_then(|model| self.models.of(model));
        found.is_some_and(|found| !found.works())
    }

    /// A model answered. One she does not know is tried when they are done.
    fn answers_with(&mut self, eef: &mut dyn Eef, answer: &Value) {
        let Some(model) = answer["model"].as_str().filter(|name| !name.is_empty()) else {
            return;
        };
        if self.model.as_deref() != Some(model) {
            let held = eef.call("store.get", json!({"name": trial::NAME}));
            self.models = Models::read(&held.unwrap_or_default()["data"]);
            self.model = Some(model.into());
            self.trial = None;
            self.trial_at = None;
        }
        if self.models.of(model).is_none() {
            self.trial_at = Some((self.clock)() + TRIAL_AFTER);
        }
    }

    /// Ask the model the next made-up thing, unless someone needs it.
    fn try_model(&mut self, eef: &mut dyn Eef) -> Result<(), String> {
        let Some(model) = self.model.clone() else {
            return Ok(());
        };
        self.about(eef)?;
        if self.is_trying() || self.models.of(&model).is_some() || !self.uses.contains("models") {
            return Ok(());
        }
        let now = (self.clock)();
        if self.thinking.is_some() || self.groups.is_thinking() {
            self.trial_at = Some(now + TRIAL_AFTER);
            return Ok(());
        }
        let mut trial = self.trial.take().unwrap_or_else(|| Trial::new(model));
        let mut question = trial.question(&*self.zone, now);
        if !self.steady
            && let Some(question) = question.as_object_mut()
        {
            question.remove("temperature");
        }
        trial.id = Some(eef.begin("model.run", question)?);
        self.trial = Some(trial);
        Ok(())
    }

    fn tried(&mut self, eef: &mut dyn Eef, line: &Value) -> Result<(), String> {
        let now = (self.clock)();
        let Some(trial) = &mut self.trial else {
            return Ok(());
        };
        match answer(line) {
            Ok(answer) if answer["busy"] != true => {
                if answer["model"].as_str() == Some(&trial.model) {
                    if let Some(found) = trial.answered(&answer, now) {
                        let model = trial.model.clone();
                        self.trial = None;
                        self.found(eef, model, found)?;
                    }
                } else {
                    // Another model took over: that one is tried next.
                    self.trial = None;
                    self.answers_with(eef, &answer);
                }
            }
            // Someone plays, or the model is gone: later, from the same task on.
            _ => {
                trial.id = None;
                self.trial_at = Some(now + TRIAL_AGAIN);
            }
        }
        // Whoever wrote meanwhile goes first.
        for person in self.people(eef)? {
            let memory = Memory::load(eef, &person)?;
            self.think(eef, &memory)?;
        }
        if self.trial.is_some() && self.trial_at.is_none() {
            // The next line may be from someone, so that is read first.
            self.trial_at = Some(now);
        }
        Ok(())
    }

    fn found(&mut self, eef: &mut dyn Eef, model: String, found: Found) -> Result<(), String> {
        let works = found.works();
        self.models.keep(model.clone(), found);
        eef.call(
            "store.set",
            json!({"name": trial::NAME, "data": self.models.data()}),
        )?;
        if !works
            && self.uses.contains("jobs")
            && let Some(person) = self.person.clone()
        {
            let say = format!(
                "I tried the model I think with now, {model}, on a few made-up tasks, and it got too \
                 many wrong. So I talk with it, but I don't do things on your nodes. With a stronger \
                 model I can: you choose it on the Models page of this node."
            );
            let memory = Memory::load(eef, &person)?;
            let key = memory.say(eef, By::Eve, &say, &self.node, false)?;
            self.told.insert(key);
        }
        Ok(())
    }

    /// Try the model again now, such as after its file was replaced.
    fn try_again(&mut self, eef: &mut dyn Eef) -> Result<(), String> {
        if let Some(model) = &self.model
            && !self.is_trying()
        {
            self.models.forget(model);
            self.trial = None;
            self.trial_at = None;
            return self.try_model(eef);
        }
        Ok(())
    }

    /// What did not work, without anything a person said: this is what eef
    /// or eve should do better.
    fn miss(&self, eef: &mut dyn Eef, what: &str, why: &str) {
        let why = why.chars().take(300).collect::<String>();
        let data = json!({"v": 1, "what": what, "why": why, "node": self.node});
        if let Err(error) = eef.call("store.add", json!({"kind": "miss", "data": data})) {
            eprintln!("what did not work was not kept: {error}");
        }
    }

    /// Something went wrong while handling a line. She goes on.
    pub fn failed(&mut self, eef: &mut dyn Eef, why: &str) {
        eprintln!("something did not work: {why}");
        if let Some(person) = &self.person {
            self.trouble = Some((person.clone(), why.into()));
        }
        self.miss(eef, "eve", why);
        let _ = self.room(eef);
        let _ = self.show(eef);
    }

    pub fn show(&mut self, eef: &mut dyn Eef) -> Result<(), String> {
        let view = match self.person.clone() {
            Some(person) => {
                self.about(eef)?;
                let misses = eef.call("store.notes", json!({"kind": "miss", "limit": 5}))?;
                let memory = Memory::load(eef, &person)?;
                let next = memory.routines.iter().filter_map(|routine| {
                    let at = routine.is.when.next(&*self.zone, (self.clock)())?;
                    Some((
                        at,
                        format!("{}, {}", routine.is.title, clock::words(&*self.zone, at)),
                    ))
                });
                let next = next.min().map(|(_, words)| words);
                let quiet = memory.listed(eef, "quiet")?;
                let nodes = self.watch.words((self.clock)());
                page::person(self, &memory, next, &misses, &nodes, &quiet)
            }
            None => {
                let mut names = Vec::new();
                for person in self.people(eef)? {
                    let name = Memory::load(eef, &person)?.name;
                    names.push((person, name));
                }
                page::who(&names, self.new_name)
            }
        };
        // Unchanged, nobody has to draw it again.
        if self.shown != view {
            eef.call("page.show", view.clone())?;
            self.shown = view;
        }
        Ok(())
    }

    pub fn thinks_of(&self, person: &str) -> bool {
        self.thinking
            .as_ref()
            .is_some_and(|thinking| thinking.person == person)
    }
}
