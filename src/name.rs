//! What somebody calls her. Each person has their own name for her; to
//! everyone else, and in groups, she stays eve.

/// What she is called when nobody gave her another name.
pub const EVE: &str = "eve";

/// The longest name, in letters.
const LONG: usize = 24;

/// How people give her a name. The name comes right after.
const GIVES: [&str; 56] = [
    "can we call you ",
    "could we call you ",
    "may we call you ",
    "we'll call you ",
    "we will call you ",
    "we call you ",
    "we want to call you ",
    "lets call you ",
    "let's call you ",
    "can i call you ",
    "could i call you ",
    "may i call you ",
    "i'll call you ",
    "ill call you ",
    "i will call you ",
    "i want to call you ",
    "i wanna call you ",
    "i'd like to call you ",
    "id like to call you ",
    "let me call you ",
    "gonna call you ",
    "going to call you ",
    "i call you ",
    "call yourself ",
    "rename yourself to ",
    "rename yourself ",
    "change your name to ",
    "your new name is ",
    "your name is ",
    "ur name is ",
    "your name will be ",
    "you are called ",
    "you're called ",
    "you are now called ",
    "ich nenne dich ",
    "ich nenn dich ",
    "du hei\u{df}t ",
    "dein name ist ",
    "dein neuer name ist ",
    "nenn dich ",
    "je t'appelle ",
    "je vais t'appeler ",
    "tu t'appelles ",
    "ton nom est ",
    "te llamar\u{e9} ",
    "quiero llamarte ",
    "voy a llamarte ",
    "te llamas ",
    "tu nombre es ",
    "ti chiamer\u{f2} ",
    "il tuo nome \u{e8} ",
    "vou te chamar de ",
    "seu nome \u{e9} ",
    "тебя зовут ",
    "буду звать тебя ",
    "твоё имя ",
];

/// The same where words are written without spaces.
const JOINED: [&str; 8] = [
    "เรียกเธอว่า",
    "เธอชื่อ",
    "ตั้งชื่อเธอว่า",
    "เรียกคุณว่า",
    "あなたの名前は",
    "君の名前は",
    "你的名字是",
    "叫你",
];

/// What may stand before it in the same sentence. "He said your name is Max"
/// gives her no name.
const BEFORE: [&str; 58] = [
    "ok",
    "okay",
    "hey",
    "hi",
    "hello",
    "eve",
    "so",
    "well",
    "from",
    "now",
    "on",
    "actually",
    "no",
    "nah",
    "please",
    "pls",
    "and",
    "then",
    "yes",
    "yeah",
    "i",
    "i'm",
    "im",
    "am",
    "think",
    "just",
    "lets",
    "let's",
    "lol",
    "btw",
    "can",
    "you",
    "u",
    "could",
    "want",
    "to",
    "alright",
    "maybe",
    "hmm",
    "but",
    "ab",
    "jetzt",
    "sofort",
    "bitte",
    "heute",
    "maintenant",
    "partir",
    "de",
    "\u{e0}",
    "desde",
    "ahora",
    "a",
    "wait",
    "oh",
    "теперь",
    "я",
    "also",
    "eva",
];

/// What is no name, though it stands where one would.
const NONE: [&str; 63] = [
    "a",
    "an",
    "the",
    "it",
    "that",
    "this",
    "what",
    "whatever",
    "later",
    "back",
    "maybe",
    "when",
    "if",
    "tomorrow",
    "tonight",
    "again",
    "not",
    "my",
    "your",
    "so",
    "too",
    "very",
    "really",
    "in",
    "on",
    "at",
    "by",
    "as",
    "or",
    "something",
    "someone",
    "names",
    "stupid",
    "weird",
    "nice",
    "cute",
    "cool",
    "pretty",
    "funny",
    "ugly",
    "boring",
    "good",
    "bad",
    "great",
    "beautiful",
    "lovely",
    "short",
    "long",
    "wrong",
    "wie",
    "was",
    "nicht",
    "comment",
    "pas",
    "como",
    "c\u{f3}mo",
    "come",
    "как",
    "never",
    "hard",
    "easy",
    "similar",
    "like",
];

