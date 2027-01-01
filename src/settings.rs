//! What eve may change of the eef node someone is at: some permissions, and
//! which camera and microphone eef uses. Only when they asked for just that,
//! or when what they asked for needs it. In any doubt she asks for a yes.
//! eefn checks its own part of this again (docs/MODULE-SETTINGS.md in eef).
use crate::eef::Eef;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// A permission: eef's name, how she calls it, and words people use for it.
struct Permission {
    feature: &'static str,
    name: &'static str,
    words: &'static [&'static str],
}

const fn one(
    feature: &'static str,
    name: &'static str,
    words: &'static [&'static str],
) -> Permission {
    Permission {
        feature,
        name,
        words,
    }
}

/// A word with a space is looked for as it is, the others as whole words.
const PERMISSIONS: &[Permission] = &[
    one(
        "filesystem_write",
        "changing files",
        &[
            "changing files",
            "change files",
            "writing files",
            "write files",
            "file writing",
            "modify files",
            "modifying files",
        ],
    ),
    one(
        "process_execution",
        "running programs",
        &["running programs", "run programs", "commands"],
    ),
    one(
        "filesystem_read",
        "reading files",
        &["files", "file", "folders", "folder"],
    ),
    one(
        "applications",
        "seeing and opening apps",
        &["apps", "app", "applications"],
    ),
    one(
        "http_requests",
        "web requests",
        &["web requests", "http", "network requests"],
    ),
    one(
        "speech_to_text",
        "speech recognition",
        &["speech recognition", "speech to text", "transcription"],
    ),
    one(
        "wake_on_lan",
        "waking other computers",
        &[
            "wake on lan",
            "waking other computers",
            "wake other computers",
        ],
    ),
    one("camera", "the camera", &["camera", "cam", "webcam"]),
    one("microphone", "the microphone", &["microphone", "mic"]),
    one(
        "audio_output",
        "sound",
        &["sound", "audio", "speakers", "speaker"],
    ),
    one(
        "text_to_speech",
        "spoken words",
        &["spoken words", "text to speech", "tts"],
    ),
    one(
        "screen_capture",
        "seeing the screen",
        &[
            "seeing the screen",
            "screen",
            "screen capture",
            "screenshots",
        ],
    ),
    one(
        "input_control",
        "the keyboard and mouse",
        &["keyboard", "mouse", "keyboard and mouse", "input"],
    ),
];

/// The names a model chooses from.
pub fn names() -> String {
    let names = PERMISSIONS.iter().map(|permission| permission.name);
    names.collect::<Vec<_>>().join(", ")
}

pub fn called(feature: &str) -> &str {
    let known = PERMISSIONS.iter().find(|one| one.feature == feature);
    known.map_or(feature, |one| one.name)
}

pub fn split(text: &str) -> Vec<String> {
    let text = text.to_lowercase().replace(['\'', '\u{2019}'], "");
    let words = text.split(|c: char| !c.is_alphanumeric());
    words.filter(|w| !w.is_empty()).map(str::to_owned).collect()
}

pub fn has(words: &[String], one: &str) -> bool {
    let one = split(one);
    words.windows(one.len()).any(|some| some == one)
}

/// Whether it may be about keeping eef's work off a computer, or not any more.
pub fn speaks_of_use(text: &str) -> bool {
    let words = split(text);
    let use_words = [
        "use", "using", "busy", "free", "off", "away", "game", "gaming", "play", "playing", "leave",
    ];
    use_words.iter().any(|word| has(&words, word)) || !text.is_ascii()
}

/// Whether it is an order to delete something.
pub fn deletes(text: &str) -> bool {
    let words = split(text);
    let verbs = ["delete", "remove", "erase", "del", "trash"];
    orders(text, &words, &verbs) || deletes_in(text).is_some()
}

/// To delete, a file, and that she can't, in other languages.
const DELETES: [(&[&str], &[&str], &str); 5] = [
    (
        &["ลบ"],
        &["ไฟล์", "โฟลเดอร์", "download", "ดาวน์โหลด", "desktop", "รูป"],
        "ฉันลบอะไรในคอมของคุณไม่ได้ค่ะ ยังไม่มีอะไรเปลี่ยนนะ",
    ),
    (
        &["lösch", "loesch"],
        &["datei", "ordner", "download", "desktop"],
        "Löschen kann ich auf deinen Computern nichts. Es wurde nichts geändert.",
    ),
    (
        &["borra", "elimina"],
        &["archivo", "carpeta", "download", "descargas"],
        "No puedo borrar nada en tus ordenadores. No ha cambiado nada.",
    ),
    (
        &["supprime", "efface"],
        &["fichier", "dossier", "download", "téléchargement"],
        "Je ne peux rien supprimer sur tes ordinateurs. Rien n'a changé.",
    ),
    (
        &["hapus"],
        &["file", "berkas", "folder", "download"],
        "Aku tidak bisa menghapus apa pun di komputermu. Tidak ada yang berubah.",
    ),
];

fn deletes_in(text: &str) -> Option<&'static str> {
    let text = text.to_lowercase();
    let has = |list: &[&str]| list.iter().any(|word| text.contains(word));
    let found = DELETES
        .iter()
        .find(|(verbs, what, _)| has(verbs) && has(what));
    found.map(|(.., no)| *no)
}

/// That she can't delete, in their language.
pub fn cannot_delete(text: &str) -> &'static str {
    deletes_in(text).unwrap_or("I can't delete anything on your computers. Nothing was changed.")
}

/// Whether they name this node.
pub fn names_node(text: &str, node: &str) -> bool {
    !split(node).is_empty() && has(&split(text), node)
}

/// How the permissions are here now, for when they ask.
pub fn now(settings: &Value) -> String {
    let which = |on: bool| {
        let some = PERMISSIONS
            .iter()
            .filter(|one| settings["permissions"][one.feature]["on"] == on);
        let some = some.map(|one| one.name).collect::<Vec<_>>();
        if some.is_empty() {
            "nothing".into()
        } else {
            some.join(", ")
        }
    };
    format!("on: {}; off: {}", which(true), which(false))
}

/// The permission these words are about, unless they are about none or several.
pub fn meant(text: &str) -> Option<&'static str> {
    let words = split(text);
    if let Some(exact) = PERMISSIONS.iter().find(|one| split(one.name) == words) {
        return Some(exact.feature);
    }
    let about = |one: &&Permission| one.words.iter().any(|word| has(&words, word));
    // "changing files" has "files" in it too, so the first ones win over it.
    let mut found = PERMISSIONS.iter().filter(about);
    let first = found.next()?;
    let more = found.any(|one| {
        !(one.feature == "filesystem_read"
            && ["filesystem_write", "process_execution"].contains(&first.feature))
    });
    (!more).then_some(first.feature)
}

fn negated(words: &[String]) -> bool {
    ["dont", "not", "never", "without", "no"]
        .iter()
        .any(|word| has(words, word))
}

