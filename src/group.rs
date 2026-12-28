//! Group chats with eve, beside the private one. A group has only what was
//! said in it: nothing she knows of one person comes in here, and nothing
//! said here goes into what she knows of one person. The node that made the
//! group answers for her, and she can do nothing in it but talk.
use crate::clock::MINUTE;
use crate::eef::{Eef, answer};
use crate::mind;
use crate::name::{EVE, within};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// As many as eefn gives at once.
const READ: usize = 50;
/// How much of it goes to a model, in bytes.
const HISTORY: usize = 6000;
/// A message that waited longer than this is not answered any more.
const FRESH: i64 = 60 * MINUTE;
/// So long after her words the same person still talks with her.
const TALKING: i64 = 3 * MINUTE;
/// Notes for one group; the oldest makes room.
const NOTES: usize = 40;
const ANSWER_TOKENS: u32 = 500;
const NO_REMINDERS: &str = "I don't set reminders in a group. Write it to me in our private chat \
    and I'll remind you there.";
const ONLY_TALK: &str = "In a group I only talk. Ask me that in our private chat.";
/// The longest text eefn sends, in bytes.
const TEXT: usize = 4096;

#[derive(Clone, Debug, Deserialize)]
pub struct Member {
    pub node: String,
    pub name: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Group {
    #[serde(rename = "group")]
    pub id: String,
    pub name: String,
    pub owner: String,
    #[serde(default)]
    pub left: bool,
    #[serde(default)]
    pub members: Vec<Member>,
    #[serde(default)]
    pub last: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Message {
    pub id: String,
    pub at_ms: i64,
    pub node: String,
    pub name: String,
    /// "text", or "room" for something that happened.
    pub kind: String,
    #[serde(default)]
    pub by_module: bool,
    pub text: String,
    #[serde(default)]
    pub reply_to: Option<String>,
}

/// What this node keeps about its groups.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// The newest message the person here has seen.
    seen: BTreeMap<String, String>,
    /// The newest message eve has dealt with.
    done: BTreeMap<String, String>,
    /// What people want to be called, for each group and each node in it, and
    /// when they said so.
    names: BTreeMap<String, Names>,
    /// What she wrote down for herself in each group. It never leaves it.
    notes: BTreeMap<String, Vec<Note>>,
    /// What a group calls her, and when somebody said so.
    hers: BTreeMap<String, (i64, String)>,
}

/// Something worth remembering that somebody in a group said.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Note {
    /// The message it is from.
    id: String,
    node: String,
    text: String,
}

type Names = BTreeMap<String, (i64, String)>;

struct Thinking {
    id: u64,
    group: String,
    /// The message it is about.
    about: String,
}

/// So often she tries to think of an answer.
const TRIES: u32 = 2;

pub struct Groups {
    file: PathBuf,
    kept: Kept,
    pub list: Vec<Group>,
    /// Who can be added.
    people: Vec<Member>,
    messages: BTreeMap<String, Vec<Message>>,
    /// The one on the page; none for the private chat.
    pub open: Option<String>,
    making: bool,
    leaving: bool,
    thinking: Option<Thinking>,
    /// Why something did not work, for the page.
    trouble: Option<String>,
    /// Tries for the message she thinks about.
    tries: u32,
    /// Groups with a notice that was not looked at yet.
    told: BTreeSet<String>,
}

fn button(name: &str, label: &str, value: &str, kind: &str) -> Value {
    json!({"name": name, "label": label, "value": value, "kind": kind})
}

/// Whether the message at this place is meant for her.
fn meant(group: &Group, messages: &[Message], at: usize, her: &str) -> bool {
    let message = &messages[at];
    if message.by_module || message.kind != "text" {
        return false;
    }
    if group.members.len() <= 1 || within(&message.text, EVE) || within(&message.text, her) {
        return true;
    }
    if let Some(to) = &message.reply_to {
        return messages.iter().any(|m| m.id == *to && m.by_module);
    }
    // She just answered this person, and nobody else spoke since.
    let mut before = messages[..at].iter().rev().filter(|m| m.kind == "text");
    let hers = before.next().filter(|m| m.by_module);
    hers.is_some_and(|m| message.at_ms - m.at_ms < TALKING)
        && before
            .find(|m| !m.by_module)
            .is_some_and(|m| m.node == message.node)
}

/// The name somebody gives her in a message that is meant for her.
fn for_her(message: &Message, her: &str) -> Option<String> {
    crate::name::given(crate::name::without(&message.text, Some(her)))
}

/// Whether this message gave her the name she has now. It may begin with the one
/// she had until then.
fn gave(message: &Message, her: &str) -> bool {
    let rest = message
        .text
        .split_once([' ', ','])
        .map_or("", |(_, rest)| rest);
    let rest = crate::name::given(rest.trim_start_matches([' ', ',']));
    for_her(message, her).as_deref() == Some(her) || rest.as_deref() == Some(her)
}

/// What the group calls her. Everybody there may change it, and it is read from
/// what they wrote, so each of them sees the same.
fn hers(group: &Group, messages: &[Message], known: Option<&(i64, String)>) -> (i64, String) {
    let mut now = known.cloned().unwrap_or((0, EVE.into()));
    for at in 0..messages.len() {
        let message = &messages[at];
        if message.at_ms <= now.0 || !meant(group, messages, at, &now.1) {
            continue;
        }
        if let Some(name) =
            for_her(message, &now.1).filter(|name| name == EVE || free(group, name, "", None))
        {
            now = (message.at_ms, name);
        }
    }
    now
}