/// What ends the name in the same sentence.
const AFTER: [&str; 32] = [
    "now",
    "from",
    "ok",
    "okay",
    "instead",
    "please",
    "pls",
    "plz",
    "again",
    "and",
    "but",
    "then",
    "lol",
    "if",
    "because",
    "since",
    "for",
    "right",
    "alright",
    "jetzt",
    "ab",
    "bitte",
    "und",
    "maintenant",
    "et",
    "ahora",
    "y",
    "por",
    "is",
    "thanks",
    "btw",
    "eh",
];

/// Politeness that hangs on to a name where there are no spaces.
const ENDS: [&str; 14] = [
    "นะคะ",
    "นะครับ",
    "ค่ะ",
    "คะ",
    "ครับ",
    "นะ",
    "ละกัน",
    "です",
    "だよ",
    "だ",
    "ね",
    "よ",
    "吧",
    "了",
];

/// The name they give her in this message.
pub fn given(text: &str) -> Option<String> {
    // Same length as the text itself, so places fit both.
    let low = text.to_ascii_lowercase().replace('\u{2019}', "\u{2019}");
    for words in JOINED {
        if let Some(at) = low.find(words) {
            let rest = &text[at + words.len()..];
            let mut name = rest
                .split([' ', '.', '!', ',', '\u{3002}', '\u{ff01}', '\n'])
                .find(|part| !part.is_empty())?;
            while let Some(less) = ENDS.iter().find_map(|end| name.strip_suffix(end)) {
                name = less;
            }
            let asks = ["อะไร", "何", "なに", "なん", "什么", "?", "\u{ff1f}"];
            return (!asks.iter().any(|ask| name.contains(ask))).then(|| fits(name))?;
        }
    }
    let low = low.replace("  ", " ");
    let text = text.replace("  ", " ");
    let plain = low.replace('\u{2019}', "'");
    if plain.len() != text.len() && low.contains('\u{2019}') {
        // A typographic mark is longer than a plain one.
        return given(&text.replace('\u{2019}', "'"));
    }
    let (at, long) = GIVES
        .iter()
        .filter_map(|words| Some((low.find(words)?, words.len())))
        .min_by_key(|(at, long)| (*at, usize::MAX - long))?;
    let before = low[..at].rsplit(['.', '!', '?', '\n']).next()?;
    let mut before = before
        .split([' ', ',', ':'])
        .filter(|word| !word.is_empty());
    if !before.all(|word| BEFORE.contains(&word)) {
        return None;
    }
    // "i'll call you Max, ok?" gives one, "your name is max?" asks.
    let ends = text[at + long..].find(['.', ',', '!', '?', '\n', '(', ':', ';']);
    let asks = ends.is_some_and(|end| text[at + long + end..].starts_with('?'));
    let may = [
        "can i", "could i", "may i", "can we", "could we", "may we", "want to", "wanna",
    ]
    .iter()
    .any(|may| low[at..].starts_with(may));
    if asks && !may {
        return None;
    }
    let rest = text[at + long..]
        .split(['.', ',', '!', '?', '\n', '(', ':', ';'])
        .next()?;
    let words = rest.split_whitespace().skip_while(|word| {
        // "your name is now Max", "ich nenne dich ab jetzt Fritz"
        [
            "now",
            "ab",
            "jetzt",
            "sofort",
            "maintenant",
            "ahora",
            "just",
        ]
        .contains(&word.to_lowercase().as_str())
    });
    let words = words.take_while(|word| !AFTER.contains(&word.to_lowercase().as_str()));
    let words = words.collect::<Vec<_>>();
    (1..=2)
        .contains(&words.len())
        .then(|| fits(&words.join(" ")))?
}