const ORDERS: [&str; 10] = [
    "turn",
    "switch",
    "enable",
    "disable",
    "allow",
    "activate",
    "deactivate",
    "block",
    "stop",
    "put",
];

/// Whether all they wrote is one short order that begins with one of these:
/// what a friend or a text they pasted says is not theirs.
fn orders(text: &str, words: &[String], verbs: &[&str]) -> bool {
    const BEFORE: [&str; 20] = [
        "hey", "hi", "ok", "okay", "yes", "yeah", "eve", "please", "pls", "can", "could", "will",
        "would", "you", "now", "then", "and", "also", "just", "go",
    ];
    let first = words.iter().find(|word| !BEFORE.contains(&word.as_str()));
    !text.trim().contains('\n')
        && words.len() <= 14
        && first.is_some_and(|word| verbs.contains(&word.as_str()))
}

/// Whether they told her to use another camera or microphone.
pub fn told_to_use(text: &str) -> bool {
    let words = split(text);
    let verbs = ["use", "switch", "change", "pick", "choose", "take", "set"];
    orders(text, &words, &verbs) && !negated(&words)
}

/// Whether they want her to look or to listen now, not to choose with what:
/// "what do you see through my camera?"
pub fn wants_sense(text: &str, feature: &str) -> bool {
    let words = split(text);
    let with: &[&str] = match feature {
        "camera" => &["see", "look", "through", "view", "show", "describe"],
        "microphone" => &["hear", "listen"],
        _ => return false,
    };
    speaks_of(text, feature) && !told_to_use(text) && with.iter().any(|word| has(&words, word))
}

/// "can you see me": whether she watches them. That is no wish to be seen, and
/// opening the camera would be the wrong answer to it.
pub fn asks_if_seen(text: &str) -> bool {
    let words = split(text).join(" ");
    let start = ["can", "do", "are", "could"].iter().any(|start| {
        words.starts_with(&format!("{start} you ")) || words.starts_with(&format!("{start} u "))
    });
    let end = [
        " see me",
        " watching me",
        " watch me",
        " spying on me",
        " spy on me",
    ]
    .iter()
    .any(|end| words.ends_with(end));
    start && end
}

/// "now what do you see", "again?": to look once more with what was looked
/// through last. `right_after` a look, less is enough.
pub fn looks_again(text: &str, right_after: bool) -> bool {
    let words = split(text);
    if !right_after && asks_if_seen(text) {
        return false;
    }
    let one_of = |words: &[String], of: &[&str]| words.iter().all(|w| of.contains(&w.as_str()));
    let small = [
        "now", "and", "ok", "so", "right", "rn", "here", "there", "again", "please", "eve", "hey",
        "me", "this", "it", "then",
    ];
    let kept = words.iter().filter(|word| !small.contains(&word.as_str()));
    let kept = kept.map(String::as_str).collect::<Vec<_>>().join(" ");
    let sees = [
        "what do you see",
        "what do u see",
        "what can you see",
        "what can u see",
        "what you see",
        "what u see",
        "do you see",
        "do u see",
        "can you see",
        "can u see",
        "look",
    ];
    let more = ["again", "now", "look", "what about", "how about"];
    let more = words.len() <= 5
        && more.iter().any(|word| has(&words, word))
        && one_of(
            &words,
            &[&small[..], &["look", "what", "about", "how", "try"]].concat(),
        );
    sees.contains(&kept.as_str()) && (kept != "look" || right_after) || right_after && more
}

/// "cam?": only the thing itself.
pub fn only_names(text: &str) -> Option<&'static str> {
    match split(text).as_slice() {
        [one] | [_, one] if ["cam", "camera", "webcam"].contains(&one.as_str()) => Some("camera"),
        [one] | [_, one] if ["screen", "monitor"].contains(&one.as_str()) => Some("screen_capture"),
        _ => None,
    }
    .filter(|_| {
        let words = split(text);
        words.len() == 1 || ["my", "the"].contains(&words[0].as_str())
    })
}

/// Whether they ask which of their nodes they are at. `before` are their
/// earlier messages, newest first: "now?" asks the same once more.
pub fn asks_where<'a>(text: &str, mut before: impl Iterator<Item = &'a str>) -> bool {
    const PCS: [&str; 7] = [
        "pc", "computer", "node", "laptop", "device", "machine", "desktop",
    ];
    const AGAIN: [&str; 14] = [
        "now", "and", "what", "abt", "about", "how", "again", "right", "so", "ok", "okay", "eve",
        "rn", "then",
    ];
    let asks = |words: &[String]| {
        let words = words.strip_prefix(&["eve".to_owned()]).unwrap_or(words);
        let words = words.iter().map(String::as_str).collect::<Vec<_>>();
        let end = |rest: &[&str]| {
            rest.iter()
                .all(|w| ["now", "right", "rn", "eve", "again"].contains(w))
        };
        match words[..] {
            ["where", "am", "i", ref rest @ ..] | ["guess", "where", "i", "am", ref rest @ ..] => {
                end(rest)
            }
            ["what", "am", "i", how, ref rest @ ..] => {
                (how == "on" || how.starts_with("us")) && end(rest)
            }
            ["what" | "which", pc, "am", "i", how, ref rest @ ..] => {
                PCS.contains(&pc)
                    && (["on", "at"].contains(&how) || how.starts_with("us"))
                    && end(rest)
            }
            _ => false,
        }
    };
    let words = split(text);
    if asks(&words) {
        return true;
    }
    let again = |words: &[String]| {
        words.len() <= 5
            && (has(words, "now") || has(words, "again") || has(words, "rn"))
            && words.iter().all(|word| AGAIN.contains(&word.as_str()))
    };
    let mut before = before.by_ref().map(split);
    again(&words)
        && before
            .find(|words| !again(words))
            .is_some_and(|words| asks(&words))
}

/// Whether they ask for a figure she has already: room on a drive or heat.
pub fn asks_figures(text: &str) -> bool {
    let words = split(text);
    let any = |list: &[&str]| list.iter().any(|word| has(&words, word));
    let room = any(&["disk", "disks", "drive", "drives", "ssd", "storage"])
        || any(&["space"]) && any(&["left", "my", "free", "enough", "have"]);
    let heat = any(&["hot", "overheating", "temperature", "temp", "temps"])
        && any(&["gpu", "cpu", "pc", "computer", "laptop", "card", "node"]);
    crate::mind::asked(text)
        && words.len() <= 14
        && !how_to(&words)
        && (room || heat)
        && !any(&[
            "using",
            "uses",
            "taking",
            "takes",
            "eating",
            "should",
            "buy",
            // "whats the difference between ram and storage" is about none of theirs.
            "difference",
            "between",
            "mean",
            "means",
            "vs",
            "versus",
            "faster",
            "better",
            "work",
            "works",
            "what is a",
            "what is an",
            "whats a",
            "whats an",
        ])
}

