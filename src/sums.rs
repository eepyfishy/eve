//! Checks the sums a model wrote down. It mostly takes the right figures and
//! now and then adds them up wrong, or says the result wrong in words.

/// What a sum such as "50 euros - 12 euros" comes to. None when it is not
/// plainly one, such as with a clock time or a percentage in it.
fn value(text: &str) -> Option<f64> {
    let mut parts = Vec::new();
    let signs = text.chars().collect::<Vec<_>>();
    let mut at = 0;
    while at < signs.len() {
        let sign = signs[at];
        match sign {
            '0'..='9' => {
                let from = at;
                while signs
                    .get(at)
                    .is_some_and(|c| c.is_ascii_digit() || ".,".contains(*c))
                {
                    at += 1;
                }
                let figure = signs[from..at].iter().collect::<String>();
                parts.push(Part::Figure(figure_of(
                    figure.trim_end_matches(['.', ',']),
                )?));
                continue;
            }
            // "7 liters/100 km" is a unit.
            '/' if at > 0 && signs[at - 1].is_alphabetic() => return None,
            '+' | '-' | '/' | '(' | ')' => parts.push(Part::Sign(sign)),
            '*' | '\u{d7}' | '\u{b7}' => parts.push(Part::Sign('*')),
            '\u{f7}' => parts.push(Part::Sign('/')),
            '\u{2212}' | '\u{2013}' => parts.push(Part::Sign('-')),
            // "3 x 4", but not the x of a word.
            'x' if parts
                .last()
                .is_some_and(|part| matches!(part, Part::Figure(_)))
                && signs.get(at + 1).is_some_and(|c| *c == ' ') =>
            {
                parts.push(Part::Sign('*'))
            }
            '%' | ':' | '^' | '<' | '>' => return None,
            // Units and spaces.
            _ => {}
        }
        at += 1;
    }
    // "50 (per week)" leaves a pair with nothing in it.
    while let Some(at) = parts
        .windows(2)
        .position(|two| matches!(two, [Part::Sign('('), Part::Sign(')')]))
    {
        parts.drain(at..at + 2);
    }
    let mut at = 0;
    let sum = added(&parts, &mut at)?;
    (at == parts.len() && sum.is_finite()).then_some(sum)
}

enum Part {
    Figure(f64),
    Sign(char),
}

/// "1,250.50" and "1.250,50" both, and "2,5" as two and a half.
pub fn figure_of(text: &str) -> Option<f64> {
    let last = text.rfind(['.', ',']);
    let Some(last) = last else {
        return text.parse().ok();
    };
    let decimals = text.len() - last - 1;
    let mark = text.as_bytes()[last] as char;
    let same = text.matches(mark).count();
    let other = text.contains(if mark == '.' { ',' } else { '.' });
    // "1,000" is a thousand, "1.000" could be one: only the comma counts there.
    let thousands = same > 1 || decimals == 3 && !other && mark == ',';
    let digits = |text: &str| text.replace(['.', ','], "");
    if thousands {
        return digits(text).parse().ok();
    }
    format!("{}.{}", digits(&text[..last]), &text[last + 1..])
        .parse()
        .ok()
}

fn added(parts: &[Part], at: &mut usize) -> Option<f64> {
    let mut sum = times(parts, at)?;
    while let Some(Part::Sign(sign @ ('+' | '-'))) = parts.get(*at) {
        *at += 1;
        let next = times(parts, at)?;
        sum = if *sign == '+' { sum + next } else { sum - next };
    }
    Some(sum)
}

fn times(parts: &[Part], at: &mut usize) -> Option<f64> {
    let mut product = one(parts, at)?;
    while let Some(Part::Sign(sign @ ('*' | '/'))) = parts.get(*at) {
        *at += 1;
        let next = one(parts, at)?;
        product = if *sign == '*' {
            product * next
        } else {
            product / next
        };
    }
    Some(product)
}

fn one(parts: &[Part], at: &mut usize) -> Option<f64> {
    let part = parts.get(*at)?;
    *at += 1;
    match part {
        Part::Figure(figure) => Some(*figure),
        Part::Sign('-') => one(parts, at).map(|figure| -figure),
        Part::Sign('(') => {
            let inside = added(parts, at)?;
            let closed = matches!(parts.get(*at), Some(Part::Sign(')')));
            *at += 1;
            closed.then_some(inside)
        }
        Part::Sign(_) => None,
    }
}

