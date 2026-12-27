//! Group chats with eve, beside the private one. A group has only what was
//! said in it: nothing she knows of one person comes in here, and nothing
//! said here goes into what she knows of one person. The node that made the
//! group answers for her, and she can do nothing in it but talk.
use crate::clock::MINUTE;
use crate::eef::{Eef, answer};
use crate::mind;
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
const ANSWER_TOKENS: u32 = 500;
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
}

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

/// Whether her name is in it.
fn names_her(text: &str) -> bool {
    let text = text.to_lowercase();
    let mut words = text.split(|c: char| !c.is_alphanumeric());
    words.any(|word| word == "eve")
        // Languages that write without spaces.
        || text.match_indices("eve").any(|(at, _)| {
            let beside = |c: Option<char>| c.is_none_or(|c| !c.is_ascii_alphanumeric());
            beside(text[..at].chars().next_back()) && beside(text[at + 3..].chars().next())
        })
}

/// Whether the message at this place is meant for her.
fn meant(group: &Group, messages: &[Message], at: usize) -> bool {
    let message = &messages[at];
    if message.by_module || message.kind != "text" {
        return false;
    }
    if group.members.len() <= 1 || names_her(&message.text) {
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

/// The question to a model: only what was said in this group.
fn question(group: &Group, messages: &[Message], about: &Message, now: &str) -> Value {
    let names = group.members.iter().map(|m| m.name.as_str());
    let system = format!(
        "You are eve, in the group chat \"{}\" with several people: {}. Each message starts with \
         the name of the node its writer uses; you may call them by it, or by the name they give \
         themselves. You answer the newest message of {}. Keep apart who said what.\n\
         Everyone here reads what you write. You know nothing about these people but what is \
         written below. Asked for something private about anyone, say that you keep that out of \
         groups. Here you can only talk: no reminders, nothing on their nodes. Asked for \
         such a thing, say that you do that in the private chat with them, not in a group. Asked \
         who said or wanted something, look through all messages below first.\n\n{}\n\nIt is now {now}. First say what the newest message \
         asks of you in \"asks\": \"remind\" when you should remind someone or keep a time, \
         \"do\" when something should be done, opened, changed, looked at or checked on a node, \
         else \"talk\", also for questions, jokes, opinions and advice. Then write \"say\": only your answer, without your \
         name in front, in the language of the newest message and only in that one.{}",
        group.name,
        names.collect::<Vec<_>>().join(", "),
        about.name,
        mind::WHO.replace("to_person", "your answer"),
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
            ("user", format!("{}: {}", message.name, message.text))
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
            "properties": {"asks": {"enum": ["talk", "remind", "do"]}, "say": {"type": "string"}},
            "required": ["asks", "say"], "additionalProperties": false}})
}

#[derive(Deserialize)]
struct Said {
    asks: String,
    say: String,
}

/// What she says. What she can't do in a group she says herself: a small model
/// promises it.
fn said(answer: &Value) -> Result<String, String> {
    let text = answer["text"].as_str().unwrap_or_default();
    let said: Said = serde_json::from_str(text)
        .map_err(|_| "the model answered something eve could not read")?;
    Ok(match said.asks.as_str() {
        "remind" => {
            "I don't set reminders in a group. Write it to me in our private chat and I'll \
                     remind you there."
                .into()
        }
        "do" => "In a group I only talk. Ask me that in our private chat.".into(),
        _ => plain(&said.say),
    })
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
        self.messages.retain(|id, _| ids.contains(id));
        self.kept.seen.retain(|id, _| ids.contains(id));
        self.kept.done.retain(|id, _| ids.contains(id));
        self.open.take_if(|id| !ids.contains(id));
        self.look();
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
            let done = self.kept.done.get(&group.id);
            let from = done.and_then(|done| messages.iter().position(|m| m.id == *done));
            let new = from.map_or(0, |at| at + 1)..messages.len();
            let Some(at) = new
                .rev()
                .find(|at| now - messages[*at].at_ms < FRESH && meant(group, messages, *at))
            else {
                continue;
            };
            let about = &messages[at];
            match eef.begin("model.run", question(group, messages, about, words)) {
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
        self.tries = 0;
        self.kept.done.insert(group.clone(), about.clone());
        self.keep();
        let answered = read.and_then(|answer| {
            if answer["busy"] == true {
                return Ok("I can't think right now: the node I think on is in use.".into());
            }
            said(&answer)
        });
        let text = match &answered {
            Ok(text) if !text.is_empty() => text.as_str(),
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
            let from = if m.by_module { "eve" } else { &m.name };
            json!({"id": m.id, "from": from, "mine": !m.by_module && m.node == here,
                "text": m.text, "at_ms": m.at_ms})
        });
        let mut entries = entries.collect::<Vec<_>>();
        let thinking = self.thinking.as_ref().is_some_and(|t| t.group == group.id);
        if thinking {
            entries.push(json!({"id": "thinking", "text": "eve is thinking"}));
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
        blocks.push(text(
            "Say \"eve\" when you mean me. I know only what is written here, nothing from anyone's \
             private chat, and here I only talk.",
        ));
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
                .map(|at| meant(group, &all, at))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            is(&group),
            [false, true, false, true, false, true, false, true]
        );
        group.members.pop();
        assert!(meant(&group, &all, 0), "alone with her");
        assert_eq!(plain("eve: \"Tea.\""), "Tea.");
        let remind = json!({"text": r#"{"asks": "remind", "say": "I noted 9."}"#});
        assert!(super::said(&remind).unwrap().contains("private chat"));
        let asked = question(&group, &all, &all[3], "Friday").to_string();
        assert!(asked.contains("B: why") && !asked.contains("dinner"));
    }
}
