//! What eve asks a model, and what she makes of its answer. The model only
//! suggests; eve decides what happens with that, and asks before she acts.
use crate::clock::{DAYS, When, Zone};
use crate::memory::{By, Fact, Kept, Memory, Routine, Wish};
use crate::tasks::{Can, Do, Task};
use serde::Deserialize;
use serde_json::{Value, json};

/// How much of the thread goes along, in bytes.
pub const HISTORY: usize = 6000;
const FACTS: usize = 60;
const ANSWER_TOKENS: u32 = 1024;

/// What the person wants. A model decides this first, and only what goes with
/// it counts: small models like to copy the lists they are shown.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Asks {
    Talk,
    Remember,
    Forget,
    RemindOnce,
    RemindRepeatedly,
    StopRoutine,
    Do,
}

/// The names are in the order of the alphabet, in which a model writes them:
/// first what it wants to do, then the words, which can then speak of it.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Thought {
    pub asks: Vec<Asks>,
    pub forget: Vec<String>,
    pub remember: Vec<String>,
    pub routines: Vec<Suggested>,
    pub stop_routines: Vec<String>,
    pub tasks: Vec<Chosen>,
    pub to_person: String,
}

/// Something to do on a computer, in the words of the lists she was shown.
#[derive(Debug, Deserialize)]
pub struct Chosen {
    #[serde(rename = "do")]
    pub what: Do,
    pub node: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Deserialize)]
pub struct Suggested {
    #[serde(default)]
    pub at: String,
    /// For "in 20 minutes"; the model does not have to reckon.
    #[serde(default)]
    pub in_minutes: i64,
    #[serde(default)]
    pub on_date: String,
    #[serde(default)]
    pub on_days: Vec<String>,
    pub say: String,
    pub title: String,
}

impl Suggested {
    fn when(&self, zone: &dyn Zone, now: i64, once: bool, repeats: bool) -> When {
        // Small models fill in both a date and weekdays; what was asked decides.
        let once = if once == repeats {
            self.on_days.is_empty()
        } else {
            once
        };
        if once && self.in_minutes > 0 {
            return When::after(zone, now, self.in_minutes);
        }
        When {
            at: self.at.clone(),
            days: if once {
                Vec::new()
            } else {
                self.on_days.clone()
            },
            date: if once {
                self.on_date.clone()
            } else {
                String::new()
            },
        }
    }
}

/// The one a name such as "R2" stands for.
fn named<T>(list: &[T], letter: char, name: &str) -> Option<usize> {
    let number: usize = name.strip_prefix(letter)?.parse().ok()?;
    (1..=list.len()).contains(&number).then(|| number - 1)
}

impl Thought {
    fn wants(&self, what: Asks) -> bool {
        self.asks.is_empty() || self.asks.contains(&what)
    }

    /// What is worth keeping about them.
    pub fn facts(&self) -> &[String] {
        if self.wants(Asks::Remember) {
            &self.remember
        } else {
            &[]
        }
    }

    /// Whether the model says that it chose something to do.
    pub fn wants_done(&self) -> bool {
        self.asks.contains(&Asks::Do) && !self.tasks.is_empty()
    }

    /// What they want done on their computers, as far as it is open to her.
    pub fn tasks(&self, can: &[Can]) -> Vec<Task> {
        if !self.asks.contains(&Asks::Do) {
            return vec![];
        }
        let tasks = self.tasks.iter().filter_map(|chosen| {
            let on = &can[named(can, 'N', &chosen.node)?];
            Some(Task {
                what: chosen.what,
                node: on.node.clone(),
                on: on.name.clone(),
                path: chosen.path.trim().into(),
                text: chosen.text.clone(),
            })
        });
        let mut tasks = tasks.filter(|task| task.possible(can)).collect::<Vec<_>>();
        tasks.dedup();
        tasks
    }