/// The figures in a text as they are written, with where they stand.
fn figures(text: &str) -> Vec<(usize, &str)> {
    let mut found = Vec::new();
    let mut from = None;
    for (at, sign) in text.char_indices().chain([(text.len(), ' ')]) {
        let inside = sign.is_ascii_digit() || from.is_some() && ".,".contains(sign);
        match (inside, from) {
            (true, None) => from = Some(at),
            (false, Some(start)) => {
                found.push((start, text[start..at].trim_end_matches(['.', ','])));
                from = None;
            }
            _ => {}
        }
    }
    found
}

const MONEY: [&str; 16] = [
    "euro", "euros", "eur", "dollar", "dollars", "usd", "bucks", "pounds", "quid", "gbp", "baht",
    "yen", "francs", "\u{20ac}", "$", "\u{a3}",
];

/// What they have left after what they wrote they spent and got, as in "i have
/// 50 euros", "spent 12 on lunch", "and 20 on gas". Oldest first. One figure
/// that is not plain, and this is nothing.
pub fn left_over(said: &[&str]) -> Option<String> {
    let split = |text: &str| -> Vec<String> {
        let mut low = text.to_lowercase();
        for sign in ["\u{20ac}", "$", "\u{a3}"] {
            low = low.replace(sign, &format!(" {sign} "));
        }
        let words = low.split_whitespace();
        let words = words.map(|word| word.trim_matches(|c: char| ".,!;)(".contains(c)).to_owned());
        words.filter(|word| !word.is_empty()).collect()
    };
    let figure = |word: &str| {
        word.starts_with(|c: char| c.is_ascii_digit())
            .then(|| figure_of(word))
            .flatten()
    };
    let has =
        |words: &[String], names: &[&str]| words.iter().any(|word| names.contains(&word.as_str()));
    let start = |words: &[String]| {
        let text = words.join(" ");
        let own = [
            "i have ",
            "i've got ",
            "ive got ",
            "i got ",
            "my budget is ",
            "i only have ",
        ];
        let own = own.iter().any(|own| text.starts_with(own));
        let money = words.iter().find(|word| MONEY.contains(&word.as_str()))?;
        let [amount] = words
            .iter()
            .filter_map(|word| figure(word))
            .collect::<Vec<_>>()[..]
        else {
            return None;
        };
        (own && !text.contains('?')).then(|| (amount, money.clone()))
    };
    let from = said
        .iter()
        .rposition(|text| start(&split(text)).is_some())?;
    let (mut left, money) = start(&split(said[from]))?;
    let (newest, mut changed) = (said.len() - 1, false);
    for (at, text) in said.iter().enumerate().skip(from + 1) {
        let words = split(text);
        if !text.contains(|c: char| c.is_ascii_digit()) {
            let asks = words.join(" ");
            let asks = ["left", "do i have now", "do i still have", "remain"]
                .iter()
                .any(|word| asks.contains(word));
            if at == newest && !(asks && changed) {
                return None;
            }
            continue;
        }
        let places = words
            .iter()
            .enumerate()
            .filter_map(|(at, word)| Some((at, figure(word)?)));
        let [(place, amount)] = places.collect::<Vec<_>>()[..] else {
            return None;
        };
        let after = words
            .iter()
            .skip(place + 1)
            .find(|word| !MONEY.contains(&word.as_str()));
        let after = after.map_or("", String::as_str);
        let plain = [
            "",
            "on",
            "for",
            "at",
            "in",
            "from",
            "more",
            "today",
            "yesterday",
            "too",
        ]
        .contains(&after);
        let others = [
            "he", "she", "they", "we", "sister", "brother", "friend", "mom", "dad", "back", "me",
            "if", "would",
        ];
        if !plain || text.contains(['?', '%', ':']) || has(&words, &others) {
            return None;
        }
        let first = words.first().map_or("", String::as_str);
        let goes_on = ["and", "another", "then", "plus"].contains(&first)
            && place < 3
            && ["on", "for"].contains(&after);
        let got = has(&words, &["found", "earned", "received", "won", "got"]);
        if has(&words, &["spent", "paid"]) && !got || goes_on && !got {
            left -= amount;
        } else if got && !has(&words, &["for", "spent", "paid", "bought"]) {
            left += amount;
        } else {
            return None;
        }
        changed = true;
    }
    (changed && left >= 0.0).then(|| match money.chars().count() {
        1 => format!("{money}{}", written(left)),
        _ => format!("{} {money}", written(left)),
    })
}