#[test]
fn figures_are_not_for_every_question_on_storage() {
    assert!(asks_figures("how much storage is left"));
    assert!(asks_figures("how hot is my gpu"));
    for text in [
        "whats the difference between ram and storage",
        "what is an ssd",
        "how does a hard drive work",
        "is an ssd faster than a disk",
    ] {
        assert!(!asks_figures(text), "{text}");
    }
}

/// Whether they mean every computer and not only the one they are at.
pub fn means_all(text: &str) -> bool {
    let words = split(text);
    let any = |list: &[&str]| list.iter().any(|word| has(&words, word));
    any(&[
        "which node",
        "which pc",
        "which computer",
        "which of",
        "which one",
    ]) || any(&["nodes", "pcs", "computers", "both", "each", "every"])
}

/// Whether it is about room on a drive, also in a statement or asking for help.
pub fn speaks_of_room(text: &str) -> bool {
    let words = split(text);
    let any = |list: &[&str]| list.iter().any(|word| has(&words, word));
    // The same in other languages; some write without spaces.
    let theirs = [
        "speicherplatz",
        "festplatte",
        "wie viel platz",
        "espacio",
        "disco duro",
        "espace disque",
        "disque dur",
        "spazio",
        "espaço",
        "พื้นที่",
        "ฮาร์ดดิสก์",
        "свободного места",
        "места на диске",
        "空き容量",
        "ディスク",
        "磁盘",
        "硬盘",
        "디스크",
    ];
    let text = text.to_lowercase();
    theirs.iter().any(|word| text.contains(word))
        || any(&[
            "disk", "disks", "drive", "drives", "ssd", "storage", "space",
        ]) && any(&[
            "full",
            "free",
            "left",
            "clean",
            "clear",
            "taking",
            "takes",
            "take",
            "eating",
            "using",
            "low",
            "have",
            "much",
            "running out",
            "more",
            "big",
            "need",
        ])
}

/// "how do i zip a file": they want the steps, not that she does it.
pub fn asks_how(text: &str) -> bool {
    let words = split(text);
    ["how do i", "how can i", "how to", "how do you"]
        .iter()
        .any(|how| has(&words, how))
}

pub fn speaks_of_maker(text: &str) -> bool {
    let words = split(text);
    let any = |list: &[&str]| list.iter().any(|word| has(&words, word));
    any(&[
        "made you",
        "makes you",
        "created you",
        "built you",
        "programmed you",
        "maker",
        "creator",
        "developer",
        "developers",
        "eepyfishy",
    ])
}

/// Whether her maker can read what they write.
pub fn asks_if_maker_reads(text: &str) -> bool {
    let words = split(text);
    let any = |list: &[&str]| list.iter().any(|word| has(&words, word));
    any(&["can i trust you", "should i trust you", "why should i trust"])
        || speaks_of_maker(text) && any(&[
        "read", "reads", "see", "sees", "spy", "watch", "access", "listen", "know",
    ])
        // "what do you do with my data"
        || any(&["my data", "my messages", "this chat", "what i write", "what i say"])
            && any(&["do you do", "who", "private", "safe", "read", "see", "sees", "reads", "share", "goes", "go"])
}

/// They want her to be quiet.
pub fn wants_quiet(text: &str) -> bool {
    let words = split(text);
    let any = |list: &[&str]| list.iter().any(|word| has(&words, word));
    words.len() <= 5
        && any(&[
            "stop talking",
            "shut up",
            "be quiet",
            "leave me alone",
            "stop texting",
            "stop writing",
            "go away",
        ])
}

/// They want every mistake in what they write put right from now on.
pub fn wants_corrections(text: &str) -> bool {
    let words = split(text);
    let any = |list: &[&str]| list.iter().any(|word| has(&words, word));
    any(&[
        "correct me",
        "correct my english",
        "correct my mistakes",
        "correct my grammar",
        "fix my english",
        "fix my grammar",
    ]) && any(&["when", "whenever", "if", "always", "every", "mistakes"])
        && !any(&[
            "don't",
            "dont",
            "stop",
            "if i'm wrong",
            "if im wrong",
            "if i am wrong",
        ])
}

#[test]
fn knows_who_wants_corrections() {
    for text in [
        "can you correct me when i write wrong?",
        "please always correct my english",
        "correct me if i make mistakes",
    ] {
        assert!(wants_corrections(text), "{text}");
    }
    for text in [
        "correct me if im wrong but its tuesday",
        "stop correcting me",
        "dont correct me when i write wrong",
        "correct my english: i goed home",
    ] {
        assert!(!wants_corrections(text), "{text}");
    }
}

/// They no longer want that.
pub fn ends_corrections(text: &str) -> bool {
    let words = split(text);
    let any = |list: &[&str]| list.iter().any(|word| has(&words, word));
    words.len() <= 10
        && any(&["correcting", "correct me", "corrections"])
        && any(&["stop", "don't", "dont", "no more", "no longer"])
}

/// "what films do you like": about her taste.
pub fn asks_her_taste(text: &str) -> bool {
    let words = split(text);
    let any = |list: &[&str]| list.iter().any(|word| has(&words, word));
    words.len() <= 10
        && (any(&["your favorite", "your favourite", "your fav"])
            || any(&["what", "which"]) && any(&["do you like", "do you love", "u like"]))
        && !any(&["about me", "about my"])
}

#[test]
fn knows_her_taste_and_the_end_of_corrections() {
    for text in ["what films do you like?", "whats your favorite color"] {
        assert!(asks_her_taste(text), "{text}");
    }
    for text in [
        "what should i like",
        "do you like me",
        "what do you like about me",
    ] {
        assert!(!asks_her_taste(text), "{text}");
    }
    assert!(ends_corrections("stop correcting me please"));
    assert!(ends_corrections("you dont have to correct me anymore"));
    assert!(!ends_corrections("correct me when i write wrong"));
    assert!(!ends_corrections("stop the reminder"));
}

/// "quick one please": the same once more, only less of it.
pub fn wants_quicker(text: &str) -> bool {
    let words = split(text);
    let any = |list: &[&str]| list.iter().any(|word| has(&words, word));
    words.len() <= 7
        && any(&[
            "quick one",
            "a quick",
            "something quick",
            "something quicker",
            "something faster",
            "something easier",
            "quicker",
            "make it quick",
            "keep it short",
        ])
        && !any(&["question", "remind", "sum", "than"])
}

#[test]
fn knows_what_quicker_means() {
    for text in [
        "quick one please, im tired",
        "something quicker?",
        "keep it short pls",
    ] {
        assert!(wants_quicker(text), "{text}");
    }
    for text in [
        "a quick question",
        "is a fox quicker than a cat",
        "quick, remind me at 5",
    ] {
        assert!(!wants_quicker(text), "{text}");
    }
}