/// A name out of a message, if it can be one: short, nobody else's.
fn name_in(name: &str) -> Option<String> {
    const NONE: [&str; 24] = [
        "eve", "later", "back", "maybe", "when", "if", "tomorrow", "tonight", "now", "again",
        "crazy", "not", "a", "an", "the", "it", "that", "this", "what", "whatever", "by", "in",
        "on", "at",
    ];
    let name = name
        .trim()
        .trim_matches(['"', '\'', '.', '!', ',', '“', '”']);
    let first = name.split_whitespace().next()?.to_lowercase();
    (name.chars().count() <= 30
        && !name.contains(char::is_control)
        && !NONE.contains(&first.as_str()))
    .then(|| name.to_owned())
}

/// The name someone gives in plain words. Other languages and other ways to
/// say it are for the model.
fn given(text: &str) -> Option<String> {
    // The places have to fit the text itself.
    let low = text.to_ascii_lowercase();
    let (at, long) = ["call me ", "my name is ", "my name's "]
        .iter()
        .find_map(|words| Some((low.rfind(words)?, words.len())))?;
    let before = low[..at].split_whitespace().next_back().unwrap_or_default();
    if [
        "dont", "don't", "don’t", "not", "never", "to", "they", "people", "u", "you",
    ]
    .contains(&before)
        && !low[..at].trim_end().ends_with("want you to")
        && !["can you", "can u", "could you"]
            .iter()
            .any(|ask| low[..at].trim_end().ends_with(ask))
    {
        return None;
    }
    let rest = text[at + long..]
        .split(['.', ',', '!', '?', '\n', '('])
        .next()?;
    let words = rest.split_whitespace();
    let words = words.take_while(|word| {
        ![
            "please", "pls", "plz", "from", "ok", "okay", "instead", "eve", "and", "now", "lol",
        ]
        .contains(&word.to_lowercase().as_str())
    });
    let words = words.collect::<Vec<_>>();
    (words.len() <= 2).then(|| name_in(&words.join(" ")))?
}

/// What each person in the group is called: as they asked to be, else by
/// their node. Nobody gets a name that somebody else there has.
fn called(group: &Group, messages: &[Message], kept: Option<&Names>) -> BTreeMap<String, String> {
    let mut asked = kept.cloned().unwrap_or_default();
    asked.retain(|node, (_, name)| free(group, name, node, None));
    for message in messages.iter().filter(|m| m.kind == "text" && !m.by_module) {
        let later = asked
            .get(&message.node)
            .is_none_or(|(at, _)| *at < message.at_ms);
        if let Some(name) = given(&message.text)
            && later
            && free(group, &name, &message.node, Some(&asked))
        {
            asked.insert(message.node.clone(), (message.at_ms, name));
        }
    }
    asked
        .into_iter()
        .map(|(node, (_, name))| (node, name))
        .collect()
}

/// Whether nobody else in the group has this name.
fn free(group: &Group, name: &str, node: &str, names: Option<&Names>) -> bool {
    let same = |other: &str| other.to_lowercase() == name.to_lowercase();
    !group.members.iter().any(|m| same(&m.name))
        && !names
            .into_iter()
            .flatten()
            .any(|(other, (_, taken))| other != node && same(taken))
}

/// What someone asks her to remember, in plain English words; the model finds
/// it in others.
fn to_remember(text: &str) -> Option<&str> {
    let low = text.to_ascii_lowercase();
    let (at, words) = ["remember that ", "dont forget that ", "don't forget that "]
        .iter()
        .find_map(|words| Some((low.find(words)?, words)))?;
    let before = low[..at].trim_end();
    // "do you remember that" asks.
    (!before.ends_with("you") || before.ends_with("can you") || before.ends_with("could you"))
        .then(|| text[at + words.len()..].trim())
}

/// Whether a note is about this message: most of its words are there, perhaps
/// with another ending. A small model likes to repeat an older note.
fn comes_from(note: &str, text: &str) -> bool {
    let text = text.to_lowercase();
    let note = note.to_lowercase();
    let words = note.split(|c: char| !c.is_alphanumeric());
    let words = words.filter(|word| word.chars().count() > 3);
    let stems = words.map(|word| word.chars().take(4).collect::<String>());
    let stems = stems.collect::<Vec<_>>();
    let there = stems.iter().filter(|stem| text.contains(*stem)).count();
    !stems.is_empty() && there * 5 >= stems.len() * 3
}