#[cfg(test)]
#[test]
fn what_is_left_over_is_counted() {
    let left = |said: &[&str]| left_over(said);
    let week = [
        "i have 50 euros this week",
        "spent 12 on lunch",
        "and 20 on gas",
        "found 5 in my jacket",
        "how much is left",
    ];
    assert_eq!(left(&week[..1]), None);
    assert_eq!(left(&week[..2]).as_deref(), Some("38 euros"));
    assert_eq!(left(&week[..3]).as_deref(), Some("18 euros"));
    assert_eq!(left(&week[..4]).as_deref(), Some("23 euros"));
    assert_eq!(left(&week).as_deref(), Some("23 euros"));
    assert_eq!(
        left(&["i have $100", "nice", "paid $12.50 for a book"]).as_deref(),
        Some("$87.5")
    );
    for other in [
        "bought 3 apples",
        "spent 2 hours on it",
        "my sister spent 12",
        "got a coffee for 5",
        "found a jacket for 20",
        "remind me at 7",
        "what is the weather",
        "spent 12 or 13",
        "and 20 more people came",
        "spent 80 on shoes",
    ] {
        assert_eq!(left(&["i have 50 euros", other]), None, "{other}");
    }
    assert_eq!(left(&["i have 3 cats", "spent 12 on food"]), None);
}

/// Whether `said` is `is`, as far as it was rounded.
fn near(said: &str, is: f64) -> bool {
    let decimals = said
        .rfind(['.', ','])
        .map_or(0, |at| said.len() - at - 1)
        .min(6);
    figure_of(said)
        .is_some_and(|said| (said - is).abs() <= 0.51 / 10f64.powi(decimals as i32) + 1e-9)
}