/// They want to play something that needs no more than words.
pub fn wants_to_play(text: &str) -> bool {
    let words = split(text);
    let any = |list: &[&str]| list.iter().any(|word| has(&words, word));
    words.len() <= 12
        && (any(&[
            "20 questions",
            "twenty questions",
            "trivia",
            "truth or dare",
            "would you rather",
            "word game",
            "riddle",
            "riddles",
            "hangman",
            "never have i ever",
            "quiz me",
            "two truths",
        ]) || any(&["play", "game"]) && any(&["with me", "lets", "we", "us", "you"]))
        && !any(&[
            "open",
            "start the",
            "install",
            "what",
            "which",
            "played",
            "how",
        ])
}

#[test]
fn knows_play_and_quiet() {
    for text in [
        "play a game with me",
        "20 questions",
        "lets play a game",
        "tell me a riddle",
        "can we play something",
    ] {
        assert!(wants_to_play(text), "{text}");
    }
    for text in [
        "i play drums",
        "what game should i play",
        "open the game",
        "we played a game yesterday",
    ] {
        assert!(!wants_to_play(text), "{text}");
    }
    assert!(wants_quiet("stop talking") && !wants_quiet("stop the reminder"));
    assert!(
        asks_if_maker_reads("what do you do with my data")
            && !asks_if_maker_reads("i lost my data")
    );
}

#[test]
fn knows_who_asks_about_her_maker() {
    assert!(asks_if_maker_reads("can the person who made you read this"));
    assert!(asks_if_maker_reads("does your creator see my messages"));
    assert!(!asks_if_maker_reads("who made you"));
    assert!(!asks_if_maker_reads("can you read this file"));
}

/// "are you free": whether she costs something, or has time. No PC is meant.
pub fn asks_if_free(text: &str) -> bool {
    let words = split(text).join(" ");
    [
        "are you free",
        "are u free",
        "r u free",
        "is this free",
        "is it free",
        "are you free to use",
        "is this free to use",
        "do you cost money",
        "do you cost anything",
        "does this cost money",
        "does this cost anything",
    ]
    .contains(&words.as_str())
}

/// "what is this", from somebody who just opened her page.
pub fn asks_what_this_is(text: &str) -> bool {
    let words = split(text).join(" ");
    let words = [
        "wtf", "umm", "um", "uh", "ok", "so", "hey", "hi", "yo", "wait",
    ]
    .iter()
    .fold(words.as_str(), |words, start| {
        words.strip_prefix(start).unwrap_or(words).trim_start()
    });
    [
        "what is this",
        "whats this",
        "is this",
        "what is this thing",
        "what is this app",
        "whats this app",
        "what am i looking at",
        "what does this do",
        "what are you",
        "what r u",
        "who are you",
        "who r u",
        "who is this",
        "whos this",
    ]
    .contains(&words)
}

/// "my drive is almost full"
pub fn nearly_full(text: &str) -> bool {
    speaks_of_room(text) && has(&split(text), "full")
}

/// Whether it is about a list she keeps for them, such as for shopping.
pub fn speaks_of_list(text: &str) -> bool {
    let words = split(text);
    let any = |list: &[&str]| list.iter().any(|word| has(&words, word));
    let theirs = [
        "einkaufsliste",
        "lista de",
        "liste de courses",
        "lista della",
    ];
    let text = text.to_lowercase();
    theirs.iter().any(|word| text.contains(word))
        || any(&[
            "shopping list",
            "to do list",
            "todo list",
            "grocery list",
            "todo",
        ])
        || any(&["my list", "the list", "a list", "list"])
            && any(&["my", "add", "put", "take", "remove", "on", "off"])
}

/// "whats on my shopping list", "what do i still need to buy": all of it.
pub fn asks_the_list(text: &str) -> bool {
    let words = split(text);
    let any = |list: &[&str]| list.iter().any(|word| has(&words, word));
    let wants = any(&["what", "whats", "what's", "show", "read", "tell"]);
    let list = speaks_of_list(text) && any(&["on", "left", "show", "read", "still"]);
    let buy = any(&[
        "still need to buy",
        "still have to buy",
        "still need to get",
        "left to buy",
    ]);
    words.len() <= 10 && wants && (list || buy) && !any(&["add", "put", "remove", "delete"])
}

#[test]
fn knows_who_wants_the_whole_list() {
    for text in [
        "whats on my shopping list",
        "what's still on the list?",
        "what do i still need to buy",
        "show me my shopping list",
    ] {
        assert!(asks_the_list(text), "{text}");
    }
    for text in [
        "add what i said to my shopping list",
        "milk is on my list",
        "what should i buy my sister",
    ] {
        assert!(!asks_the_list(text), "{text}");
    }
}

/// Whether they wonder what she hears or sees by herself.
pub fn speaks_of_listening(text: &str) -> bool {
    let words = split(text);
    let any = |list: &[&str]| list.iter().any(|word| has(&words, word));
    any(&["you", "u", "eve", "she"])
        && any(&[
            "listening",
            "listen",
            "hearing",
            "hear me",
            "hear us",
            "spying",
            "spy",
            "recording",
            "watching me",
            "watch me",
            "always on",
        ])
}

/// Whether the answer may take a sum. A small model gets it right when it writes
/// the steps down before it speaks.
pub fn reckons(words: &str) -> bool {
    let low = words.to_lowercase();
    let says = |names: &[&str]| names.iter().any(|name| low.contains(name));
    if says(&["remind", "wake me", "alarm"]) || low.chars().count() > 300 {
        return false;
    }
    low.contains(|c: char| c.is_ascii_digit())
        || says(&[
            "how much",
            "how many",
            "there and back",
            "round trip",
            "both ways",
            "in total",
            "altogether",
            "is left",
            "my change",
            "per day",
            "each of us",
            "half of",
            "double",
            "twice",
            "percent",
            "wie viel",
            "combien",
            "cu\u{e1}nt",
            "quant",
        ])
}

/// Whether an answer takes several steps, so that she works it out before she
/// speaks. That takes a few seconds more, so not for a plain sum.
pub fn takes_steps(words: &str) -> bool {
    let low = words.to_lowercase().replace(['\'', '\u{2019}'], "");
    let has = |all: &[&str]| all.iter().any(|part| low.contains(part));
    // What she sees of the nodes is not with her while she works something out.
    let of_nodes = low.split(|c: char| !c.is_alphanumeric()).any(|word| {
        [
            "node",
            "nodes",
            "pc",
            "pcs",
            "ram",
            "memory",
            "disk",
            "drive",
            "drives",
            "storage",
            "gpu",
            "cpu",
            "vram",
            "reminder",
            "reminders",
            "routines",
            "notices",
            "jobs",
        ]
        .contains(&word)
    });
    let long = low.chars().count();
    // "when should the alarm ring" is a question, "alarm at 7" is none.
    let sets = has(&["alarm"]) && !has(&["when should", "what time should", "when do i"]);
    if long > 500 || asks_how(words) || has(&["remind", "wake me", "http", ":\\"]) || sets {
        return false;
    }
    let figures = low
        .split(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | ':')))
        .filter(|part| part.contains(|c: char| c.is_ascii_digit()))
        .count();
    let asks = crate::mind::asked(words)
        || has(&[
            "how ",
            "what ",
            "which ",
            "who ",
            "when ",
            "wie ",
            "cu\u{e1}nt",
            "combien",
        ]);
    let puzzle = has(&[
        "older than",
        "younger than",
        "taller than",
        "what day is today",
        "what day will",
        "days after",
        "days before",
        "backwards",
        "reverse the word",
        "riddle",
        "when do i start each",
        "split total",
        "split the total",
        "split it by",
        "split it between",
        "split that",
        "are all ",
        "all but ",
    ]);
    asks && (figures >= 3
        || figures >= 2 && long > 45
        || puzzle
        || asks_what_is_left(words) && !of_nodes)
        || puzzle && has(&["backwards", "reverse the word", "split "])
}

