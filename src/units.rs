//! Works out conversions such as "350f in celsius" before the model answers:
//! it knows the way but often slips on it.

struct Unit {
    names: &'static [&'static str],
    kind: Kind,
    /// How many of the kind's smallest common unit one is.
    is: f64,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Heat,
    Length,
    Weight,
    Volume,
}

const fn unit(kind: Kind, is: f64, names: &'static [&'static str]) -> Unit {
    Unit { names, kind, is }
}

/// The first name is how it is written in the answer.
const UNITS: [Unit; 18] = [
    unit(Kind::Heat, 0.0, &["\u{b0}C", "celsius", "c", "centigrade"]),
    unit(Kind::Heat, 1.0, &["\u{b0}F", "fahrenheit", "f"]),
    unit(
        Kind::Length,
        0.1,
        &["mm", "millimeters", "millimeter", "millimetres"],
    ),
    unit(
        Kind::Length,
        1.0,
        &["cm", "centimeters", "centimeter", "centimetres"],
    ),
    unit(
        Kind::Length,
        100.0,
        &["meters", "m", "meter", "metres", "metre"],
    ),
    unit(
        Kind::Length,
        100_000.0,
        &[
            "km",
            "kilometers",
            "kilometer",
            "kilometres",
            "kilometre",
            "kms",
        ],
    ),
    unit(Kind::Length, 2.54, &["inches", "inch"]),
    unit(Kind::Length, 30.48, &["feet", "ft", "foot"]),
    unit(Kind::Length, 91.44, &["yards", "yard"]),
    unit(
        Kind::Length,
        160_934.4,
        &["miles", "mile", "mi", "meilen", "millas", "miglia"],
    ),
    unit(Kind::Weight, 1.0, &["g", "grams", "gram"]),
    unit(
        Kind::Weight,
        1000.0,
        &["kg", "kilograms", "kilogram", "kilos", "kilo", "kgs"],
    ),
    unit(Kind::Weight, 28.3495, &["ounces", "ounce", "oz"]),
    unit(Kind::Weight, 453.592, &["pounds", "pound", "lb", "lbs"]),
    unit(Kind::Volume, 1.0, &["ml", "milliliters", "millilitres"]),
    unit(
        Kind::Volume,
        1000.0,
        &["liters", "liter", "litres", "litre", "l"],
    ),
    unit(Kind::Volume, 236.588, &["US cups", "cups", "cup"]),
    unit(Kind::Volume, 3785.41, &["US gallons", "gallons", "gallon"]),
];

fn named(word: &str) -> Option<&'static Unit> {
    UNITS.iter().find(|unit| unit.names.contains(&word))
}

/// Whether a temperature someone names is a fever. A small model gets it
/// wrong now and then, also when it is told where a fever begins.
pub fn fever(words: &str) -> Option<String> {
    let words = words.to_lowercase().replace('\u{b0}', " ");
    let names = [
        "fever",
        "fieber",
        "fi\u{e8}vre",
        "fiebre",
        "febbre",
        "\u{e44}\u{e02}\u{e49}",
    ];
    if !names.iter().any(|name| words.contains(name)) {
        return None;
    }
    let heats = parts(&words).into_iter().filter_map(figure);
    let heats = heats.filter_map(|is| match is {
        34.0..=43.0 => Some((is, "\u{b0}C", is)),
        93.0..=110.0 => Some((is, "\u{b0}F", (is - 32.0) * 5.0 / 9.0)),
        _ => None,
    });
    let [(is, unit, heat)] = heats.collect::<Vec<_>>()[..] else {
        return None;
    };
    let small = [
        "baby", "kid", "child", "son", "daughter", "month", "newborn",
    ];
    let small = small.iter().any(|who| words.contains(who));
    let verdict = match heat {
        heat if heat >= 39.95 => "is a high fever: a doctor should hear of it now",
        heat if heat >= 37.95 && small => "is a fever, and a baby needs a doctor with it",
        heat if heat >= 37.95 => "is a fever",
        heat if heat >= 37.45 => "is a little high but not yet a fever",
        _ => "is no fever",
    };
    Some(format!("{} {unit} {verdict}", written(is)))
}