fn written(is: f64) -> String {
    let text = format!("{is:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// The result of the last step, and what the model took it for if that is
/// wrong. None when a step before it is wrong or cannot be read.
fn result(sum: &str) -> Option<(f64, Option<String>)> {
    let steps = sum.replace(". ", ";").replace('\n', ";");
    let steps = steps.split(';').filter(|step| step.contains('='));
    let mut last = None;
    for step in steps {
        if matches!(last, Some((_, Some(_)))) {
            return None;
        }
        let mut sides = step.trim().trim_end_matches('.').split('=');
        let first = sides.next()?;
        // "480 cents = $4.80" is no sum but the same in other units.
        let from = first.trim_start_matches(|c: char| !c.is_ascii_digit());
        if !from.contains(['+', '-', '*', '/', '\u{d7}', '\u{2212}', '\u{f7}']) {
            return None;
        }
        let is = value(first)?;
        let mut wrong = None;
        for side in sides {
            let [(_, said)] = figures(side)[..] else {
                // A step in between: "7 + (8 * 2) = 7 + 16 = 23".
                if value(side).is_none_or(|side| (side - is).abs() > 0.01) {
                    return None;
                }
                continue;
            };
            wrong = (!near(said, is)).then(|| said.to_owned());
            // Off by 10, 100 or 60 it is minutes, cents or the like.
            let times = figure_of(said).map_or(0.0, |said| (said / is).abs());
            if wrong.is_some()
                && [10.0, 60.0, 100.0, 1000.0, 3600.0]
                    .iter()
                    .any(|by| (times / by - 1.0).abs() < 0.01 || (times * by - 1.0).abs() < 0.01)
            {
                return None;
            }
        }
        last = Some((is, wrong));
    }
    last
}

/// "Three cars." says it as well; a model gets the words of its own language right.
fn in_english(say: &str) -> bool {
    const PARTS: [&str; 14] = [
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
        "twel", "teen", "ty",
    ];
    const WHOLE: [&str; 6] = ["zero", "none", "hundred", "thousand", "half", "it"];
    say.to_lowercase()
        .split(|c: char| !c.is_alphabetic())
        .any(|word| {
            WHOLE.contains(&word)
                || PARTS.iter().any(|part| {
                    word == *part || word.ends_with(part) && word.len() < 10 && english_stem(word)
                })
        })
}

fn english_stem(word: &str) -> bool {
    [
        "thir", "four", "fif", "six", "seven", "eigh", "nine", "twen", "for", "twelve",
    ]
    .iter()
    .any(|stem| word.starts_with(stem))
}

/// What she says, with the result her own working really has.
pub fn settled(say: &str, sum: &str, asked: bool) -> String {
    let Some((is, wrong)) = result(sum) else {
        return say.to_owned();
    };
    let said = figures(say);
    if said.iter().any(|(_, figure)| near(figure, is)) {
        return say.to_owned();
    }
    if let Some(wrong) = wrong {
        let places = said.iter().filter(|(_, figure)| *figure == wrong);
        let [(at, _)] = places.collect::<Vec<_>>()[..] else {
            return say.to_owned();
        };
        let (before, after) = (&say[..*at], &say[at + wrong.len()..]);
        return format!("{before}{}{after}", written(is));
    }
    // "Sessanta sei." for 56: a short answer in words, which it gets wrong.
    let end = say.find(['.', '!', '?']).unwrap_or(say.len());
    let words = say[..end].split_whitespace().count();
    if asked && said.is_empty() && (1..=3).contains(&words) && !in_english(&say[..end]) {
        let rest = say[end..].trim_start_matches(['.', '!', '?']);
        return format!("{}.{rest}", written(is));
    }
    say.to_owned()
}

#[cfg(test)]
#[test]
fn a_sum_is_worked_out() {
    let is = |text: &str| value(text).map(written);
    assert_eq!(is("50 euros - 12 euros").as_deref(), Some("38"));
    assert_eq!(is("7 + (8 * 2)").as_deref(), Some("23"));
    assert_eq!(is("0.20 * 350").as_deref(), Some("70"));
    assert_eq!(is("50 (per week) * 52 (weeks)").as_deref(), Some("2600"));
    assert_eq!(is("1,000 / 8").as_deref(), Some("125"));
    assert_eq!(is("2,5 * 2").as_deref(), Some("5"));
    assert_eq!(is("3 x 4 boxes").as_deref(), Some("12"));
    assert_eq!(is("420 km / 100 km * 7 liters/100 km"), None);
    assert_eq!(is("29.4 liters * $1.80/liter"), None);
    assert_eq!(is("9:00 + 45"), None);
    assert_eq!(is("20% of 350"), None);
    assert_eq!(is("5 / 0"), None);
    assert_eq!(is("no sum"), None);
}

#[cfg(test)]
#[test]
fn what_she_says_is_what_it_comes_to() {
    let settled = |say, sum| settled(say, sum, true);
    // Taken from real answers.
    assert_eq!(settled("Sessanta sei.", "7 * 8 = 56"), "56.");
    assert_eq!(
        settled("Trettiofem. Vad g\u{f6}r du just nu?", "12 * 3 = 36"),
        "36. Vad g\u{f6}r du just nu?"
    );
    let sum = "50 euros - 12 euros - 20 euros + 5 euros = 13 euros; 13 euros";
    let say = settled("Now you have 13 euros left.", sum);
    assert_eq!(say, "Now you have 23 euros left.");
    // What is right stays, also rounded and with steps.
    for (say, sum) in [
        ("The answer is 23.", "7 + (8 * 2) = 7 + 16 = 23"),
        (
            "It is about 37.8 degrees.",
            "100 - 32 = 68. 68 * 5 / 9 = 37.78 C.",
        ),
        (
            "He still owes you fifteen euros.",
            "20 euros - 5 euros = 15 euros",
        ),
        (
            "31 euros now.",
            "38 - 12 = 26 euros. 26 euros + 5 euros = 31 euros.",
        ),
        (
            "That is 29.4 liters.",
            "420 km / 100 km * 7 liters/100 km = 29.4 liters",
        ),
        (
            "Twelve apples would be $4.80.",
            "12 * 40 cents = 480 cents; 480 cents = $4.80",
        ),
        ("That is $4.80.", "12 * 40 cents = $4.80"),
        ("Three cars.", "27 people / 9 seats = 3 cars"),
        ("Twenty four.", "12 * 2 = 24"),
        ("That is a lot.", ""),
        ("You have 13 left of 13.", "20 - 5 = 13"),
        ("Two eggs.", "2 eggs / 20 = 0.5 egg. 0.5 * 4 = 2 eggs."),
    ] {
        assert_eq!(settled(say, sum), say, "{sum}");
    }
}