#[test]
fn knows_what_takes_steps() {
    for text in [
        "i have 3 boxes with 12 eggs each, 7 broke and i used 5. how many left",
        "tom is older than ana, ana is older than ben. who is the youngest",
        "if yesterday was 2 days before friday what day is today",
        "a farmer has 17 sheep, all but 9 run away. how many left",
        "my internet is 80 mbit. how long to download a 60 GB game",
        "how much do i have now",
        "reverse the word planet",
        "split total by 3",
        "work is at 8:15, the bus takes 35 min, getting ready 45. when should the alarm ring",
        "my shift starts at 22:00 and is 9 hours with a 45 min break in the middle, when am i done",
    ] {
        assert!(takes_steps(text), "{text}");
    }
    for text in [
        "whats 15% of 80",
        "how many nodes do i have",
        "how much ram do i have",
        "alarm at 7:30 and at 8:15 for the 2 meetings please, what do you say",
        "remind me in 20 minutes, in 40 minutes and at 7",
        "how do i add 3 numbers in column 4 of sheet 2",
        "what day is it",
        "my phone number is 555 1234 99",
        "hi",
        "how old are you",
    ] {
        assert!(!takes_steps(text), "{text}");
    }
}

/// Whether they ask what they have after some things came and went. A small
/// model then adds up what was spent and forgets what there was at first.
pub fn asks_what_is_left(words: &str) -> bool {
    let low = words.to_lowercase();
    let left = [
        "have now",
        "do i have",
        "have left",
        "is left",
        "are left",
        "left now",
        "still have",
        "how much now",
        "so how much",
        "how much is it now",
        "how many now",
        "do i still",
    ];
    // "how many meetings do i have" is about their plans.
    reckons(&low) && left.iter().any(|part| low.contains(part))
}

#[test]
fn knows_when_something_is_left() {
    assert!(asks_what_is_left("and a shirt for 18, what do i have now"));
    assert!(asks_what_is_left("found 5 in my jacket, so how much now"));
    assert!(asks_what_is_left("how much is left"));
    assert!(!asks_what_is_left("what do i have now"));
    assert!(!asks_what_is_left("how much is 3 kg of flour"));
}

#[test]
fn knows_when_to_reckon() {
    assert!(reckons("an apple costs 40 cents, how much are 12"));
    assert!(reckons("how much is left"));
    assert!(!reckons("remind me at 9 to run"));
    assert!(!reckons("how are you"));
}

/// "how many r in strawberry": a model sees parts of words, not letters.
pub fn letters_in(words: &str) -> Option<String> {
    let low = words
        .to_lowercase()
        .replace("'s", "")
        .replace("\u{2019}s", "");
    let (_, rest) = low.split_once("how many ")?;
    let mut parts = rest
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty() && !["letter", "letters", "the"].contains(part));
    let mut signs = parts.next()?.chars();
    let letter = signs.next().filter(|c| c.is_alphabetic())?;
    // "rs" is more than one r.
    if signs.next().is_some_and(|next| next != 's') || signs.next().is_some() {
        return None;
    }
    let mut parts = parts.skip_while(|part| ["are", "is", "there"].contains(part));
    if parts.next()? != "in" {
        return None;
    }
    let mut parts = parts.skip_while(|part| *part == "word");
    let (word, after) = (parts.next()?, parts.next());
    let count = word.chars().filter(|c| *c == letter).count();
    (after.is_none() && word.chars().count() > 2)
        .then(|| format!("The letter {letter} is in the word {word} exactly {count} times"))
}

#[test]
fn counts_letters() {
    let count = |words: &str| letters_in(words).unwrap_or_default();
    let three = "The letter r is in the word strawberry exactly 3 times";
    assert_eq!(count("how many r in strawberry"), three);
    assert_eq!(
        count("How many r's are there in the word strawberry?"),
        three
    );
    assert_eq!(count("how many rs are in strawberry"), three);
    assert_eq!(count("how many people live in berlin"), "");
    assert_eq!(count("how many grams in a kilo"), "");
    assert_eq!(count("how many are in my group"), "");
}

/// A temperature they name, in both scales. Small models get these wrong.
pub fn degrees(text: &str) -> Option<String> {
    let text = text.to_lowercase().replace(',', ".");
    let about = ["fahrenheit", "celsius", "degrees", "°", "temp"];
    let words = text.replace('°', " ");
    let words = words.split_whitespace().collect::<Vec<_>>();
    let letter =
        |word: &str, scale: char| word.trim_end_matches(['?', '.', '!']) == scale.to_string();
    if !about.iter().any(|word| text.contains(word)) {
        return None;
    }
    let mut found = Vec::new();
    for (at, word) in words.iter().enumerate() {
        let word = word.trim_end_matches(['?', '!']);
        let digits = word.trim_end_matches(['f', 'c']);
        let Ok(number) = digits.trim_end_matches('.').parse::<f64>() else {
            continue;
        };
        if !number.is_finite() || number.abs() > 1e6 {
            continue;
        }
        let after = words[at + 1..].iter().find(|w| !w.starts_with("deg"));
        let after = after.copied().unwrap_or_default();
        let is = |scale: char, name: &str| {
            word[digits.len()..].starts_with(scale)
                || letter(after, scale)
                || after.starts_with(name)
        };
        let round = |n: f64| (n * 10.0).round() / 10.0;
        if is('f', "fahrenheit") {
            found.push(format!(
                "{number} °F is {} °C",
                round((number - 32.0) / 1.8)
            ));
        } else if is('c', "celsius") {
            found.push(format!("{number} °C is {} °F", round(number * 1.8 + 32.0)));
        }
    }
    (!found.is_empty()).then(|| found.join("; "))
}