/// "42 km" as what it is in miles, when that is what they ask.
pub fn converted(words: &str) -> Option<String> {
    let words = words.to_lowercase().replace('\u{b0}', " ");
    let parts = parts(&words);
    // Areas, speeds and prices per weight are other sums.
    let other = ["square", "sq", "cubic", "per", "h", "hour"];
    let mut from: Option<(f64, &Unit)> = None;
    let mut to: Option<&Unit> = None;
    let mut at = 0;
    while let Some(part) = parts.get(at) {
        at += 1;
        let Some(figure) = figure(part) else {
            if other.contains(part) {
                return None;
            }
            if let Some(unit) = named(part) {
                if to.is_some_and(|to| !std::ptr::eq(to, unit)) {
                    return None;
                }
                to = Some(unit);
            }
            continue;
        };
        while parts
            .get(at)
            .is_some_and(|part| ["degrees", "degree", "deg", "grad"].contains(part))
        {
            at += 1;
        }
        let Some(unit) = parts.get(at).and_then(|part| named(part)) else {
            continue;
        };
        at += 1;
        let mut figure = figure;
        // "5 ft 10 in cm" and "5 feet 10 inches in cm".
        if unit.names[0] == "feet"
            && let Some(inches) = parts.get(at).and_then(|part| self::figure(part))
        {
            figure += inches / 12.0;
            at += 1;
            if parts.get(at).is_some_and(|part| part.starts_with("inch")) {
                at += 1;
            }
        }
        if from.is_some() {
            return None;
        }
        from = Some((figure, unit));
    }
    let ((figure, unit), to) = (from?, to?);
    if unit.kind != to.kind || std::ptr::eq(unit, to) {
        return None;
    }
    let is = match (unit.kind, unit.is) {
        (Kind::Heat, 0.0) => figure * 9.0 / 5.0 + 32.0,
        (Kind::Heat, _) => (figure - 32.0) * 5.0 / 9.0,
        _ => figure * unit.is / to.is,
    };
    let mut text = format!(
        "{} {} is {} {}",
        written(figure),
        unit.names[0],
        written(is),
        to.names[0]
    );
    if to.names[0] == "feet" && unit.is < 101.0 {
        let inches = (is * 12.0).round();
        let (feet, inches) = ((inches / 12.0).floor(), inches % 12.0);
        text.push_str(&format!(", or {feet} feet {inches} inches"));
    }
    Some(text)
}

/// Words and figures, also where they touch: "350f". A minus counts only in
/// front of a figure that begins a word.
fn parts(words: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    for word in words.split(|c: char| !(c.is_alphanumeric() || ".,-".contains(c))) {
        let word = word.trim_end_matches(['.', ',', '-']);
        let begins = word.starts_with('-') || word.starts_with(|c: char| c.is_ascii_digit());
        let ends = word[usize::from(word.starts_with('-'))..]
            .find(|c: char| !(c.is_ascii_digit() || ".,".contains(c)))
            .map(|at| at + usize::from(word.starts_with('-')));
        match ends {
            Some(at) if begins => {
                parts.push(&word[..at]);
                parts.push(word[at..].trim_start_matches('-'));
            }
            _ if word.is_empty() => {}
            _ => parts.push(word),
        }
    }
    parts
}

fn figure(part: &str) -> Option<f64> {
    let digits = part.strip_prefix('-').unwrap_or(part);
    if !digits.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let is = crate::sums::figure_of(digits)?;
    Some(if digits.len() < part.len() { -is } else { is })
}

fn written(is: f64) -> String {
    let text = match is.abs() {
        size if size >= 10.0 => format!("{is:.1}"),
        size if size >= 0.1 => format!("{is:.2}"),
        _ => format!("{is:.4}"),
    };
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

#[cfg(test)]
#[test]
fn units_are_worked_out() {
    let is = |words: &str| converted(words).unwrap_or_default();
    for (words, there) in [
        (
            "the oven says 350f what is that in celsius",
            "350 \u{b0}F is 176.7 \u{b0}C",
        ),
        (
            "whats 20 degrees celsius in fahrenheit",
            "20 \u{b0}C is 68 \u{b0}F",
        ),
        ("-40 c in f?", "-40 \u{b0}C is -40 \u{b0}F"),
        ("100\u{b0}F to \u{b0}C", "100 \u{b0}F is 37.8 \u{b0}C"),
        ("how many miles is 42 km", "42 km is 26.1 miles"),
        ("whats 5 ft 10 in cm", "5.83 feet is 177.8 cm"),
        ("5 feet 10 inches in cm", "5.83 feet is 177.8 cm"),
        ("180cm in feet", "180 cm is 5.91 feet, or 5 feet 11 inches"),
        ("how much is 150 lbs in kg", "150 pounds is 68 kg"),
        ("2.5 miles in kilometers", "2.5 miles is 4.02 km"),
        ("1,000 g in oz", "1000 g is 35.3 ounces"),
        ("2 cups in ml", "2 US cups is 473.2 ml"),
    ] {
        assert_eq!(is(words), there, "{words}");
    }
    for words in [
        "is 39 celsius a fever",
        "i ran 5 km",
        "remind me in 5 minutes",
        "100 km per hour in miles",
        "80 km/h in miles",
        "3 kg of flour and 2 pounds of sugar in g",
        "20 square meters in feet",
        "i weigh 80 kg and i am 180 cm",
        "5 pounds in euros",
        "c or f",
        "",
    ] {
        assert_eq!(converted(words), None, "{words}");
    }
}

#[cfg(test)]
#[test]
fn a_fever_is_told_from_none() {
    for (words, there) in [
        ("is 39 celsius a fever", "39 \u{b0}C is a fever"),
        (
            "my kid has 100.4 f is that a fever",
            "100.4 \u{b0}F is a fever",
        ),
        (
            "i have 37 degrees do i have a fever",
            "37 \u{b0}C is no fever",
        ),
        ("fever of 104f!", "104 \u{b0}F is a high fever"),
        ("37,8 fieber?", "37.8 \u{b0}C is a little high"),
    ] {
        let is = fever(words).unwrap_or_default();
        assert!(is.starts_with(there), "{words}: {is}");
    }
    for words in [
        "i have a fever",
        "39 celsius",
        "a fever for 3 days",
        "38 or 39 fever",
    ] {
        assert_eq!(fever(words), None, "{words}");
    }
}