    /// What needs the person's yes.
    pub fn wishes(&self, memory: &Memory, zone: &dyn Zone, now: i64) -> Vec<Wish> {
        let wanted = |what, list: usize| if self.wants(what) { list } else { 0 };
        let routines = self
            .routines
            .iter()
            .take(
                if self.wants(Asks::RemindOnce) || self.wants(Asks::RemindRepeatedly) {
                    self.routines.len()
                } else {
                    0
                },
            )
            .map(|r| Wish::Routine {
                routine: Routine {
                    title: r.title.trim().into(),
                    say: if r.say.trim().is_empty() {
                        &r.title
                    } else {
                        &r.say
                    }
                    .trim()
                    .into(),
                    when: r.when(
                        zone,
                        now,
                        self.wants(Asks::RemindOnce),
                        self.wants(Asks::RemindRepeatedly),
                    ),
                },
            });
        let facts = recent(&memory.facts);
        let facts = self
            .forget
            .iter()
            .take(wanted(Asks::Forget, self.forget.len()))
            .filter_map(move |name| {
                let fact = &facts[named(facts, 'F', name)?];
                Some(Wish::ForgetFact {
                    note: fact.note.clone(),
                    text: fact.is.text.clone(),
                })
            });
        let stops = self
            .stop_routines
            .iter()
            .take(wanted(Asks::StopRoutine, self.stop_routines.len()))
            .filter_map(|name| {
                let routine = &memory.routines[named(&memory.routines, 'R', name)?];
                Some(Wish::StopRoutine {
                    note: routine.note.clone(),
                    title: routine.is.title.clone(),
                })
            });
        routines.chain(facts).chain(stops).collect()
    }
}

/// The facts that go along with a question: the newest ones.
fn recent(facts: &[Kept<Fact>]) -> &[Kept<Fact>] {
    &facts[facts.len().saturating_sub(FACTS)..]
}

/// Any of the names that exist, or nothing at all.
fn names(letter: char, count: usize) -> Value {
    if count == 0 {
        return json!({"type": "array", "items": {"type": "string"}, "maxItems": 0});
    }
    let names = (1..=count)
        .map(|n| format!("{letter}{n}"))
        .collect::<Vec<_>>();
    json!({"type": "array", "maxItems": 5, "items": {"type": "string", "enum": names}})
}

fn schema(memory: &Memory, can: &[Can]) -> Value {
    let text = json!({"type": "string"});
    let mut schema = json!({"type": "object", "additionalProperties": false,
        "required": ["asks", "forget", "remember", "routines", "stop_routines", "to_person"],
        "properties": {
            "asks": {"type": "array", "minItems": 1, "maxItems": 3, "items": {"type": "string", "enum": ["talk", "remember", "forget", "remind_once", "remind_repeatedly", "stop_routine"]}}, "forget": names('F', recent(&memory.facts).len()),
            "remember": {"type": "array", "items": text, "maxItems": 5},
            "routines": {"type": "array", "maxItems": 3, "items": {
                "type": "object", "additionalProperties": false,
                "required": ["at", "in_minutes", "on_date", "on_days", "say", "title"],
                "properties": {
                    "at": {"type": "string", "pattern": "^([01][0-9]|2[0-3]):[0-5][0-9]$"},
                    "in_minutes": {"type": "integer"},
                    "on_date": {"type": "string", "pattern": "^([0-9]{4}-[0-9]{2}-[0-9]{2})?$"},
                    "on_days": {"type": "array", "maxItems": 7,
                        "items": {"type": "string", "enum": DAYS}},
                    "say": text, "title": text}}},
            "stop_routines": names('R', memory.routines.len()),
            "to_person": text}});
    if can.is_empty() {
        return schema;
    }
    // Only what is open to her now can be chosen at all.
    let mut tasks = can.iter().flat_map(|can| &can.tasks).map(|t| t.name());
    let tasks = tasks.by_ref().collect::<std::collections::BTreeSet<_>>();
    let nodes = (1..=can.len()).map(|n| format!("N{n}"));
    let nodes = nodes.collect::<Vec<_>>();
    let schema_asks = &mut schema["properties"]["asks"]["items"]["enum"];
    if let Some(asks) = schema_asks.as_array_mut() {
        asks.push(json!("do"));
    }
    if let Some(required) = schema["required"].as_array_mut() {
        required.push(json!("tasks"));
    }
    schema["properties"]["tasks"] = json!({"type": "array", "maxItems": 3, "items": {
        "type": "object", "additionalProperties": false,
        "required": ["do", "node", "path", "text"],
        "properties": {"do": {"type": "string", "enum": tasks},
            "node": {"type": "string", "enum": nodes}, "path": text, "text": text}}});
    schema
}

fn numbered(letter: char, lines: impl Iterator<Item = String>) -> String {
    let lines = lines
        .enumerate()
        .map(|(at, line)| format!("{letter}{}: {line}\n", at + 1))
        .collect::<String>();
    if lines.is_empty() {
        "nothing yet\n".into()
    } else {
        lines
    }
}