/// A name as she writes it, if it can be one.
pub fn fits(name: &str) -> Option<String> {
    let name = name
        .trim()
        .trim_matches(['"', '\'', '\u{201c}', '\u{201d}', '*', '.', '!']);
    let first = name.split_whitespace().next()?.to_lowercase();
    let good =
        |c: char| c.is_alphanumeric() || " -'".contains(c) || !c.is_ascii() && !c.is_control();
    if name.chars().count() > LONG || !name.chars().all(good) || NONE.contains(&first.as_str()) {
        return None;
    }
    if name.eq_ignore_ascii_case(EVE) {
        return Some(EVE.into());
    }
    let mut letters = name.chars();
    let start = letters.next()?;
    Some(start.to_uppercase().chain(letters).collect())
}

/// Their message without her name before or after it: "nova, open spotify".
pub fn without<'a>(text: &'a str, her: Option<&str>) -> &'a str {
    let Some(her) = her else {
        return text;
    };
    let mark = |c: char| c.is_whitespace() || ",.!?:;".contains(c);
    let same =
        |part: Option<&str>| part.is_some_and(|part| part.to_lowercase() == her.to_lowercase());
    let mut text = text.trim();
    if same(text.get(..her.len())) && text[her.len()..].starts_with(mark) {
        text = text[her.len()..].trim_start_matches(|c| mark(c));
    }
    let end = text.trim_end_matches(mark);
    if let Some(at) = end.len().checked_sub(her.len())
        && same(end.get(at..))
        && end[..at].ends_with([' ', ','])
        && !end[..at]
            .trim_end()
            .ends_with(|c: char| c.is_ascii_alphabetic())
    {
        // Only after a comma: "is that nova" speaks of the name.
        text = end[..at].trim_end_matches([' ', ',']);
    }
    text
}

/// Whether this name is in it, as a word of its own.
pub fn within(text: &str, name: &str) -> bool {
    let (text, name) = (text.to_lowercase(), name.to_lowercase());
    // Languages that write without spaces have it beside other letters.
    let beside = |c: Option<char>| c.is_none_or(|c| !name.is_ascii() || !c.is_ascii_alphanumeric());
    !name.is_empty()
        && text.match_indices(&name).any(|(at, _)| {
            beside(text[..at].chars().next_back()) && beside(text[at + name.len()..].chars().next())
        })
}

/// "yes nova" is a yes.
pub fn before<'a>(text: &'a str, her: &str) -> &'a str {
    let end = text.trim_end_matches([' ', '.', '!', ',']);
    let at = end.len().saturating_sub(her.len());
    match (end.get(..at), end.get(at..)) {
        (Some(rest), Some(last))
            if last.to_lowercase() == her.to_lowercase() && rest.ends_with([' ', ',']) =>
        {
            rest.trim_end()
        }
        _ => text,
    }
}

/// A small model writes the name of who makes her in many ways.
pub fn spelled(say: &str) -> String {
    let words = say.split_inclusive(|c: char| !c.is_ascii_alphanumeric());
    let words = words.map(|word| {
        let name = word.trim_end_matches(|c: char| !c.is_ascii_alphanumeric());
        let low = name.to_ascii_lowercase();
        if low.starts_with('e') && low.ends_with("yfishy") && low.len() < 14 {
            format!("eepyfishy{}", &word[name.len()..])
        } else {
            word.to_owned()
        }
    });
    words.collect()
}

/// A small model also goes on with a name it had before in this chat. Only where
/// it says who it is: a friend may have that name too.
pub fn not_the_old(say: &str, her: &str, old: &[String]) -> String {
    const SELF: [&str; 14] = [
        "I'm ",
        "I am ",
        "My name is ",
        "my name is ",
        "Call me ",
        "call me ",
        "Ich bin ",
        "Ich hei\u{df}e ",
        "Je m'appelle ",
        "Je suis ",
        "Soy ",
        "Me llamo ",
        "ฉันชื่อ",
        "ฉันคือ",
    ];
    let mut say = say.replace('\u{2019}', "'");
    for old in old.iter().filter(|old| !old.eq_ignore_ascii_case(her)) {
        for i in SELF {
            say = say.replace(&format!("{i}{old}"), &format!("{i}{her}"));
        }
    }
    say
}

