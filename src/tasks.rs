//! What eve can do on the person's computers through jobs she asks eef for.
//! A model picks from this list; eve writes the job, and eef decides whether
//! it is refused, waits for a yes or starts.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const SHOWN: usize = 4000;
/// How many entries of a folder she looks at, the last changed ones. eef passes
/// on 16 KiB, and an eef node from before that sends all or nothing.
const NEWEST: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Do {
    ShowNotice,
    ListFolder,
    ReadFile,
    WriteFile,
    OpenApp,
    WhatUsesIt,
    MarkInUse,
    MarkFree,
    LookAtScreen,
    LookThroughCamera,
    Listen,
    TurnOn,
    TurnOff,
    UseCamera,
    UseMicrophone,
}

/// What is a job, or something to see or hear.
pub const ALL: [Do; 11] = [
    Do::ShowNotice,
    Do::ListFolder,
    Do::ReadFile,
    Do::WriteFile,
    Do::OpenApp,
    Do::WhatUsesIt,
    Do::MarkInUse,
    Do::MarkFree,
    Do::LookAtScreen,
    Do::LookThroughCamera,
    Do::Listen,
];

/// What she can change where they are.
pub const CHANGES: [Do; 4] = [Do::TurnOn, Do::TurnOff, Do::UseCamera, Do::UseMicrophone];

impl Do {
    /// Chosen in a part of its own (mind::Thought::look).
    pub fn looks(self) -> bool {
        matches!(self, Self::LookAtScreen | Self::LookThroughCamera)
    }

    pub fn name(self) -> &'static str {
        match self {
            Do::ShowNotice => "show_notice",
            Do::ListFolder => "list_folder",
            Do::ReadFile => "read_file",
            Do::WriteFile => "write_file",
            Do::OpenApp => "open_app",
            Do::WhatUsesIt => "what_uses_it",
            Do::MarkInUse => "mark_in_use",
            Do::MarkFree => "mark_free",
            Do::LookAtScreen => "look_at_screen",
            Do::LookThroughCamera => "look_through_camera",
            Do::Listen => "listen",
            Do::TurnOn => "turn_on",
            Do::TurnOff => "turn_off",
            Do::UseCamera => "use_camera",
            Do::UseMicrophone => "use_microphone",
        }
    }
    /// eef's name for it, in the lists of what eve may do.
    fn command(self) -> &'static str {
        match self {
            Do::ShowNotice => "notify.show",
            Do::ListFolder | Do::ReadFile => "filesystem.read",
            Do::WriteFile => "filesystem.write",
            Do::OpenApp | Do::WhatUsesIt => "application.control",
            Do::MarkInUse | Do::MarkFree => "node.busy",
            Do::LookAtScreen => "screen.capture",
            Do::LookThroughCamera => "camera.capture",
            Do::Listen => "audio.capture",
            Do::TurnOn | Do::TurnOff | Do::UseCamera | Do::UseMicrophone => "",
        }
    }
    pub fn changes(self) -> bool {
        CHANGES.contains(&self)
    }
    /// The permission of eef it cannot be done without, when she may turn that
    /// one on.
    pub fn needs(self) -> Option<&'static str> {
        match self {
            Do::ListFolder | Do::ReadFile => Some("filesystem_read"),
            Do::OpenApp | Do::WhatUsesIt => Some("applications"),
            Do::LookAtScreen => Some("screen_capture"),
            Do::LookThroughCamera | Do::UseCamera => Some("camera"),
            Do::Listen | Do::UseMicrophone => Some("microphone"),
            _ => None,
        }
    }
    /// What eefn lets the model see or hear, when it is that and no job.
    pub fn sense(self) -> Option<&'static str> {
        match self {
            Do::LookAtScreen => Some("screen"),
            Do::LookThroughCamera => Some("camera"),
            Do::Listen => Some("microphone"),
            _ => None,
        }
    }
    fn needs_path(self) -> bool {
        matches!(
            self,
            Do::ListFolder | Do::ReadFile | Do::WriteFile | Do::OpenApp
        )
    }
    pub fn on_files(self) -> bool {
        matches!(self, Do::ListFolder | Do::ReadFile | Do::WriteFile)
    }
    fn needs_text(self) -> bool {
        matches!(self, Do::ShowNotice | Do::WriteFile)
    }
}

/// A node with what is open to her there now.
#[derive(Clone, Debug)]
pub struct Can {
    pub node: String,
    pub name: String,
    pub tasks: Vec<Do>,
}