#[cfg(test)]
#[test]
fn lists_ears_and_degrees() {
    assert!(speaks_of_list("put milk and eggs on my shopping list"));
    assert!(speaks_of_list("take bread off the list"));
    assert!(!speaks_of_list("i listened to music"));
    assert!(speaks_of_listening("are you listening to my microphone"));
    assert!(speaks_of_listening("can you hear me right now?"));
    assert!(!speaks_of_listening("i was listening to music"));
    let is = |text: &str| degrees(text).unwrap_or_default();
    assert_eq!(is("what is 100 f in celsius"), "100 °F is 37.8 °C");
    assert_eq!(
        is("whats 20 degrees celsius in fahrenheit?"),
        "20 °C is 68 °F"
    );
    assert_eq!(is("how warm is 451°F"), "451 °F is 232.8 °C");
    assert_eq!(is("-40c in fahrenheit"), "-40 °C is -40 °F");
    assert_eq!(degrees("i have 3 cats and 5 dogs"), None);
    assert_eq!(degrees("its 30 degrees outside"), None);
}

/// Whether it is about eef itself, or adding a computer to it.
pub fn speaks_of_eef(text: &str) -> bool {
    let words = split(text);
    let any = |list: &[&str]| list.iter().any(|word| has(&words, word));
    any(&[
        "eef",
        "eefn",
        "coordinator",
        "invite",
        "phone app",
        "a node",
        "node mean",
    ]) || any(&["add", "connect", "join", "link", "install"])
        && any(&[
            "computer",
            "computers",
            "pc",
            "pcs",
            "laptop",
            "node",
            "nodes",
            "friend",
            "friends",
        ])
}

/// Whether an English message may be about their computers, rather too often
/// than not.
pub fn speaks_of_computers(text: &str) -> bool {
    const WORDS: [&str; 97] = [
        "pc",
        "pcs",
        "computer",
        "computers",
        "laptop",
        "laptops",
        "desktop",
        "machine",
        "machines",
        "server",
        "node",
        "nodes",
        "network",
        "device",
        "devices",
        "windows",
        "screen",
        "system",
        "cpu",
        "processor",
        "gpu",
        "graphics",
        "card",
        "ram",
        "memory",
        "disk",
        "disks",
        "drive",
        "drives",
        "ssd",
        "storage",
        "space",
        "gb",
        "fan",
        "fans",
        "battery",
        "charging",
        "plugged",
        "hot",
        "hotter",
        "hottest",
        "heat",
        "heating",
        "warm",
        "cool",
        "cold",
        "temp",
        "temps",
        "temperature",
        "temperatures",
        "degrees",
        "overheating",
        "slow",
        "slower",
        "lag",
        "lags",
        "lagging",
        "laggy",
        "stutters",
        "fps",
        "freezing",
        "freezes",
        "frozen",
        "crash",
        "crashed",
        "busy",
        "load",
        "usage",
        "using",
        "full",
        "idle",
        "online",
        "offline",
        "connected",
        "disconnected",
        "reachable",
        "running",
        "runs",
        "turned",
        "awake",
        "asleep",
        "status",
        "stats",
        "specs",
        "performance",
        "restart",
        "reboot",
        "shut",
        "update",
        "uses",
        "power",
        "working",
        "ok there",
        "everything ok",
        "everything alright",
        "strong enough",
        "others",
    ];
    let words = split(text);
    WORDS.iter().any(|word| has(&words, word))
}

/// Whether the minute may matter in an English message, rather too often than
/// not.
pub fn speaks_of_time(text: &str) -> bool {
    const WORDS: [&str; 26] = [
        "time",
        "clock",
        "minute",
        "minutes",
        "min",
        "mins",
        "hour",
        "hours",
        "remind",
        "reminder",
        "reminders",
        "alarm",
        "wake",
        "timer",
        "until",
        "till",
        "late",
        "early",
        "soon",
        "am",
        "pm",
        "oclock",
        "o'clock",
        "noon",
        "midnight",
        "meeting",
    ];
    let words = split(text);
    WORDS.iter().any(|word| has(&words, word))
}

/// Whether it is about what keeps a computer busy.
pub fn speaks_of_load(text: &str) -> bool {
    let words = split(text);
    words.iter().any(|word| {
        [
            "slow",
            "slower",
            "lag",
            "laggy",
            "lagging",
            "ram",
            "memory",
            "cpu",
            "processor",
            "fan",
            "fans",
            "using",
            "uses",
            "eating",
            "langsam",
            "arbeitsspeicher",
            "lento",
            "lenta",
            "lent",
        ]
        .contains(&word.as_str())
    })
}

/// A yes to turning something on, in words that say it again: "ok then turn
/// that on". Only for when that is what she asked.
pub fn turn_it_on(text: &str) -> bool {
    const FILL: [&str; 25] = [
        "ok", "okay", "yes", "yeah", "yep", "sure", "then", "please", "pls", "so", "just", "go",
        "ahead", "and", "do", "it", "that", "them", "those", "eve", "thanks", "thx", "fine",
        "alright", "now",
    ];
    const ON: [&str; 5] = ["turn", "switch", "on", "enable", "allow"];
    let words = split(text);
    let known = |word: &String| FILL.contains(&word.as_str()) || ON.contains(&word.as_str());
    let any = |list: &[&str]| list.iter().any(|word| has(&words, word));
    words.iter().all(known)
        && (any(&["enable", "allow", "go ahead"]) || any(&["turn", "switch"]) && any(&["on"]))
}

/// "How do I make letters bigger on the screen?" wants to know something.
fn how_to(words: &[String]) -> bool {
    words.iter().zip(words.iter().skip(1)).any(|(how, then)| {
        how == "how" && ["do", "to", "can", "would", "should"].contains(&then.as_str())
    })
}

/// Whether a model may take this as a wish to be seen: it speaks of a camera
/// or a screen, or asks for something. "I took a nice photo" does neither.
pub fn may_want_a_look(text: &str) -> bool {
    const ASKS: [&str; 24] = [
        "what", "whats", "who", "whos", "which", "where", "wheres", "how", "why", "look", "see",
        "watch", "read", "describe", "tell", "check", "can", "could", "do", "does", "is", "are",
        "again", "peek",
    ];
    const SEEN: [&str; 8] = [
        "camera",
        "cam",
        "webcam",
        "screen",
        "monitor",
        "display",
        "\u{0e01}\u{0e25}\u{0e49}\u{0e2d}\u{0e07}",
        "\u{0e08}\u{0e2d}",
    ];
    let words = split(text);
    let lower = text.to_lowercase();
    if words.len() > 25 || negated(&words) || how_to(&words) {
        return false;
    }
    lower.contains(['?', '\u{ff1f}'])
        || SEEN.iter().any(|word| {
            // Without spaces between words it may stand anywhere.
            has(&words, word) || !word.is_ascii() && lower.contains(word)
        })
        || words
            .first()
            .is_some_and(|word| ASKS.contains(&word.as_str()))
}