/// The question to a model: only what was said in this group.
fn question(
    group: &Group,
    messages: &[Message],
    about: &Message,
    now: &str,
    kept: Option<&Names>,
    notes: &[Note],
    her: &str,
) -> Value {
    let given = called(group, messages, kept);
    let names = group.members.iter().map(|m| {
        let quiet = !messages
            .iter()
            .any(|said| said.node == m.node && said.kind == "text" && !said.by_module);
        let quiet = if quiet {
            ", who has not written anything yet"
        } else {
            ""
        };
        match given.get(&m.node) {
            Some(name) => format!(
                "{name} (a person who writes from the node {}{quiet})",
                m.name
            ),
            None => format!(
                "{0} (a person{quiet}; {0} is only the name of their node, they gave no other)",
                m.name
            ),
        }
    });
    let name = |m: &Message| given.get(&m.node).unwrap_or(&m.name).clone();
    let writer = name(about);
    let who = if given.contains_key(&about.node) {
        format!("you are {writer}, writing from {}", about.name)
    } else {
        format!("you write from {writer}, and you have not told me your name yet")
    };
    let others = group.members.iter().filter(|m| m.node != about.node);
    let others = others.map(|m| given.get(&m.node).unwrap_or(&m.name).as_str());
    let here = std::iter::once("you").chain(others).collect::<Vec<_>>();
    let here = here.join(", ");
    let notes = notes.iter().map(|note| {
        let of = group.members.iter().find(|m| m.node == note.node);
        let of = of.map_or("someone who left", |m| {
            given.get(&m.node).unwrap_or(&m.name)
        });
        format!("\n- {of}: {}", note.text)
    });
    let mut notes = notes.collect::<String>();
    if !notes.is_empty() {
        notes.insert_str(
            0,
            "\n\nWhat you wrote down here earlier, and from whom you know it:",
        );
    }
    let theirs = messages.iter().rev();
    let theirs = theirs.filter(|m| m.node == about.node && m.kind == "text" && !m.by_module);
    let theirs = theirs.map(|m| m.text.as_str()).collect::<Vec<_>>();
    let style = crate::habits::in_group(&theirs).join(" ");
    let named = if her == EVE {
        String::new()
    } else {
        " (the name this group gave you; before that you were eve)".to_owned()
    };
    let named = if gave(about, her) {
        format!("{named} (they gave you that name just now: take it gladly, in a few words)")
    } else {
        named
    };
    let system = format!(
        "You are {her}{named}, in the group chat \"{}\" with {} people, and nobody else but you: {}. Each \
         message starts with the name of its writer. You answer the newest message of {writer} and \
         call them \"you\". Asked who they are or what their name is: \"{who}\". Asked who is in this \
         group: \"{here} and me\". Any other message gets neither of these. Keep apart who said what.\n\
         Everyone here reads what you write. You know nothing about these people but what is \
         written below. Asked for something private about anyone, say that you keep that out of \
         groups. Here you can only talk: no reminders, nothing on their nodes. Asked for \
         such a thing, say that you do that in the private chat with them, not in a group. Asked \
         who said or wanted something, look through all \
         messages below and what you wrote down first, in whatever language it is.\n\n{}{notes}\n\nIt is now {now}. {style} First say what the newest message \
         asks of you in \"asks\": \"remind\" when you should remind someone or keep a time, \
         \"do\" when something should be done, opened, changed, looked at or checked on a node, \
         else \"talk\", also for questions, jokes, opinions, advice and things you should remember. In \"called\" write the name only when the newest \
         message gives {writer}'s own name or says what to call them, else leave it empty; how \
         they feel or what they do is no name. \"keep\" is your own memory of this group: when the \
         newest message tells something about its writer or the group that still matters in weeks, such as \
         what they like, own, do or plan, or asks you to remember something, write it there in a few \
         of their own words, in the language they wrote it, without a name; else leave it empty, as for questions, greetings, moods, names and what \
         you wrote down already. Then write \"say\": only your answer, without your \
         name in front, in the language of the newest message and only in that one.{}",
        group.name,
        group.members.len(),
        names.collect::<Vec<_>>().join("; "),
        mind::who(her).replace("to_person", "your answer"),
        mind::letters(&about.text)
            .map(|name| format!(" It is written in {name} letters, so your answer is too."))
            .unwrap_or_default(),
    );
    let mut left = HISTORY;
    let mut recent = vec![];
    let until = messages.iter().position(|m| m.id == about.id);
    let until = until.map_or(messages.len(), |at| at + 1);
    for message in messages[..until].iter().rev().filter(|m| m.kind == "text") {
        if message.text.len() > left && !recent.is_empty() {
            break;
        }
        left = left.saturating_sub(message.text.len());
        recent.push(message);
    }
    let mut asked: Vec<(&str, String)> = vec![("system", system)];
    for message in recent.into_iter().rev() {
        let (role, text) = if message.by_module {
            ("assistant", message.text.clone())
        } else {
            ("user", format!("{}: {}", name(message), message.text))
        };
        match asked.last_mut() {
            Some((last, words)) if *last == role => {
                words.push('\n');
                words.push_str(&text);
            }
            // Some models refuse a conversation the assistant begins.
            Some(("system", _)) if role == "assistant" => {}
            _ => asked.push((role, text)),
        }
    }
    let asked = asked
        .into_iter()
        .map(|(role, content)| json!({"role": role, "content": content}));
    json!({"messages": asked.collect::<Vec<_>>(), "max_tokens": ANSWER_TOKENS,
        "thinking": false, "waited_for": true, "schema": {"type": "object",
            "properties": {"asks": {"enum": ["talk", "remind", "do"]},
                "called": {"type": "string"}, "keep": {"type": "string"}, "say": {"type": "string"}},
            "required": ["asks", "called", "keep", "say"], "additionalProperties": false}})
}

#[derive(Deserialize)]
struct Said {
    asks: String,
    #[serde(default)]
    called: String,
    #[serde(default)]
    keep: String,
    say: String,
}

/// Whether it is the answer itself, such as to a sum, which a small model takes
/// for something to do. A promise is none.
fn answers(say: &str) -> bool {
    let say = say.to_lowercase();
    let words = say
        .split(|c: char| !c.is_alphanumeric())
        .collect::<Vec<_>>();
    let promise = [
        "i", "ll", "ok", "okay", "done", "sure", "set", "turned", "turning", "opened", "opening",
        "started", "sent", "will", "on", "off",
    ];
    say.contains(|c: char| c.is_ascii_digit()) && !words.iter().any(|word| promise.contains(word))
}