/// From eef's answer about what is open; `names` of the nodes she sees.
pub fn open(answer: &Value, names: &[(String, String, String)], here: &str) -> Vec<Can> {
    let nodes = answer["nodes"].as_array().into_iter().flatten();
    let known = nodes.filter_map(|open| {
        let named = names.iter().find(|(id, ..)| open["node"] == **id);
        // The list of nodes comes later than a permission, and she knows where she is.
        let (node, name) = match named {
            Some((node, name, _)) => (node.as_str(), name.as_str()),
            None if open["node"] == *here => (here, "this PC"),
            None => return None,
        };
        let has = |task: &Do| {
            let how = &open["commands"][task.command()];
            // Seeing and hearing is only for the PC she runs on, and nobody is
            // asked in between.
            if task.sense().is_some() {
                *how == "allow" && node == here
            } else {
                !how.is_null()
            }
        };
        let tasks = ALL.into_iter().filter(has).collect::<Vec<_>>();
        (!tasks.is_empty()).then(|| Can {
            node: node.to_owned(),
            name: name.to_owned(),
            tasks,
        })
    });
    // As many as a small model can still read.
    known.take(20).collect()
}

/// Whether this waits for a permission that is off, in eefn's answer about
/// them, and that she may turn on.
pub fn waits(task: Do, settings: &Value) -> Option<&'static str> {
    let feature = task.needs()?;
    let now = &settings["permissions"][feature];
    (now["on"] == false && now["may_turn_on"] == true).then_some(feature)
}

/// Also what she could do here after turning on what it needs, and what she
/// can change here.
pub fn with_changes(
    can: &mut Vec<Can>,
    settings: &Value,
    names: &[(String, String, String)],
    here: &str,
) {
    // A guest in someone's network does not see how the nodes are.
    let name = names.iter().find(|(id, ..)| id == here);
    let name = name.map_or("this computer", |(_, name, _)| name.as_str());
    if !settings["permissions"].is_object() {
        return;
    }
    let more = ALL.into_iter().filter(|task| {
        let how = &settings["commands"][task.command()];
        let may = if task.sense().is_some() {
            *how == "allow"
        } else {
            *how != "off"
        };
        may && waits(*task, settings).is_some()
    });
    let more = more.chain(CHANGES).collect::<Vec<_>>();
    match can.iter_mut().find(|can| can.node == here) {
        Some(can) => {
            for task in more {
                if !can.tasks.contains(&task) {
                    can.tasks.push(task);
                }
            }
        }
        None => can.push(Can {
            node: here.into(),
            name: name.into(),
            tasks: more,
        }),
    }
}

/// "C:\\notes.txt", "/home/me", "\\\\disk\\photos" or "~/notes", not "my notes".
fn whole(path: &str) -> bool {
    let path = path.trim();
    let drive = path.as_bytes();
    path.starts_with(['/', '~', '\\'])
        || drive.len() > 1 && drive[0].is_ascii_alphabetic() && drive[1] == b':'
}

#[cfg(test)]
#[test]
fn a_notice_is_no_way_out_and_a_file_has_a_whole_path() {
    let can = [Can {
        node: "a".into(),
        name: "Desk".into(),
        tasks: ALL.to_vec(),
    }];
    let task = |what, path: &str, text: &str| {
        let (path, text) = (path.into(), text.into());
        let (node, on) = ("a".into(), "Desk".into());
        Task {
            what,
            node,
            on,
            path,
            text,
        }
        .possible(&can)
    };
    assert!(task(Do::ShowNotice, "", "Dinner"));
    assert!(!task(Do::ShowNotice, "chrome", "Chrome closed"));
    for path in [
        r"C:\notes.txt",
        "/home/me",
        r"\\disk\photos",
        "~/notes",
        "d:/x",
    ] {
        assert!(task(Do::ReadFile, path, ""), "{path}");
    }
    assert!(!task(Do::ReadFile, "notes file", "") && !task(Do::ListFolder, "", ""));
    assert!(task(Do::OpenApp, "notepad", ""));
}

/// One thing to do on one node, kept until its end is known.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Task {
    #[serde(rename = "do")]
    pub what: Do,
    pub node: String,
    /// The node's name, for words.
    pub on: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub path: String,
    /// What to write or show. It goes along once and is not kept.
    #[serde(skip)]
    pub text: String,
}

impl Task {
    pub fn possible(&self, can: &[Can]) -> bool {
        (!self.what.needs_path() || !self.path.trim().is_empty())
            && (!self.what.needs_text() || !self.text.trim().is_empty())
            // A small model that finds nothing fitting shows a notice about
            // the app or the file instead: that is not what they wanted.
            && (self.what != Do::ShowNotice || self.path.trim().is_empty())
            && (!self.what.on_files() || whole(&self.path))
            && can
                .iter()
                .any(|can| can.node == self.node && can.tasks.contains(&self.what))
    }

