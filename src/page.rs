//! eve's page, described in blocks that any dashboard of eef can draw.
use crate::clock;
use crate::eve::{Eve, SOON};
use crate::memory::{By, Memory, Wish};
use crate::watch::KINDS;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// About how much of the thread the page holds, in bytes.
const THREAD: usize = 100_000;
/// How many facts it lists.
const FACTS: usize = 100;

fn button(name: &str, label: &str, value: &str, kind: &str) -> Value {
    json!({"name": name, "label": label, "value": value, "kind": kind})
}

fn view(badge: String, blocks: Vec<Value>) -> Value {
    json!({"title": "eve", "badge": badge, "blocks": blocks})
}

/// Before she knows who uses this PC.
pub fn who(names: &[(String, String)], new: bool) -> Value {
    let mut blocks = vec![json!({"type": "text",
        "text": "Hi, I'm eve. I live on your PC, remember what you tell me and remind you of things. \
                 What I know about you is kept on your own PCs. If I think with the AI model of \
                 a friend's PC, that PC can read what you write to me."})];
    if names.is_empty() || new {
        blocks.push(json!({"type": "ask", "name": "call-me",
            "label": "What should I call you?", "button": "That's me"}));
    } else {
        blocks.push(json!({"type": "heading", "text": "Who is here?"}));
        // A few at a time: a row holds only so many.
        for some in names.chunks(8) {
            let buttons = some
                .iter()
                .map(|(person, name)| {
                    let name = if name.is_empty() { "Someone" } else { name };
                    button("i-am", name, person, "main")
                })
                .collect::<Vec<_>>();
            blocks.push(json!({"type": "buttons", "buttons": buttons}));
        }
        blocks.push(json!({"type": "buttons",
            "buttons": [button("someone-new", "Someone new", "", "plain")]}));
    }
    view(String::new(), blocks)
}

fn wish(wish: &Wish) -> (String, String) {
    match wish {
        Wish::Routine { routine } => (
            format!("{}: {}", routine.title, routine.when.words()),
            format!("I will say: {}", routine.say),
        ),
        Wish::ForgetFact { text, .. } => ("Forget this".into(), text.clone()),
        Wish::StopRoutine { title, .. } => ("Stop this routine".into(), title.clone()),
        Wish::Do { tasks, .. } => (
            crate::tasks::title(tasks),
            "That is not the node you are at.".into(),
        ),
        Wish::Change { change, on, .. } => (change.title(), format!("For eef on {on}.")),
    }
}