#[cfg(test)]
#[test]
fn a_sum_is_no_job() {
    assert!(answers("17 times 23 is 391"));
    assert!(!answers("ok, opened 2 windows"));
    assert!(!answers("i can't"));
}

/// What she says. What she can't do in a group she says herself: a small model
/// promises it.
fn said(answer: &Value) -> Result<String, String> {
    let text = answer["text"].as_str().unwrap_or_default();
    let said: Said = serde_json::from_str(text)
        .map_err(|_| "the model answered something eve could not read")?;
    Ok(match said.asks.as_str() {
        "remind" => NO_REMINDERS.into(),
        "do" if !answers(&said.say) => ONLY_TALK.into(),
        _ => plain(&said.say),
    })
}

/// Her words under the name this group gave her.
fn as_named(say: &str, her: &str, asked: &Message, messages: &[Message]) -> String {
    let say = say
        .strip_prefix(her)
        .and_then(|rest| rest.strip_prefix(':'))
        .map_or(say, str::trim);
    let say = crate::name::spelled(&crate::name::kept(say, her, &asked.text));
    let old = messages
        .iter()
        .filter_map(|m| for_her(m, her))
        .collect::<Vec<_>>();
    let say = crate::name::not_the_old(&say, her, &old);
    // Asked nothing else, she says no more than that.
    let long = within(&say, "AI") || say.chars().count() > 160;
    if gave(asked, her) && (long || !within(&say, her)) {
        return if mind::english(&asked.text) {
            format!("Okay, {her} it is.")
        } else {
            format!("{her}!")
        };
    }
    say
}