    /// Without the path or the words: the title stays in eef's history.
    pub fn title(&self) -> String {
        let what = match self.what {
            Do::ShowNotice => "Show a notice",
            Do::ListFolder => "Look in a folder",
            Do::ReadFile => "Read a file",
            Do::WriteFile => "Write or replace a file",
            Do::OpenApp => "Open an app",
            Do::WhatUsesIt => "See what uses memory and processor",
            Do::MarkInUse => "Keep eef's work away",
            Do::MarkFree => "Let eef's work back in",
            Do::LookAtScreen => "Look at the screen",
            Do::LookThroughCamera => "Look through the camera",
            Do::Listen => "Listen",
            Do::TurnOn => "Turn something on",
            Do::TurnOff => "Turn something off",
            Do::UseCamera => "Use another camera",
            Do::UseMicrophone => "Use another microphone",
        };
        format!("{what} on {}", self.on)
    }

    fn part(&self, at: usize) -> Value {
        let (capability, action, params) = match self.what {
            // Never a job: the picture or sound would be in eef's history.
            // And what she changes here goes to eefn itself.
            Do::LookAtScreen
            | Do::LookThroughCamera
            | Do::Listen
            | Do::TurnOn
            | Do::TurnOff
            | Do::UseCamera
            | Do::UseMicrophone => ("", "", json!({})),
            // eef takes one line of at most 200 bytes as a title.
            Do::ShowNotice => (
                "notify.show",
                "show",
                json!({"title": short(&one_line(&self.text), 180)}),
            ),
            Do::ListFolder => (
                "filesystem",
                "list",
                json!({"path": self.path, "newest": NEWEST}),
            ),
            Do::ReadFile => ("filesystem", "read", json!({"path": self.path})),
            Do::WriteFile => (
                "filesystem",
                "write",
                json!({"path": self.path, "content": self.text}),
            ),
            Do::OpenApp => (
                "application.control",
                "launch",
                json!({"application": self.path}),
            ),
            Do::WhatUsesIt => ("application.control", "list", json!({"top": 5})),
            Do::MarkInUse => (
                "node.busy",
                "set",
                json!({"mode": "busy", "reason": "asked through eve"}),
            ),
            Do::MarkFree => ("node.busy", "clear", json!({})),
        };
        let mut part = json!({"part": format!("p{at}"), "node": self.node,
            "capability": capability, "action": action, "params": params});
        if at > 0 {
            part["after"] = json!([format!("p{}", at - 1)]);
        }
        part
    }

    /// What came of it: the words for the person, and the words for a model
    /// when the first ones hold something from a file or folder. Whoever
    /// wrote that is not the person, so no model of hers reads it.
    fn came(&self, data: &Value) -> (String, Option<String>) {
        let (path, on) = (&self.path, &self.on);
        match self.what {
            Do::ShowNotice => (format!("The notice is on {on}."), None),
            Do::ListFolder => {
                let entries = data["entries"].as_array().into_iter().flatten();
                let names = entries.filter_map(|entry| entry.as_str()?.rsplit(['\\', '/']).next());
                let names = names.collect::<Vec<_>>();
                let more = if data["truncated"] == true {
                    "\n… and more."
                } else {
                    ""
                };
                let first = if names.len() > 1 && data["modified_ms"].is_array() {
                    ", the newest first"
                } else {
                    ""
                };
                let list = if names.is_empty() {
                    "nothing".into()
                } else {
                    short(&names.join("\n"), SHOWN)
                };
                (
                    format!("In {path} on {on}{first}:\n{list}{more}"),
                    Some(format!("I showed you what is in {path} on {on}.")),
                )
            }
            Do::ReadFile => {
                let content = data["content"].as_str().unwrap_or_default();
                (
                    format!("{path} on {on} says:\n{}", short(content, SHOWN)),
                    Some(format!("I showed you what {path} on {on} says.")),
                )
            }
            Do::WriteFile => (format!("I wrote {path} on {on}."), None),
            Do::OpenApp => (format!("I opened {path} on {on}."), None),
            Do::WhatUsesIt => (usage(data, on), None),
            Do::MarkInUse => (format!("eef keeps its work away from {on}."), None),
            Do::MarkFree => (format!("eef may use {on} again."), None),
            _ => (String::new(), None),
        }
    }
}