pub fn person(
    eve: &Eve,
    memory: &Memory,
    next: Option<String>,
    misses: &Value,
    nodes: &[(String, String, String)],
    quiet: &BTreeSet<String>,
) -> Value {
    if let Some(blocks) = eve.groups.page(&eve.node, eve.uses.contains("models")) {
        return view(String::new(), blocks);
    }
    let mut left = THREAD;
    let mut entries = memory
        .thread
        .iter()
        .rev()
        .take_while(|said| {
            let size = said.is.text.len() + 200;
            let fits = left >= size;
            left = left.saturating_sub(size);
            fits
        })
        .map(|said| {
            let mine = said.is.by == By::Person;
            let from = if mine {
                memory.name.as_str()
            } else {
                memory.her()
            };
            json!({"id": said.key, "from": from, "mine": mine, "text": said.is.text,
                "at_ms": said.at_ms})
        })
        .collect::<Vec<_>>();
    entries.reverse();
    let thinking = eve.thinks_of(&memory.person);
    if thinking {
        entries.push(json!({"id": "thinking", "text": format!("{} is thinking", memory.her())}));
    }
    let mut blocks = if eve.uses.contains("groups") {
        eve.groups.channels(&eve.node)
    } else {
        vec![]
    };
    if eve.full >= SOON {
        let text = if eve.full >= 100 {
            "My memory of you is full. I can't keep anything new, so I can't answer you either. \
             Your reminders still come, and nothing old was dropped."
                .to_owned()
        } else {
            format!(
                "My memory of you is {}% full. When it is full I can't keep anything new. \
                 I never drop anything old by myself.",
                eve.full
            )
        };
        blocks.push(json!({"type": "text", "text": text}));
    }
    blocks.extend([
        json!({"type": "thread", "entries": entries}),
        json!({"type": "ask", "name": "say", "label": format!("Write to {}", memory.her()), "button": "Send"}),
    ]);
    if memory.unanswered().is_some() && !thinking {
        if let Some((_, why)) = eve.trouble.as_ref().filter(|(p, _)| *p == memory.person) {
            let more = match eve.waits() {
                Some(_) => " I will try again by myself.",
                None => "",
            };
            blocks
                .push(json!({"type": "text", "text": format!("I could not answer: {why}.{more}")}));
        }
        blocks.push(json!({"type": "buttons",
            "buttons": [button("again", "Try again", "", "plain")]}));
    }
    if !memory.wishes.is_empty() {
        let items = memory.wishes.iter().map(|kept| {
            let (title, text) = wish(&kept.is);
            json!({"id": kept.key, "title": title, "text": text, "buttons": [
                button("yes", "Yes", &kept.key, "main"), button("no", "No", &kept.key, "plain")]})
        });
        blocks.push(json!({"type": "heading", "text": "Waiting for your yes"}));
        blocks.push(json!({"type": "list", "items": items.collect::<Vec<_>>()}));
    }
    if !memory.jobs.is_empty() {
        let items = memory.jobs.iter().filter(|kept| !kept.is.tasks.is_empty());
        let items = items.map(|kept| {
            let running = eve.running.contains(&kept.is.job);
            let text = if running {
                "Running now."
            } else {
                "Asked for. If eef wants your yes, it is on Home."
            };
            let mut item = json!({"id": kept.key, "title": crate::tasks::title(&kept.is.tasks),
                "text": text});
            if !running {
                item["buttons"] = json!([button("leave", "Leave it", &kept.is.job, "plain")]);
            }
            item
        });
        blocks.push(json!({"type": "heading", "text": "What I asked eef to do"}));
        blocks.push(json!({"type": "list", "items": items.collect::<Vec<_>>()}));
    }
    if !eve.uses.contains("models") {
        blocks.push(json!({"type": "text",
            "text": "I can't think on this PC yet, because I may not use an AI model here. You can allow it on \
                     the Modules page."}));
    }
    let off: Vec<&str> = [
        ("notices", "show notices on this screen"),
        ("status", "see how your PCs are doing"),
        ("jobs", "do things you ask for"),
        ("settings", "change permissions when you ask"),
        ("groups", "talk in group chats"),
    ]
    .into_iter()
    .filter(|(what, _)| !eve.uses.contains(*what))
    .map(|(_, does)| does)
    .collect();
    if let Some((last, rest)) = off.split_last() {
        let all = if rest.is_empty() {
            (*last).to_owned()
        } else {
            format!("{} or {last}", rest.join(", "))
        };
        blocks.push(json!({"type": "text", "quiet": true,
            "text": format!("I may not {all} yet. You can change that on the Modules page.")}));
    }
    blocks.push(json!({"type": "heading", "text": "Routines"}));
    if memory.routines.is_empty() {
        blocks.push(json!({"type": "text", "quiet": true,
            "text": "None yet. Tell me what to remind you of, and when."}));
    } else {
        let items = memory.routines.iter().map(|routine| {
            json!({"id": routine.key, "title": routine.is.title, "text": routine.is.when.words(),
                "buttons": [button("stop-routine", "Stop", &routine.key, "remove")]})
        });
        blocks.push(json!({"type": "list", "items": items.collect::<Vec<_>>()}));
    }
    if !nodes.is_empty() {
        // As many as fit in a list.
        let items = nodes.iter().take(100);
        let items = items.map(|(id, name, how)| json!({"id": id, "title": name, "text": how}));
        blocks.push(json!({"type": "heading", "text": "Your nodes"}));
        blocks.push(json!({"type": "list", "items": items.collect::<Vec<_>>()}));
        let items = KINDS.iter().map(|(kind, title)| {
            let (text, button) = if quiet.contains(*kind) {
                (
                    "I keep quiet about this.",
                    button("warn", "Warn me", kind, "plain"),
                )
            } else {
                (
                    "I warn you once.",
                    button("quiet", "Don't warn me", kind, "plain"),
                )
            };
            json!({"id": kind, "title": title, "text": text, "buttons": [button]})
        });
        blocks.push(json!({"type": "heading", "text": "What I watch"}));
        blocks.push(json!({"type": "list", "items": items.collect::<Vec<_>>()}));
    }
    blocks.push(json!({"type": "heading", "text": "What I know about you"}));
    if memory.facts.is_empty() {
        blocks.push(json!({"type": "text", "quiet": true, "text": "Only your name so far."}));
    } else {
        let items = memory.facts.iter().rev().take(FACTS).map(|fact| {
            let day = clock::day(&*eve.zone, fact.since());
            let mut told = format!("You told me on {day}");
            let node = nodes.iter().find(|(id, _, _)| *id == fact.is.node);
            if let Some((_, name, _)) = node {
                told += &format!(", on {name}");
            }
            json!({"id": fact.key, "title": fact.is.text, "text": told + ".", "buttons": [
                button("fact-over", "Not any more", &fact.key, "plain"),
                button("forget-fact", "Forget", &fact.key, "remove")]})
        });
        blocks.push(json!({"type": "list", "items": items.collect::<Vec<_>>()}));
    }
    if memory.facts.len() > FACTS {
        let all = memory.facts.len();
        let text = format!("The newest {FACTS} of {all}. I still know the others.");
        blocks.push(json!({"type": "text", "quiet": true, "text": text}));
    }
    if !memory.past.is_empty() {
        let items = memory.past.iter().rev().take(FACTS).map(|fact| {
            let from = clock::day(&*eve.zone, fact.since());
            let to = clock::day(&*eve.zone, fact.is.over_ms.unwrap_or_default());
            json!({"id": fact.key, "title": fact.is.text,
                "text": format!("Told on {from}, over since {to}."), "buttons": [
                button("fact-true", "Still true", &fact.key, "plain"),
                button("forget-fact", "Forget", &fact.key, "remove")]})
        });
        blocks.push(json!({"type": "heading", "text": "How it was before"}));
        blocks.push(json!({"type": "list", "items": items.collect::<Vec<_>>()}));
    }
    blocks.push(json!({"type": "heading", "text": "How I am with you"}));
    if let Some(her) = &memory.called {
        blocks.push(
            json!({"type": "list", "items": [{"id": "her-name", "title": format!("You call me {her}"),
            "text": "That is between us: others and groups call me as they like.",
            "buttons": [button("her-name", "Back to eve", "", "remove")]}]}),
        );
    }
    blocks.push(json!({"type": "ask", "name": "her-name",
        "label": "Another name for me", "button": "Call me that"}));
    if let Some(manner) = &memory.manner {
        blocks.push(
            json!({"type": "list", "items": [{"id": "manner", "title": manner,
            "buttons": [button("manner", "Take it back", "", "remove")]}]}),
        );
    }
    if !memory.habits.has.is_empty() {
        let items = memory.habits.has.iter().map(|habit| {
            let (does, why) = habit.words();
            json!({"id": habit.name(), "title": does, "text": format!("{why} I picked it up."),
                "buttons": [button("not-that", "Don't", habit.name(), "remove")]})
        });
        blocks.push(json!({"type": "list", "items": items.collect::<Vec<_>>()}));
    }
    if !memory.habits.no.is_empty() {
        blocks.push(json!({"type": "buttons", "buttons": [
            button("that-again", "Pick up my habits again", "", "plain")]}));
    }
    blocks.push(json!({"type": "ask", "name": "manner",
        "label": "In your own words, such as: tease me more, or keep it short", "button": "Be like that"}));
    blocks.push(json!({"type": "heading", "text": "What I'm doing"}));
    let doing = match (thinking, next) {
        (true, _) => "Thinking about what you wrote.".into(),
        (false, Some(next)) => format!("Waiting. Next: {next}."),
        (false, None) => "Waiting for you.".to_owned(),
    };
    blocks.push(json!({"type": "text", "quiet": true, "text": doing}));
    if let Some(model) = &eve.model {
        let (text, again) = match eve.models.of(model) {
            _ if eve.trial.is_some() => ("I'm trying it on a few made-up tasks.".to_owned(), false),
            Some(found) => {
                let is = if found.works() {
                    "Works for me"
                } else {
                    "Only for talking"
                };
                let (good, of) = (found.good, found.of);
                (
                    format!("{is}: it got {good} of {of} made-up tasks right."),
                    true,
                )
            }
            None => (
                "I'll try it on a few made-up tasks when you're not writing.".into(),
                false,
            ),
        };
        let mut item = json!({"id": "model", "title": model, "text": text});
        if again {
            item["buttons"] = json!([button("try-model", "Try again", "", "plain")]);
        }
        blocks.push(json!({"type": "heading", "text": "The model I think with"}));
        blocks.push(json!({"type": "list", "items": [item]}));
    }
    let misses = misses["notes"].as_array().into_iter().flatten().rev().map(|note| {
        let data = &note["change"]["data"];
        json!({"id": crate::memory::key(&note["id"]), "title": tried(&data["what"]), "text": data["why"]})
    });
    let misses = misses.collect::<Vec<_>>();
    if !misses.is_empty() {
        blocks.push(json!({"type": "heading", "text": "What didn't work lately"}));
        blocks.push(json!({"type": "list", "items": misses}));
    }
    let end = if eve.sure {
        blocks.push(
            json!({"type": "text", "text": "Forget our conversation, your routines and \
            everything I know about you, on every node? This cannot be undone."}),
        );
        vec![
            button("keep-me", "Keep it", "", "main"),
            button("forget-me-now", "Forget everything", "", "remove"),
        ]
    } else {
        vec![
            button("not-me", &format!("I'm not {}", memory.name), "", "plain"),
            button("forget-me", "Forget everything about me", "", "remove"),
        ]
    };
    blocks.push(json!({"type": "buttons", "buttons": end}));
    let waiting = memory.wishes.len();
    view(
        if waiting > 0 {
            waiting.to_string()
        } else {
            String::new()
        },
        blocks,
    )
}

/// What she was doing when it did not work, in words for a person.
fn tried(what: &Value) -> &str {
    match what.as_str().unwrap_or_default() {
        "model.run" => "Thinking of an answer",
        "job.propose" | "task" => "Doing what you asked",
        "notice.show" => "Showing a notice",
        "store.add" => "Remembering something",
        "routine" => "Setting up a routine",
        _ => "Something else",
    }
}