/// Her words, without the name a small model puts in front.
fn plain(text: &str) -> String {
    let text = mind::typed(text);
    let text = text.trim();
    let head = text.get(..4).unwrap_or_default().to_lowercase();
    let text = if head == "eve:" { &text[4..] } else { text };
    let text = text.trim().trim_matches('"').trim();
    let mut end = text.len().min(TEXT);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

impl Groups {
    pub fn new(file: PathBuf) -> Self {
        let kept = std::fs::read(&file).ok();
        let kept = kept.and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Self {
            file,
            kept: kept.unwrap_or_default(),
            list: vec![],
            people: vec![],
            messages: BTreeMap::new(),
            open: None,
            making: false,
            leaving: false,
            thinking: None,
            trouble: None,
            tries: 0,
            told: BTreeSet::new(),
        }
    }

    pub fn is_thinking(&self) -> bool {
        self.thinking.is_some()
    }

    fn keep(&self) {
        let text = json!(self.kept).to_string();
        if let Err(error) = std::fs::write(&self.file, text) {
            eprintln!("what was read in groups is not kept: {error}");
        }
    }

    /// Read them again. None at all while the person here has not allowed it.
    pub fn load(&mut self, eef: &mut dyn Eef, may: bool) {
        if !may {
            (self.list, self.open, self.trouble) = (vec![], None, None);
            return;
        }
        let found = match eef.call("group.list", json!({})) {
            Ok(found) => found,
            Err(why) => {
                self.trouble = Some(why);
                return;
            }
        };
        self.trouble = None;
        self.list = serde_json::from_value(found["groups"].clone()).unwrap_or_default();
        self.people = serde_json::from_value(found["people"].clone()).unwrap_or_default();
        for group in &self.list {
            let old = self.messages.get(&group.id).and_then(|all| all.last());
            if old.map(|m| &m.id) == group.last.as_ref() && old.is_some() {
                continue;
            }
            let params = json!({"group": group.id, "limit": READ});
            if let Ok(read) = eef.call("group.read", params) {
                let read = serde_json::from_value(read["messages"].clone());
                self.messages
                    .insert(group.id.clone(), read.unwrap_or_default());
            }
        }
        let ids = self.list.iter().map(|group| group.id.clone());
        let ids = ids.collect::<BTreeSet<_>>();
        self.kept.names.retain(|id, _| ids.contains(id));
        self.kept.notes.retain(|id, _| ids.contains(id));
        self.kept.hers.retain(|id, _| ids.contains(id));
        self.rename();
        self.messages.retain(|id, _| ids.contains(id));
        self.kept.seen.retain(|id, _| ids.contains(id));
        self.kept.done.retain(|id, _| ids.contains(id));
        self.open.take_if(|id| !ids.contains(id));
        self.look();
    }

    /// Take the names they gave her since.
    fn rename(&mut self) {
        let mut news = false;
        for group in &self.list {
            let known = self.kept.hers.get(&group.id);
            let now = hers(group, self.messages(&group.id), known);
            if now.0 > 0 && known != Some(&now) {
                self.kept.hers.insert(group.id.clone(), now);
                news = true;
            }
        }
        if news {
            self.keep();
        }
    }

    fn her(&self, group: &str) -> &str {
        self.kept.hers.get(group).map_or(EVE, |(_, name)| name)
    }

    fn messages(&self, group: &str) -> &[Message] {
        self.messages.get(group).map_or(&[], Vec::as_slice)
    }

    /// What is open on the page counts as seen.
    fn look(&mut self) {
        let Some(open) = self.open.clone() else {
            return;
        };
        self.told.remove(&open);
        let last = self.messages(&open).last().map(|m| m.id.clone());
        if let Some(last) = last
            && self.kept.seen.get(&open) != Some(&last)
        {
            self.kept.seen.insert(open, last);
            self.keep();
        }
    }

    /// What others wrote since the person here looked.
    fn unread(&self, group: &str, here: &str) -> usize {
        let messages = self.messages(group);
        let seen = self.kept.seen.get(group);
        let from = seen.and_then(|seen| messages.iter().position(|m| m.id == *seen));
        messages[from.map_or(0, |at| at + 1)..]
            .iter()
            .filter(|m| m.kind == "text" && (m.by_module || m.node != here))
            .count()
    }

    /// A line for the screen: once for each group until they look at it, and
    /// without a word of what was said.
    pub fn notice(&mut self, here: &str) -> Option<String> {
        let new = self.list.iter().find(|group| {
            !group.left && !self.told.contains(&group.id) && self.unread(&group.id, here) > 0
        })?;
        self.told.insert(new.id.clone());
        Some(format!("New messages in {}", new.name))
    }

    /// Think about the next message that is meant for her, in a group that was
    /// made here.
    pub fn think(&mut self, eef: &mut dyn Eef, here: &str, now: i64, words: &str) {
        if self.thinking.is_some() {
            return;
        }
        for group in self.list.iter().filter(|g| g.owner == here && !g.left) {
            let messages = self.messages(&group.id);
            let her = self.her(&group.id);
            let done = self.kept.done.get(&group.id);
            let from = done.and_then(|done| messages.iter().position(|m| m.id == *done));
            let new = from.map_or(0, |at| at + 1)..messages.len();
            let Some(at) = new
                .rev()
                .find(|at| now - messages[*at].at_ms < FRESH && meant(group, messages, *at, her))
            else {
                continue;
            };
            let about = &messages[at];
            match eef.begin(
                "model.run",
                question(
                    group,
                    messages,
                    about,
                    words,
                    self.kept.names.get(&group.id),
                    self.kept.notes.get(&group.id).map_or(&[], Vec::as_slice),
                    her,
                ),
            ) {
                Ok(id) => {
                    self.thinking = Some(Thinking {
                        id,
                        group: group.id.clone(),
                        about: about.id.clone(),
                    });
                }
                Err(why) => self.trouble = Some(why),
            }
            return;
        }
    }

    /// The model answered about a group. Whether this line was that.
    pub fn thought(&mut self, eef: &mut dyn Eef, line: &Value) -> Result<bool, String> {
        let Some(thinking) = self.thinking.take_if(|thinking| line["id"] == thinking.id) else {
            return Ok(false);
        };
        let (group, about) = (thinking.group, thinking.about);
        let read = answer(line);
        self.tries += 1;
        if self.tries < TRIES
            && read
                .as_ref()
                .is_ok_and(|read| read["busy"] != true && said(read).is_err())
        {
            // A small model sometimes says nothing readable. She thinks again.
            return Ok(true);
        }
        let named = read
            .as_ref()
            .is_ok_and(|read| self.name(&group, &about, read));
        if named && self.tries < TRIES {
            // Now that she knows whom she talks with, she answers.
            self.keep();
            return Ok(true);
        }
        self.tries = 0;
        self.kept.done.insert(group.clone(), about.clone());
        let noted = read
            .as_ref()
            .is_ok_and(|read| self.note(&group, &about, read));
        self.keep();
        let answered = read.and_then(|answer| {
            if answer["busy"] == true {
                return Ok("I can't think right now: the node I think on is in use.".into());
            }
            said(&answer)
        });
        let only_talks = answered
            .as_ref()
            .is_ok_and(|text| text == NO_REMINDERS || text == ONLY_TALK);
        let wrote = format!(
            "{} But I wrote it down here.",
            answered.as_deref().unwrap_or_default()
        );
        let her = self.her(&group).to_owned();
        let asked = self
            .messages(&group)
            .iter()
            .find(|m| m.id == about)
            .cloned();
        let answered = answered.map(|say| match &asked {
            Some(asked) => as_named(&say, &her, asked, self.messages(&group)),
            None => say,
        });
        let taken = self
            .taken(&group, &about)
            .or_else(|| self.not_free(&group, asked.as_ref()?));
        let text = match &answered {
            Ok(_) if taken.is_some() => taken.as_deref().unwrap_or_default(),
            Ok(_) if noted && only_talks => wrote.as_str(),
            Ok(text) if !text.is_empty() => text.as_str(),
            Ok(_) if noted => "Noted.",
            _ => "Sorry, I lost my thread. Ask me again?",
        };
        let still = self.messages(&group).iter().any(|m| m.id == about);
        let mut params = json!({"group": group, "text": text});
        // Whom she means, when others wrote in between.
        let last = self.messages(&group).iter().rfind(|m| m.kind == "text");
        if still && last.is_some_and(|m| m.id != about) {
            params["reply_to"] = json!(about);
        }
        eef.call("group.say", params)?;
        answered.map(|_| true)
    }

    /// Keep the name a model found in a message, if it is really there.
    /// Whether that is news.
    fn name(&mut self, group: &str, about: &str, read: &Value) -> bool {
        let text = read["text"].as_str().unwrap_or_default();
        let Some(called) = serde_json::from_str::<Said>(text)
            .ok()
            .and_then(|said| name_in(&said.called))
        else {
            return false;
        };
        let Some(message) = self.messages(group).iter().find(|m| m.id == about) else {
            return false;
        };
        // The names as they are now, with those from plain words.
        let of = self.list.iter().find(|g| g.id == group);
        let now = of.map(|of| self::called(of, self.messages(group), self.kept.names.get(group)));
        let same = |name: &str| name.to_lowercase() == called.to_lowercase();
        let known = now.as_ref().and_then(|now| now.get(&message.node));
        if known.is_some_and(|name| same(name)) {
            return false;
        }
        let taken = now.into_iter().flatten().any(|(node, name)| {
            node != message.node && name.to_lowercase() == called.to_lowercase()
        });
        let node_name = of.is_none_or(|of| !free(of, &called, &message.node, None));
        if !taken && !node_name && message.text.to_lowercase().contains(&called.to_lowercase()) {
            let (node, at) = (message.node.clone(), message.at_ms);
            let names = self.kept.names.entry(group.into()).or_default();
            names.insert(node, (at, called));
            return true;
        }
        false
    }

    /// What she says when they want to give her the name of somebody here.
    fn not_free(&self, group: &str, asked: &Message) -> Option<String> {
        let of = self.list.iter().find(|g| g.id == group)?;
        let name = for_her(asked, self.her(group)).filter(|name| name != EVE)?;
        (!free(of, &name, "", None))
            .then(|| format!("Someone here is called {name} already. What else can I be called?"))
    }

    /// What she says to someone who wants the name of somebody else here.
    fn taken(&self, group: &str, about: &str) -> Option<String> {
        let messages = self.messages(group);
        let message = messages.iter().find(|m| m.id == about)?;
        let name = given(&message.text)?;
        let of = self.list.iter().find(|g| g.id == group)?;
        let now = called(of, messages, self.kept.names.get(group));
        let same = |other: &str| other.to_lowercase() == name.to_lowercase();
        let others = of.members.iter().filter(|m| m.node != message.node);
        let mut others = others.map(|m| now.get(&m.node).unwrap_or(&m.name));
        others
            .any(|other| same(other))
            .then(|| format!("Someone here is called {name} already. What else can I call you?"))
    }

    /// Write down what she wants to remember of this group.
    fn note(&mut self, group: &str, about: &str, read: &Value) -> bool {
        let text = read["text"].as_str().unwrap_or_default();
        let Ok(said) = serde_json::from_str::<Said>(text) else {
            return false;
        };
        let Some(message) = self.messages(group).iter().find(|m| m.id == about) else {
            return false;
        };
        // Asked in plain words, it is written down whatever the model made of it.
        let keep = Some(said.keep.trim()).filter(|keep| comes_from(keep, &message.text));
        let keep = keep
            .or_else(|| to_remember(&message.text))
            .unwrap_or_default();
        // A question or a greeting is nothing to remember, whatever a small
        // model makes of it.
        let asks = message.text.trim_end().ends_with('?') || !comes_from(keep, &message.text);
        if !said.called.is_empty() && given(&message.text).is_some()
            || asks
            // One or two words are a name or a mood, where words have spaces.
            || keep.is_ascii() && keep.split_whitespace().count() < 3
            || keep.is_empty()
            || keep.chars().count() > 160
        {
            return false;
        }
        let note = Note {
            id: about.into(),
            node: message.node.clone(),
            text: keep.split_whitespace().collect::<Vec<_>>().join(" "),
        };
        let notes = self.kept.notes.entry(group.into()).or_default();
        if notes
            .iter()
            .any(|old| old.text.to_lowercase() == note.text.to_lowercase())
        {
            return false;
        }
        notes.push(note);
        if notes.len() > NOTES {
            notes.remove(0);
        }
        true
    }

    /// Something on the page. Whether it was about groups.
    pub fn done(&mut self, eef: &mut dyn Eef, name: &str, value: &str) -> bool {
        let made = match name {
            "go" => {
                self.open = Some(value.to_owned()).filter(|id| !id.is_empty());
                (self.making, self.leaving) = (false, false);
                Ok(())
            }
            "new-group" => {
                (self.making, self.open) = (true, None);
                Ok(())
            }
            "make-group" if !value.is_empty() => eef
                .call("group.make", json!({"name": value, "members": []}))
                .map(|made| {
                    self.making = false;
                    self.open = made["group"].as_str().map(Into::into);
                }),
            "group-say" if !value.is_empty() => self.with_open(
                eef,
                "group.say",
                |_| json!({"text": value, "by_person": true}),
            ),
            "add" | "kick" => self.with_open(eef, "group.set", |group| {
                let members = group.members.iter().map(|m| m.node.as_str());
                let mut members = members.collect::<BTreeSet<_>>();
                if name == "add" {
                    members.insert(value);
                } else {
                    members.remove(value);
                }
                json!({ "members": members })
            }),
            "forget-note" => {
                if let Some(notes) = self
                    .open
                    .as_ref()
                    .and_then(|open| self.kept.notes.get_mut(open))
                {
                    notes.retain(|note| note.id != value);
                }
                self.keep();
                Ok(())
            }
            "leave-group" => {
                self.leaving = true;
                Ok(())
            }
            "stay" => {
                self.leaving = false;
                Ok(())
            }
            "leave-group-now" if self.leaving => {
                let left = self.with_open(eef, "group.leave", |_| json!({}));
                self.leaving = false;
                left
            }
            _ => return false,
        };
        self.trouble = made.err();
        true
    }

    fn with_open(
        &self,
        eef: &mut dyn Eef,
        call: &str,
        params: impl FnOnce(&Group) -> Value,
    ) -> Result<(), String> {
        let open = self.list.iter().find(|g| Some(&g.id) == self.open.as_ref());
        let group = open.ok_or("that group is gone")?;
        let mut params = params(group);
        params["group"] = json!(group.id);
        eef.call(call, params).map(drop)
    }

    /// The private chat and the groups, like the channels of a server.
    pub fn channels(&self, here: &str) -> Vec<Value> {
        let kind = |on: bool| if on { "main" } else { "plain" };
        let private = self.open.is_none() && !self.making;
        let mut all = vec![button("go", "Private", "", kind(private))];
        for group in self.list.iter().filter(|g| !g.left || self.on(g)) {
            let label = match self.unread(&group.id, here) {
                0 => group.name.clone(),
                new => format!("{} ({new})", group.name),
            };
            all.push(button("go", &label, &group.id, kind(self.on(group))));
        }
        all.push(button("new-group", "New group", "", kind(self.making)));
        // A row holds eight. More groups than fit on a page are rare.
        let rows = all.chunks(8).take(6);
        rows.map(|some| json!({"type": "buttons", "buttons": some}))
            .collect()
    }

    fn on(&self, group: &Group) -> bool {
        self.open.as_ref() == Some(&group.id)
    }

    /// The page while a group is open or being made; none for the private chat.
    pub fn page(&self, here: &str, may_think: bool) -> Option<Vec<Value>> {
        let text = |text: &str| json!({"type": "text", "quiet": true, "text": text});
        let mut blocks = self.channels(here);
        let trouble = self.trouble.as_ref();
        let trouble = trouble.map(|why| text(&format!("That didn't work: {why}.")));
        if self.making {
            blocks.push(json!({"type": "ask", "name": "make-group",
                "label": "What is the group called?", "button": "Make it"}));
            blocks.push(text(
                "You add people after that. Everyone in a group reads all of it from then on.",
            ));
            blocks.extend(trouble);
            return Some(blocks);
        }
        let group = self.list.iter().find(|group| self.on(group))?;
        let mine = group.owner == here;
        let entries = self.messages(&group.id).iter().map(|m| {
            if m.kind != "text" {
                return json!({"id": m.id, "text": m.text, "at_ms": m.at_ms});
            }
            let from = if m.by_module {
                self.her(&group.id)
            } else {
                &m.name
            };
            json!({"id": m.id, "from": from, "mine": !m.by_module && m.node == here,
                "text": m.text, "at_ms": m.at_ms})
        });
        let mut entries = entries.collect::<Vec<_>>();
        let thinking = self.thinking.as_ref().is_some_and(|t| t.group == group.id);
        if thinking {
            entries.push(
                json!({"id": "thinking", "text": format!("{} is thinking", self.her(&group.id))}),
            );
        }
        blocks.push(json!({"type": "thread", "entries": entries}));
        blocks.extend(trouble);
        if group.left {
            blocks.push(text("You are no longer in this group."));
            return Some(blocks);
        }
        blocks.push(json!({"type": "ask", "name": "group-say",
            "label": format!("Write to {}", group.name), "button": "Send"}));
        if mine && !may_think {
            blocks.push(text(
                "I can't answer in this group: I may not use a model on this node yet.",
            ));
        }
        let her = self.her(&group.id);
        let also = if her == EVE { "" } else { " or \"eve\"" };
        blocks.push(text(&format!(
            "Say \"{her}\"{also} when you mean me. Anyone here can give me another name: \"eve, your name is Nova\". I know only what is written here, nothing from anyone's \
             private chat, and here I only talk. What I write down stays in this group."
        )));
        let row = |member: &Member, button: Option<Value>| {
            let maker = if member.node == group.owner {
                "made this group"
            } else {
                ""
            };
            json!({"id": member.node, "title": member.name, "text": maker,
                "buttons": button.into_iter().collect::<Vec<_>>()})
        };
        let members = group.members.iter().map(|m| {
            let kick = mine && m.node != here;
            row(m, kick.then(|| button("kick", "Kick", &m.node, "remove")))
        });
        blocks.push(json!({"type": "heading", "text": "In this group"}));
        blocks.push(json!({"type": "list", "items": members.collect::<Vec<_>>()}));
        if mine {
            let there = |node: &str| group.members.iter().any(|m| m.node == node);
            let others = self.people.iter().filter(|p| !there(&p.node)).take(100);
            let others = others.map(|p| row(p, Some(button("add", "Add", &p.node, "main"))));
            let others = others.collect::<Vec<_>>();
            blocks.push(json!({"type": "heading", "text": "Add to the group"}));
            blocks.push(if others.is_empty() {
                text("Nobody else has chat on.")
            } else {
                json!({"type": "list", "items": others})
            });
        }
        if let Some(notes) = self
            .kept
            .notes
            .get(&group.id)
            .filter(|notes| !notes.is_empty())
        {
            let items = notes.iter().rev().map(|note| {
                let of = group.members.iter().find(|m| m.node == note.node);
                json!({"id": note.id, "title": note.text,
                    "text": of.map_or("", |m| m.name.as_str()),
                    "buttons": [button("forget-note", "Forget", &note.id, "remove")]})
            });
            blocks.push(json!({"type": "heading", "text": "What I wrote down here"}));
            blocks.push(json!({"type": "list", "items": items.collect::<Vec<_>>()}));
        }
        let end = if self.leaving {
            blocks.push(text(if mine {
                "You made this group, so it ends for everyone when you leave."
            } else {
                "Leave this group? You get nothing more from it."
            }));
            vec![
                button("stay", "Stay", "", "main"),
                button("leave-group-now", "Leave", "", "remove"),
            ]
        } else {
            vec![button("leave-group", "Leave the group", "", "remove")]
        };
        blocks.push(json!({"type": "buttons", "buttons": end}));
        Some(blocks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_what_they_ask_to_be_called() {
        let is = |text: &str| given(text).unwrap_or_default();
        assert_eq!(is("call me milo"), "milo");
        assert_eq!(is("eve, can you call me Mister T please"), "Mister T");
        assert_eq!(is("hi! My name is Zoë."), "Zoë");
        for none in [
            "call me later",
            "dont call me milo",
            "they call me when its late",
            "call me when you are done with it",
            "what did i ask you to call me",
            "who am i",
        ] {
            assert_eq!(is(none), "", "{none}");
        }
    }

    #[test]
    fn what_she_should_remember_is_found() {
        let found = to_remember("eve remember that we play at Juno's");
        assert_eq!(found, Some("we play at Juno's"));
        assert_eq!(to_remember("do you remember that film"), None);
        assert_eq!(to_remember("i remember it"), None);
    }

    #[test]
    fn a_note_is_about_what_was_just_said() {
        assert!(comes_from(
            "plays Chess every Sunday",
            "i play chess every sunday"
        ));
        assert!(!comes_from(
            "plays Chess every Sunday",
            "what do i play on sundays"
        ));
        assert!(!comes_from("milo, Shelf", "whos in here"));
    }

    #[test]
    fn she_speaks_only_when_she_is_meant() {
        let member = |node: &str| Member {
            node: node.into(),
            name: node.to_uppercase(),
        };
        let mut group = Group {
            id: "room:1".into(),
            name: "Friends".into(),
            owner: "a".into(),
            left: false,
            members: vec![member("a"), member("b")],
            last: None,
        };
        let said =
            |id: &str, node: &str, by_module, minute: i64, text: &str, to: Option<&str>| Message {
                id: id.into(),
                at_ms: minute * MINUTE,
                node: node.into(),
                name: node.to_uppercase(),
                kind: "text".into(),
                by_module,
                text: text.into(),
                reply_to: to.map(Into::into),
            };
        let all = [
            said("1", "a", false, 0, "good evening everyone", None),
            said("2", "b", false, 1, "Eve, tea or coffee?", None),
            said("3", "a", true, 1, "Tea.", None),
            said("4", "b", false, 2, "why", None),
            said("5", "a", false, 2, "what's for dinner", None),
            said("6", "b", false, 9, "I disagree", Some("3")),
            said("7", "a", false, 9, "agreed", Some("5")),
            said("8", "a", false, 9, "eveないよ", None),
        ];
        let is = |group: &Group| {
            (0..all.len())
                .map(|at| meant(group, &all, at, EVE))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            is(&group),
            [false, true, false, true, false, true, false, true]
        );
        let mut jarvis = all.to_vec();
        jarvis.push(said("9", "b", false, 20, "your name is Max", None));
        assert_eq!(
            hers(&group, &jarvis, None).1,
            "eve",
            "said to somebody else"
        );
        jarvis.push(said(
            "10",
            "b",
            false,
            30,
            "eve your name is jarvis now",
            None,
        ));
        jarvis.push(said("11", "a", false, 40, "Jarvis who's here", None));
        let (at, her) = hers(&group, &jarvis, None);
        assert_eq!((at, her.as_str()), (30 * MINUTE, "Jarvis"));
        assert!(meant(&group, &jarvis, 10, &her) && !meant(&group, &jarvis, 10, EVE));
        let asked = question(&group, &jarvis, &jarvis[10], "Friday", None, &[], &her).to_string();
        assert!(asked.contains("You are Jarvis"));
        assert_eq!(
            as_named("I'm Eve.", &her, &jarvis[10], &jarvis),
            "I'm Jarvis."
        );
        jarvis.push(said("12", "a", false, 50, "jarvis, your name is b", None));
        assert_eq!(
            hers(&group, &jarvis, None).1,
            "Jarvis",
            "somebody has that name"
        );
        // Older messages are gone after a while; the name stays.
        assert_eq!(hers(&group, &all, Some(&(at, her))).1, "Jarvis");
        group.members.pop();
        assert!(meant(&group, &all, 0, EVE), "alone with her");
        assert_eq!(plain("eve: \"Tea.\""), "Tea.");
        let remind = json!({"text": r#"{"asks": "remind", "say": "I noted 9."}"#});
        assert!(super::said(&remind).unwrap().contains("private chat"));
        let asked = question(&group, &all, &all[3], "Friday", None, &[], EVE).to_string();
        assert!(asked.contains("B: why") && !asked.contains("dinner"));
        let mut named = all.to_vec();
        named.insert(0, said("0", "b", false, 0, "call me milo", None));
        named.insert(0, said("00", "a", false, 0, "eve call me Milo pls", None));
        let names = called(&group, &named, None);
        assert_eq!(names.len(), 1, "one milo is enough: {names:?}");
        let kept = Names::from([("b".into(), (MINUTE, "Kim".into()))]);
        group.members.push(member("b"));
        let note = Note {
            id: "0".into(),
            node: "b".into(),
            text: "has a boat".into(),
        };
        let asked = question(
            &group,
            &named,
            &named[5],
            "Friday",
            Some(&kept),
            &[note],
            EVE,
        )
        .to_string();
        assert!(asked.contains("- Kim: has a boat"));
        assert!(
            asked.contains("Kim: why")
                && asked.contains("Kim (a person who writes from the node B)")
        );
    }
}