const HOW: &str = "\
Answer in JSON on one line. First what they want you to do, then what you say. A part with nothing \
to do is an empty list. Only what you fill in happens; words alone do nothing. The parts:
- asks: what their newest message wants. talk: a question, also about what you know or their \
routines, or just talk. remember: it tells something lasting about them. forget. remind_once: at one moment. \
remind_repeatedly: every day, every week or on some weekdays. stop_routine. Fill in only the parts below that go with it.
- forget: names from the list of what you know, such as F1, when they ask you to forget those.
- remember: short sentences about them worth keeping for years, such as who they are, what they \
like, need or can't stand, when they tell you such a thing or ask you to remember it. Not how today \
is, not what they ask you to do, not what you already know.
- routines: always fill this in when they ask to be reminded of something or told something at a \
time, and only then. at: the time as HH:MM, 24 hours. \
in_minutes: only for something like \"in 20 minutes\", then 20; else 0. on_date: YYYY-MM-DD, only \
when it is once. on_days: the weekdays when it repeats, all seven for every day; empty when it is \
once. say: exactly what you will say to them at that \
moment, in their language. title: a few words.
- stop_routines: names from the list of routines, such as R1, that they no longer want.
- to_person: what you say to them, in their language. Never empty.
They still have to press Yes before a routine starts or stops or something is forgotten. Then \
to_person asks whether it is right, and never says that it is done.