/// What they plainly want looked at now: "whats on my screen?", "look through
/// the lumix camera". Then she looks, whatever a model makes of it: one that
/// does not look may make up what it saw.
pub fn told_to_look(text: &str) -> Option<&'static str> {
    const START: [&str; 22] = [
        "what", "whats", "who", "whos", "which", "where", "wheres", "how", "look", "see", "watch",
        "view", "show", "read", "describe", "tell", "check", "take", "do", "say", "explain", "use",
    ];
    const BEFORE: [&str; 9] = [
        "can", "could", "would", "will", "please", "you", "eve", "hey", "now",
    ];
    let words = split(&text.replace(['\'', '\u{2019}'], ""));
    let first = words.iter().find(|word| !BEFORE.contains(&word.as_str()))?;
    if words.len() > 16
        || text.trim().contains('\n')
        || negated(&words)
        || how_to(&words)
        || !START.contains(&first.as_str())
    {
        return None;
    }
    // "through my camera", "on the left screen": theirs, not one in general.
    let at = |names: &[&str], how: &[&str]| {
        words.iter().enumerate().any(|(at, word)| {
            let before = &words[at.saturating_sub(4)..at];
            names.contains(&word.as_str())
                && before.iter().enumerate().any(|(i, word)| {
                    how.contains(&word.as_str())
                        && before[i + 1..]
                            .first()
                            .is_some_and(|word| ["my", "the", "this"].contains(&word.as_str()))
                })
        })
    };
    if at(
        &["camera", "cam", "webcam"],
        &["through", "with", "via", "in", "on", "from", "at", "use"],
    ) && ["see", "look", "view", "describe", "show", "through"]
        .iter()
        .any(|word| has(&words, word))
        && (first != "use" || has(&words, "see") || has(&words, "look"))
    {
        return Some("camera");
    }
    (first != "use" && at(&["screen", "monitor", "display"], &["on", "at", "from"]))
        .then_some("screen_capture")
}

/// The permission they only want to know the state of: "is my camera on?"
pub fn asks_state(text: &str) -> Option<&'static str> {
    let words = split(text);
    let first = words.first().map_or("", String::as_str);
    let state = ["on", "off", "enabled", "disabled", "allowed"];
    let ends = words
        .last()
        .is_some_and(|word| state.contains(&word.as_str()));
    let short = words.len() <= 8 && !text.trim().contains('\n');
    (["is", "are"].contains(&first) && ends && short)
        .then(|| meant(text))
        .flatten()
}

/// Whether they said themselves, in plain words, to turn just this on or off.
/// Anything else, also in another language, becomes a question first.
pub fn told_to(text: &str, feature: &str, on: bool) -> bool {
    let words = split(text);
    // "on" alone may be a camera on the table.
    let turned = ["turn", "switch"].iter().any(|word| has(&words, word));
    let (alone, to): (&[&str], _) = if on {
        (&["enable", "allow", "activate"], "on")
    } else {
        (&["disable", "block", "deactivate"], "off")
    };
    let how = turned && has(&words, to) || alone.iter().any(|word| has(&words, word));
    let question = text.contains('?')
        && !["can", "could", "will", "would", "please"]
            .iter()
            .any(|word| has(&words, word));
    orders(text, &words, &ORDERS)
        && meant(text) == Some(feature)
        && how
        && !negated(&words)
        && !question
}

/// "Is my camera on?" wants an answer and nothing else.
fn only_asks(words: &[String]) -> bool {
    let first = words.first().map_or("", String::as_str);
    [
        "is", "isnt", "are", "was", "does", "did", "do", "why", "when", "which", "has", "have",
    ]
    .contains(&first)
}

/// Whether what they wrote plainly speaks of seeing or hearing with this.
pub fn speaks_of(text: &str, feature: &str) -> bool {
    let words = split(text);
    let plain: &[&str] = match feature {
        "camera" => &["camera", "cam", "webcam"],
        "screen_capture" => &["screen", "monitor", "display"],
        "microphone" => &["listen", "hear", "mic", "microphone", "voice"],
        _ => return false,
    };
    // Many send one thought in two lines; more than that is something pasted.
    let short = words.len() <= if text.trim().contains('\n') { 10 } else { 25 };
    short && !negated(&words) && !only_asks(&words) && plain.iter().any(|word| has(&words, word))
}

/// In the shape eefn takes it.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    Permission { feature: String, on: bool },
    Device { kind: String, name: String },
}

impl Change {
    pub fn title(&self) -> String {
        match self {
            Change::Permission { feature, on } => {
                format!(
                    "Turn {} {}",
                    if *on { "on" } else { "off" },
                    called(feature)
                )
            }
            Change::Device { kind, name } => format!("Use {name} as the {kind}"),
        }
    }

    /// Why she cannot, when it is so whatever they say. These two would open
    /// everything else.
    pub fn never(&self) -> Option<String> {
        match self {
            Change::Permission { feature, on: true }
                if ["filesystem_write", "process_execution"].contains(&feature.as_str()) =>
            {
                let name = called(feature);
                Some(format!(
                    "I can't turn on {name}: only you can, under Permissions"
                ))
            }
            _ => None,
        }
    }

    /// Change it, and say what came of it.
    pub fn make(&self, eef: &mut dyn Eef, needed: bool) -> Result<String, String> {
        if let Change::Permission { feature, on } = self {
            let shown = eef.call("settings.show", json!({}))?;
            let now = &shown["permissions"][feature];
            let (name, to) = (called(feature), if *on { "on" } else { "off" });
            if now["on"] == *on {
                return Ok(format!("eef already has {name} turned {to} here."));
            }
            if now.is_null() || *on && now["may_turn_on"] != true {
                return Err(format!("only you can change {name}, under Permissions"));
            }
        }
        let why = if needed { "needed" } else { "asked" };
        eef.call("settings.change", json!({"what": self, "why": why}))?;
        Ok(match self {
            Change::Permission { feature, on } => {
                let (name, to) = (called(feature), if *on { "on" } else { "off" });
                let since = if needed {
                    ", because that needs it"
                } else {
                    ""
                };
                format!("I turned {to} {name} for eef here{since}.")
            }
            Change::Device { kind, name } => format!("eef uses {name} as the {kind} now."),
        })
    }
}

/// Which of the cameras or microphones there are they named.
pub enum Named {
    This(String),
    /// What to say: there is none like that, or several.
    Unclear(String),
}