/// Which programs use the most, in a few lines. Only plain names: a program
/// may be called anything, and a model of hers reads this later.
fn usage(data: &Value, on: &str) -> String {
    const GB: f64 = 1_073_741_824.0;
    let (used, all) = (&data["memory_used_bytes"], &data["memory_total_bytes"]);
    let (Some(used), Some(all)) = (used.as_f64(), all.as_f64()) else {
        return format!("eef on {on} can't tell me that yet. It needs a newer version there.");
    };
    let name = |program: &Value| {
        let name = program["name"].as_str().unwrap_or_default();
        let name = name.strip_suffix(".exe").unwrap_or(name);
        let plain = |c: &char| c.is_alphanumeric() || " .-_+".contains(*c);
        name.chars().filter(plain).take(40).collect::<String>()
    };
    let list = |by: &str| data[by].as_array().cloned().unwrap_or_default();
    let mut say = format!(
        "{on} uses {:.1} of {:.0} GB of its memory.",
        used / GB,
        all / GB
    );
    let memory = list("by_memory");
    if !memory.is_empty() {
        say += " The most goes to:";
    }
    for program in &memory {
        let bytes = program["memory_bytes"].as_f64().unwrap_or_default();
        say += &format!("\n{}: {:.1} GB", name(program), bytes / GB);
    }
    let busy = list("by_cpu");
    let busy = busy.iter().take(3).map(|program| {
        let percent = program["cpu_percent"].as_f64().unwrap_or_default();
        format!("{} {percent:.0}%", name(program))
    });
    let busy = busy.collect::<Vec<_>>().join(", ");
    if !busy.is_empty() {
        say += &format!("\nThe processor works for: {busy}.");
    }
    if data["hidden_processes"].as_u64() > Some(0) && memory.is_empty() {
        say += " I may not see which programs that is.";
    }
    say
}

#[cfg(test)]
#[test]
fn what_uses_the_memory_is_said_plainly() {
    let gb = |n: u64| n * 1_073_741_824;
    let data = json!({"memory_used_bytes": gb(12), "memory_total_bytes": gb(32), "hidden_processes": 0,
        "by_memory": [{"name": "chrome.exe", "memory_bytes": gb(4)}, {"name": "a\"{b}\n.exe", "memory_bytes": gb(1)}],
        "by_cpu": [{"name": "game.exe", "cpu_percent": 41.2}]});
    assert_eq!(
        usage(&data, "Desk"),
        "Desk uses 12.0 of 32 GB of its memory. The most goes to:\nchrome: 4.0 GB\nab: 1.0 GB\n\
         The processor works for: game 41%."
    );
    assert!(usage(&json!({"processes": []}), "Shelf").contains("newer version"));
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// At most so many bytes, with a sign that more is missing.
fn short(text: &str, most: usize) -> String {
    if text.len() <= most {
        return text.into();
    }
    let mut end = most;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}

/// Kept in the person's store while a job is open.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Job {
    pub job: String,
    pub tasks: Vec<Task>,
}

pub fn title(tasks: &[Task]) -> String {
    let more = match tasks.len() {
        0 | 1 => String::new(),
        n => format!(" and {} more", n - 1),
    };
    short(&format!("{}{more}", tasks[0].title()), 180)
}

/// The job for eef. One after the other, as they were asked for.
pub fn proposal(person: &str, tasks: &[Task]) -> Value {
    let parts = tasks.iter().enumerate().map(|(at, task)| task.part(at));
    json!({"title": title(tasks), "why": "You asked eve to do this.", "person": person,
        "parts": parts.collect::<Vec<_>>()})
}

/// What to say when a job has ended, and what a model may know of it.
pub fn end(tasks: &[Task], state: &str, parts: &Value) -> (String, Option<String>) {
    match state {
        "refused" => return ("All right, I left it.".into(), None),
        "lost" => {
            let say = "I asked for that, but nobody knows any more what came of it.";
            return (say.into(), None);
        }
        _ => {}
    }
    let parts = parts.as_array().into_iter().flatten();
    let parts = parts
        .filter_map(|part| Some((part["part"].as_str()?, part)))
        .collect::<BTreeMap<_, _>>();
    let (mut say, mut brief, mut hides) = (vec![], vec![], false);
    for (at, task) in tasks.iter().enumerate() {
        let part = parts.get(format!("p{at}").as_str());
        let (words, instead) = match part {
            Some(part) if part["state"] == "succeeded" => task.came(&part["data"]),
            Some(part) if part["error"].is_string() => {
                let why = part["error"].as_str().unwrap_or_default();
                let words = match why {
                    "private_folder_nothing_done" => {
                        format!(
                            "{}: that folder is private, so I left it alone.",
                            task.title()
                        )
                    }
                    "execution_failed_effects_unknown" => {
                        format!("{}: I tried, but it did not work there.", task.title())
                    }
                    _ => {
                        let why = short(&why.replace('_', " "), 200);
                        format!("{}: that did not work ({why}).", task.title())
                    }
                };
                (words, None)
            }
            _ => (format!("{}: that was not done.", task.title()), None),
        };
        hides |= instead.is_some();
        brief.push(instead.unwrap_or_else(|| words.clone()));
        say.push(words);
    }
    if say.is_empty() {
        return ("That job has ended.".into(), None);
    }
    (say.join("\n"), hides.then(|| brief.join("\n")))
}