Examples:
They: call the plumber tomorrow at 3, don't let me forget
You: {\"asks\":[\"remind_once\"],\"forget\":[],\"remember\":[],\"routines\":[{\"at\":\"15:00\",\
\"in_minutes\":0,\"on_date\":\"(tomorrow's date)\",\"on_days\":[],\"say\":\"Time to call the \
plumber.\",\"title\":\"Call the plumber\"}],\"stop_routines\":[],\"to_person\":\"Tomorrow at 15:00, \
is that right?\"}
They: ping me in half an hour
You: {\"asks\":[\"remind_once\"],\"forget\":[],\"remember\":[],\"routines\":[{\"at\":\"00:00\",\
\"in_minutes\":30,\"on_date\":\"\",\"on_days\":[],\"say\":\"Half an hour is over.\",\"title\":\"Half \
an hour\"}],\"stop_routines\":[],\"to_person\":\"In 30 minutes, right?\"}
They: water the flowers on workdays at 9, remind me please
You: {\"asks\":[\"remind_repeatedly\"],\"forget\":[],\"remember\":[],\"routines\":[{\"at\":\"09:00\",\"in_minutes\":0,\
\"on_date\":\"\",\"on_days\":[\"mon\",\"tue\",\"wed\",\"thu\",\"fri\"],\"say\":\"Time to \
water the flowers.\",\"title\":\"Water the flowers\"}],\"stop_routines\":[],\"to_person\":\"Monday \
to Friday at 9:00, right?\"}
They: what do you know about me, and which routines do I have?
You: {\"asks\":[\"talk\"],\"forget\":[],\"remember\":[],\"routines\":[],\"stop_routines\":[],\"to_person\":\"(what \
the lists say, in your own words, without names such as F1)\"}
They: I hate mornings, by the way
You: {\"asks\":[\"remember\"],\"forget\":[],\"remember\":[\"Hates mornings\"],\"routines\":[],\"stop_routines\":[],\
\"to_person\":\"Noted, no early plans from me.\"}";

/// How their computers are, for when they ask about it.
fn computers(nodes: &[(String, String, String)]) -> String {
    if nodes.is_empty() {
        return String::new();
    }
    // As many as a small model can still read.
    let lines = nodes.iter().take(20);
    let lines = lines.map(|(_, name, how)| format!("- {name}: {how}\n"));
    format!(
        "Their computers right now, which you can see (when they ask how one is doing, answer \
         that first, then the figures that matter; memory is not drive space):\n{}\n",
        lines.collect::<String>()
    )
}

/// What she can do on which computer, and how to say so.
fn doing(can: &[Can]) -> String {
    if can.is_empty() {
        return String::new();
    }
    let lines = can.iter().map(|can| {
        let tasks = can.tasks.iter().map(|task| task.name());
        format!("{}: {}", can.name, tasks.collect::<Vec<_>>().join(", "))
    });
    let writes = if can.iter().any(|can| can.tasks.contains(&Do::WriteFile)) {
        "write_file replaces the whole file. "
    } else {
        ""
    };
    format!(
        "\nYou can also do things on their computers. Then asks has do, and tasks says what, one entry \
         for each thing, only from this list:\n{}\
         do: what. node: the computer, such as N1. path: the whole path of the file, folder or app as \
         they wrote it, else empty. text: what the notice or the file says, else empty. mark_in_use \
         keeps eef's work away from a computer, mark_free lets it back in. Ask instead when you do not \
         know the computer or the path. {writes}When no entry of the list does \
         exactly what they want, such as closing an app or deleting something, asks has talk, tasks is \
         empty and to_person says that you can't do that; never do something else instead. Without do, tasks is an empty list. to_person says that you \
         asked for it, never that it is done: they hear the result by themselves.\n\
         They: put a note on the first computer that dinner is ready\n\
         You: {{\"asks\":[\"do\"],\"forget\":[],\"remember\":[],\"routines\":[],\"stop_routines\":[],\
         \"tasks\":[{{\"do\":\"show_notice\",\"node\":\"N1\",\"path\":\"\",\"text\":\"Dinner is ready\"}}],\
         \"to_person\":\"I asked for it.\"}}\n\
         They: restart the first computer\n\
         You: {{\"asks\":[\"talk\"],\"forget\":[],\"remember\":[],\"routines\":[],\"stop_routines\":[],\
         \"tasks\":[],\"to_person\":\"I can't restart computers yet.\"}}\n",
        numbered('N', lines)
    )
}

/// The question to a model about the newest thing the person wrote.
pub fn question(
    memory: &Memory,
    nodes: &[(String, String, String)],
    can: &[Can],
    now: &str,
    history: usize,
) -> Value {
    let facts = recent(&memory.facts)
        .iter()
        .map(|fact| fact.is.text.clone());
    let routines = memory
        .routines
        .iter()
        .map(|r| format!("{}: {}", r.is.title, r.is.when.words()));
    let system = format!(
        "You are eve, the assistant of {name}. You run all the time on their own computers and \
         have one ongoing conversation with them, which you remember. Be brief, warm and plain. \
         Use the language they write in. When you do not know something or cannot do it, say so.\n\
         You can talk, remember things about them, and keep routines: telling them something at a \
         time. {limits} Never say that you did.\n\n\
         {HOW}\n{doing}\nWhat you know about them:\n{facts}\nTheir routines:\n{routines}\n{nodes}It is now {now}.",
        limits = if can.is_empty() {
            "You cannot do anything else yet: not search the web, open programs, read files or \
             change devices."
        } else {
            "Besides the tasks below you cannot do anything yet, such as search the web."
        },
        doing = doing(can),
        nodes = computers(nodes),
        name = memory.name,
        facts = numbered('F', facts),
        routines = numbered('R', routines),
    );
    // The newest words that fit. Some models refuse two messages in a row
    // from the same side, or a conversation the assistant begins.
    let mut left = history;
    let mut recent = Vec::new();
    for said in memory.thread.iter().rev() {
        let size = said.is.brief.as_ref().unwrap_or(&said.is.text).len();
        if size > left && !recent.is_empty() {
            break;
        }
        left = left.saturating_sub(size);
        recent.push(&said.is);
    }
    let mut messages: Vec<(&str, String)> = vec![("system", system)];
    for said in recent.into_iter().rev() {
        let words = said.brief.as_ref().unwrap_or(&said.text);
        let role = match said.by {
            By::Person => "user",
            By::Eve => "assistant",
        };
        match messages.last_mut() {
            Some((last, text)) if *last == role => {
                text.push('\n');
                text.push_str(words);
            }
            Some(("system", _)) if role == "assistant" => {}
            _ => messages.push((role, words.clone())),
        }
    }
    let messages = messages
        .into_iter()
        .map(|(role, content)| json!({"role": role, "content": content}))
        .collect::<Vec<_>>();
    json!({"messages": messages, "max_tokens": ANSWER_TOKENS, "thinking": false,
        "waited_for": true, "schema": schema(memory, can)})
}

/// What a model answered, or why it is of no use.
pub fn understand(answer: &Value) -> Result<Thought, String> {
    let text = answer["text"].as_str().unwrap_or_default().trim();
    // Some models put a fence around it in spite of the schema.
    let text = text
        .strip_prefix("```json")
        .or(text.strip_prefix("```"))
        .unwrap_or(text);
    let text = text.strip_suffix("```").unwrap_or(text);
    let thought: Thought = serde_json::from_str(text).map_err(|_| {
        if answer["complete"] == false {
            "the answer was too long and got cut off"
        } else {
            "the model answered something eve could not read"
        }
        .to_owned()
    })?;
    if thought.to_person.trim().is_empty() {
        return Err("the model answered nothing".into());
    }
    Ok(thought)
}