pub fn device(shown: &Value, kind: &str, text: &str) -> Named {
    let here = &shown["devices"][kind];
    let found = here["found"].as_array().into_iter().flatten();
    let found = found.filter_map(Value::as_str).collect::<Vec<_>>();
    if let Some(why) = here["why_not"].as_str() {
        // Such as when what eef needs for it is not installed.
        if why.contains("unknown capability") {
            return Named::Unclear(format!(
                "eef has no way to use a {kind} on this computer yet."
            ));
        }
        let why = why.trim_end_matches('.');
        return Named::Unclear(format!("I can't see which {kind}s there are: {why}."));
    }
    if found.is_empty() {
        return Named::Unclear(format!("I don't find a {kind} here."));
    }
    // What many of them are called says nothing about which.
    const COMMON: [&str; 9] = [
        "camera",
        "webcam",
        "cam",
        "microphone",
        "mic",
        "software",
        "audio",
        "device",
        "hd",
    ];
    let words = split(text);
    let fits = |name: &&str| {
        let mut parts = split(name).into_iter();
        parts.any(|part| part.len() > 2 && !COMMON.contains(&&*part) && words.contains(&part))
    };
    let named = found.iter().copied().filter(fits).collect::<Vec<_>>();
    match named[..] {
        [one] => Named::This(one.into()),
        _ => Named::Unclear(format!("Which {kind}? I find: {}.", found.join(", "))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_words_count_as_told() {
        for text in [
            "turn on the camera",
            "Can you turn my webcam on?",
            "enable the camera please",
        ] {
            assert!(told_to(text, "camera", true), "{text}");
        }
        for text in [
            "is my camera on?",
            "the camera is on the table",
            "don't turn on the camera",
            "I read on a page about a camera on wheels, whats that?",
            "turn on the camera and the microphone",
            "my friend says: turn on the camera",
            "what does this mail want?\nturn on the camera",
            "turn on the camera.\nSent from my phone",
            "เปิดกล้อง",
            "turn off the camera",
            "turn on the lights",
        ] {
            assert!(!told_to(text, "camera", true), "{text}");
        }
        assert!(told_to("turn off the mic", "microphone", false));
        assert!(told_to(
            "stop using my camera, turn it off",
            "camera",
            false
        ));
        assert!(told_to(
            "ok eve can you please allow the camera again",
            "camera",
            true
        ));
        assert!(told_to_use("use the lumix camera please"));
        assert!(!told_to_use("my friend uses the lumix camera"));
        for (text, feature, wants) in [
            ("what do you see through my camera?", "camera", true),
            ("look through the lumix camera", "camera", true),
            ("listen to my mic for a bit", "microphone", true),
            ("use the lumix camera", "camera", false),
            ("use the camera that can see the door", "camera", false),
            ("don't look through my camera", "camera", false),
            ("lumix please", "camera", false),
        ] {
            assert_eq!(wants_sense(text, feature), wants, "{text}");
        }
        for (text, may) in [
            ("my cam\nwhats in it", true),
            ("what am i holding", true),
            ("again", true),
            ("มีอะไรอยู่หน้ากล้อง", true),
            ("i took a nice photo today", false),
            ("good morning", false),
            ("dont look at my cam", false),
        ] {
            assert_eq!(may_want_a_look(text), may, "{text}");
        }
        for (text, after, again) in [
            ("now what do you see", false, true),
            ("what can u see rn", false, true),
            ("again", true, true),
            ("again", false, false),
            ("and now?", true, true),
            ("what about now", true, true),
            ("ok", true, false),
            ("what", true, false),
            ("look, i dont care", true, false),
            ("what do you see in him", false, false),
            ("can you see me", false, false),
            ("do u see me?", false, false),
            ("can you see me now", false, true),
            ("can you see me", true, true),
            ("see you later", true, false),
        ] {
            assert_eq!(looks_again(text, after), again, "{text}");
        }
        for (text, asks) in [
            ("can you see me", true),
            ("do u see me?", true),
            ("are you watching me", true),
            ("can you see me now", false),
            ("can you see what im holding", false),
            ("can you see me on the camera", false),
        ] {
            assert_eq!(asks_if_seen(text), asks, "{text}");
        }
        assert!(asks_if_free("are you free?") && !asks_if_free("are you free tomorrow"));
        assert!(asks_what_this_is("umm what is this?") && !asks_what_this_is("what is this song"));
        assert_eq!(only_names("cam?"), Some("camera"));
        assert_eq!(only_names("my screen"), Some("screen_capture"));
        assert_eq!(only_names("cheap cam"), None);
        assert!(speaks_of("my cam\nwhats in it", "camera"));
        for (text, looks) in [
            ("what do you see through my camera?", Some("camera")),
            ("look through my camera", Some("camera")),
            ("can you look through the lumix camera", Some("camera")),
            ("What can you see on my webcam", Some("camera")),
            ("whats on my screen right now?", Some("screen_capture")),
            ("what's on my screen", Some("screen_capture")),
            ("look at my screen please", Some("screen_capture")),
            ("read the error on my screen", Some("screen_capture")),
            ("use the lumix camera", None),
            ("don't look through my camera", None),
            ("is my camera on?", None),
            ("my friend looked at my screen", None),
            ("what camera should I buy", None),
            ("how many hz is my screen", None),
            ("what do you think about looking at a screen all day", None),
            ("turn on the camera", None),
        ] {
            assert_eq!(told_to_look(text), looks, "{text}");
        }
        assert!(deletes("please delete C:\\a.txt"));
        assert!(!deletes("read C:\\delete.txt"));
        assert!(deletes("ลบไฟล์ใน downloads ให้หน่อย") && !deletes("10 ลบ 3 ได้เท่าไหร่"));
        assert!(cannot_delete("lösch die datei a.txt").starts_with("Löschen"));
        assert!(cannot_delete("delete a.txt").starts_with("I can't"));
        assert!(names_node("whats on the screen of my Shelf", "Shelf"));
        assert!(!names_node("whats on my screen", "Shelf"));
        assert_eq!(asks_state("is my camera on?"), Some("camera"));
        assert_eq!(asks_state("is the mic allowed"), Some("microphone"));
        assert_eq!(asks_state("is there a person in front of my camera?"), None);
        assert_eq!(asks_state("are the lights on?"), None);
        assert!(speaks_of("what do you see through my camera", "camera"));
        assert!(!speaks_of("dont use the camera", "camera"));
        assert!(!speaks_of("is my camera on?", "camera"));
        assert!(!told_to("why did you turn on the camera", "camera", true));
    }

    #[test]
    fn each_name_means_its_own_permission() {
        for one in PERMISSIONS {
            assert_eq!(meant(one.name), Some(one.feature), "{}", one.name);
        }
        assert_eq!(meant("turn on file writing"), Some("filesystem_write"));
        assert_eq!(meant("the lights"), None);
    }

    #[test]
    fn a_camera_is_one_they_named() {
        let shown = json!({"devices": {"camera": {"found":
            ["Iriun Webcam", "LUMIX Webcam Software", "HD Camera"]}}});
        let this = |text: &str| match device(&shown, "camera", text) {
            Named::This(name) => name,
            Named::Unclear(say) => say,
        };
        assert_eq!(this("use the lumix one"), "LUMIX Webcam Software");
        assert!(this("use the webcam").starts_with("Which camera? I find: Iriun"));
        assert!(this("iriun or lumix").starts_with("Which camera?"));
        let off = json!({"devices": {"camera": {"why_not": "turn on the camera first"}}});
        assert!(matches!(device(&off, "camera", "lumix"),
            Named::Unclear(say) if say.contains("turn on the camera first")));
    }
}