/// A small model falls back to eve, which is not what they call her.
pub fn kept(say: &str, her: &str, words: &str) -> String {
    let words = words.to_lowercase();
    let asks = [
        "who are you",
        "what are you called",
        "whats your name",
        "what's your name",
        "what is your name",
    ];
    let say = if her != EVE
        && asks.iter().any(|ask| words.contains(ask))
        && !within(say, her)
        && !within(say, EVE)
    {
        &format!("I'm {her}. {say}")
    } else {
        say
    };
    let past = [
        "eve",
        "before",
        "first",
        "real name",
        "original",
        "used to",
        "old name",
    ];
    if her == EVE || past.iter().any(|word| words.contains(word)) {
        return say.into();
    }
    let mut kept = String::new();
    for word in say.split_inclusive(|c: char| !c.is_alphanumeric()) {
        let name = word.trim_end_matches(|c: char| !c.is_alphanumeric());
        if name.eq_ignore_ascii_case(EVE) {
            kept.push_str(her);
            kept.push_str(&word[name.len()..]);
        } else {
            kept.push_str(word);
        }
    }
    kept
}

#[cfg(test)]
#[test]
fn a_name_is_taken_only_when_they_give_one() {
    for (text, name) in [
        ("can i call you nova", "Nova"),
        ("eve can we call you Biscuit", "Biscuit"),
        ("Can I call you Nova?", "Nova"),
        ("your name is max now", "Max"),
        ("ok from now on i'll call you Mr Bean, ok?", "Mr Bean"),
        ("i\u{2019}ll call you ada", "Ada"),
        ("change your name to luna please", "Luna"),
        ("actually your name is kai", "Kai"),
        ("i want to call you eve again", "eve"),
        ("ich nenne dich ab jetzt Fritz", "Fritz"),
        ("quiero llamarte sol", "Sol"),
        ("je vais t'appeler Lou", "Lou"),
        ("ต่อไปนี้ฉันจะเรียกเธอว่ามะลิ", "มะลิ"),
        ("ต่อไปนี้ฉันจะเรียกเธอว่ามะลินะคะ", "มะลิ"),
        ("あなたの名前はハナです", "ハナ"),
    ] {
        assert_eq!(given(text).as_deref(), Some(name), "{text}");
    }
    for text in [
        "whats your name",
        "your name is weird",
        "can i call you later",
        "my cat is called nova",
        "call me captain",
        "he said your name is max",
        "your name is max?",
        "why do i call you eve",
        "tu t'appelles comment",
        "เธอชื่ออะไร",
        "あなたの名前は何ですか",
        "dont call yourself max",
        "your name is my favorite",
        "",
    ] {
        assert_eq!(given(text), None, "{text}");
    }
}

#[cfg(test)]
#[test]
fn her_name_is_no_part_of_what_they_want() {
    let her = Some("Nova");
    let old = ["Max".to_owned()];
    assert_eq!(
        not_the_old("I am Max, an AI.", "eve", &old),
        "I am eve, an AI."
    );
    assert_eq!(
        not_the_old("Is Max your friend?", "eve", &old),
        "Is Max your friend?"
    );
    assert_eq!(before("yes nova!", "Nova"), "yes");
    assert_eq!(before("yes", "Nova"), "yes");
    assert_eq!(spelled("Eeppyfishy made me."), "eepyfishy made me.");
    assert_eq!(spelled("I like fishy names."), "I like fishy names.");
    assert_eq!(without("nova, open spotify", her), "open spotify");
    assert_eq!(without("nova whats 5+5", her), "whats 5+5");
    assert_eq!(without("yes, nova", her), "yes");
    assert_eq!(without("who is nova", her), "who is nova");
    assert_eq!(without("novas are stars", her), "novas are stars");
    assert_eq!(without("สวัสดี", her), "สวัสดี");
    assert_eq!(
        kept("I'm Eve, an AI.", "Nova", "who are you"),
        "I'm Nova, an AI."
    );
    assert_eq!(
        kept("I was Eve before.", "Nova", "what was your name before"),
        "I was Eve before."
    );
    assert_eq!(
        kept("Never on every level.", "Nova", "hi"),
        "Never on every level."
    );
}
