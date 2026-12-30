//! What time it is somewhere else. A model gets this wrong or says that it has
//! no clock, and it is plain counting.

use crate::clock::{self, Zone};

const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;

/// When a place has summer time.
#[derive(Clone, Copy, PartialEq)]
enum Summer {
    No,
    Europe,
    America,
    Australia,
    Zealand,
}
use Summer::*;

/// Names, minutes ahead of the world's time in winter, and summer time. Only
/// places with one clock.
const PLACES: [(&[&str], i64, Summer); 52] = [
    (&["tokyo", "japan", "osaka", "kyoto"], 540, No),
    (&["seoul", "korea", "south korea"], 540, No),
    (&["beijing", "china", "shanghai", "shenzhen"], 480, No),
    (
        &[
            "hong kong",
            "taiwan",
            "taipei",
            "singapore",
            "manila",
            "philippines",
            "malaysia",
            "kuala lumpur",
            "perth",
        ],
        480,
        No,
    ),
    (
        &[
            "bangkok",
            "thailand",
            "phuket",
            "chiang mai",
            "vietnam",
            "hanoi",
            "saigon",
            "ho chi minh",
            "jakarta",
            "cambodia",
            "laos",
        ],
        420,
        No,
    ),
    (&["bali"], 480, No),
    (&["myanmar", "yangon"], 390, No),
    (&["bangladesh", "dhaka"], 360, No),
    (
        &[
            "india",
            "delhi",
            "new delhi",
            "mumbai",
            "bangalore",
            "chennai",
            "kolkata",
            "sri lanka",
        ],
        330,
        No,
    ),
    (&["nepal", "kathmandu"], 345, No),
    (&["pakistan", "karachi", "lahore"], 300, No),
    (&["dubai", "abu dhabi", "uae"], 240, No),
    (&["iran", "tehran"], 210, No),
    (
        &[
            "moscow",
            "turkey",
            "istanbul",
            "saudi arabia",
            "riyadh",
            "qatar",
            "doha",
            "kuwait",
            "iraq",
            "baghdad",
        ],
        180,
        No,
    ),
    (&["kenya", "nairobi", "ethiopia"], 180, No),
    (&["south africa", "johannesburg", "cape town"], 120, No),
    (&["nigeria", "lagos"], 60, No),
    (
        &["ghana", "accra", "iceland", "reykjavik", "utc", "gmt"],
        0,
        No,
    ),
    (
        &[
            "finland",
            "helsinki",
            "greece",
            "athens",
            "romania",
            "bucharest",
            "bulgaria",
            "sofia",
        ],
        120,
        Europe,
    ),
    (
        &[
            "ukraine",
            "kyiv",
            "kiev",
            "estonia",
            "tallinn",
            "latvia",
            "riga",
            "lithuania",
            "vilnius",
        ],
        120,
        Europe,
    ),
    (
        &[
            "germany",
            "berlin",
            "munich",
            "hamburg",
            "cologne",
            "frankfurt",
        ],
        60,
        Europe,
    ),
    (&["france", "paris", "lyon"], 60, Europe),
    (&["madrid", "barcelona", "valencia"], 60, Europe),
    (&["italy", "rome", "milan", "venice", "naples"], 60, Europe),
    (
        &[
            "netherlands",
            "amsterdam",
            "belgium",
            "brussels",
            "luxembourg",
        ],
        60,
        Europe,
    ),
    (
        &["austria", "vienna", "switzerland", "zurich", "geneva"],
        60,
        Europe,
    ),
    (
        &[
            "poland", "warsaw", "krakow", "czechia", "prague", "slovakia", "hungary", "budapest",
        ],
        60,
        Europe,
    ),
    (
        &[
            "sweden",
            "stockholm",
            "norway",
            "oslo",
            "denmark",
            "copenhagen",
        ],
        60,
        Europe,
    ),
    (
        &["croatia", "zagreb", "serbia", "belgrade", "slovenia"],
        60,
        Europe,
    ),
    (
        &[
            "london",
            "england",
            "uk",
            "scotland",
            "wales",
            "manchester",
            "edinburgh",
        ],
        0,
        Europe,
    ),
    (&["ireland", "dublin", "lisbon", "porto"], 0, Europe),
    (
        &[
            "new york",
            "nyc",
            "boston",
            "washington dc",
            "miami",
            "atlanta",
            "philadelphia",
            "detroit",
        ],
        -300,
        America,
    ),
    (&["toronto", "ottawa", "montreal"], -300, America),
    (
        &[
            "chicago",
            "houston",
            "dallas",
            "austin",
            "new orleans",
            "winnipeg",
        ],
        -360,
        America,
    ),
    (
        &["denver", "salt lake city", "calgary", "edmonton"],
        -420,
        America,
    ),
    (&["phoenix", "arizona"], -420, No),
    (
        &[
            "los angeles",
            "san francisco",
            "seattle",
            "las vegas",
            "san diego",
            "california",
        ],
        -480,
        America,
    ),
    (&["vancouver"], -480, America),
    (&["alaska", "anchorage"], -540, America),
    (&["hawaii", "honolulu"], -600, No),
    (&["mexico city"], -360, No),
    (
        &[
            "colombia", "bogota", "peru", "lima", "ecuador", "quito", "panama", "jamaica",
        ],
        -300,
        No,
    ),
    (
        &["venezuela", "caracas", "bolivia", "puerto rico"],
        -240,
        No,
    ),
    (
        &["argentina", "buenos aires", "uruguay", "montevideo"],
        -180,
        No,
    ),
    (
        &[
            "sao paulo",
            "são paulo",
            "rio",
            "rio de janeiro",
            "brasilia",
        ],
        -180,
        No,
    ),
    (&["sydney", "melbourne", "canberra"], 600, Australia),
    (&["hobart", "tasmania"], 600, Australia),
    (&["adelaide"], 570, Australia),
    (&["brisbane"], 600, No),
    (&["darwin"], 570, No),
    (&["new zealand", "auckland", "wellington"], 720, Zealand),
    (&["hanover"], 60, Europe),
];

/// The day in the month of its `nth` Sunday, or the last one for 0.
fn sunday(year: i64, month: i64, nth: i64) -> i64 {
    let first = clock::days(year, month, 1);
    let to = (6 - clock::weekday(first * DAY) as i64).rem_euclid(7);
    if nth > 0 {
        return first + to + 7 * (nth - 1);
    }
    let (year, month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let next = clock::days(year, month, 1);
    let to = (6 - clock::weekday(next * DAY) as i64).rem_euclid(7);
    next + to - 7
}

fn ahead(minutes: i64, summer: Summer, utc: i64) -> i64 {
    let winter = minutes * 60_000;
    let year = clock::date((utc + winter).div_euclid(DAY)).0;
    // From when to when in the world's time.
    let at = |month, nth, hour: i64| sunday(year, month, nth) * DAY + hour * HOUR;
    let on = match summer {
        No => false,
        Europe => (at(3, 0, 1)..at(10, 0, 1)).contains(&utc),
        America => (at(3, 2, 2) - winter..at(11, 1, 1) - winter).contains(&utc),
        Australia => !(at(4, 1, 2) - winter..at(10, 1, 2) - winter).contains(&utc),
        Zealand => !(at(4, 1, 2) - winter..at(9, 0, 2) - winter).contains(&utc),
    };
    winter + if on { HOUR } else { 0 }
}

struct There(i64);
impl Zone for There {
    fn local(&self, utc_ms: i64) -> i64 {
        utc_ms + self.0
    }
    fn utc(&self, local_ms: i64) -> i64 {
        local_ms - self.0
    }
}

fn asks_time(words: &str) -> bool {
    [
        "what time",
        "whats the time",
        "what's the time",
        "time is it",
        "how late",
        "the time in",
        "time in ",
    ]
    .iter()
    .any(|part| words.contains(part))
}

/// "what time is it in tokyo", also "and in new york" right after.
pub fn time_there(words: &str, before: Option<&str>, utc: i64) -> Option<String> {
    let low = words.to_lowercase();
    let short = low.split_whitespace().count() <= 6;
    let follows = short
        && ["and ", "in ", "what about ", "how about "]
            .iter()
            .any(|start| low.starts_with(start))
        && before.is_some_and(|before| asks_time(&before.to_lowercase()));
    // "what time does the match in london start" is another question.
    let other = [" does ", " do ", " should ", " did ", " will ", " can "]
        .iter()
        .any(|part| low.contains(part));
    if other || !asks_time(&low) && !follows {
        return None;
    }
    let spaced = low
        .split(|c: char| !c.is_alphanumeric())
        .collect::<Vec<_>>()
        .join(" ");
    let spaced = format!(" {spaced} ");
    let found = PLACES.iter().flat_map(|(names, minutes, summer)| {
        names.iter().map(move |name| (*name, *minutes, *summer))
    });
    let mut found = found
        .filter(|(name, ..)| spaced.contains(&format!(" {name} ")))
        .collect::<Vec<_>>();
    // Rather "new york" than a shorter name within it.
    let all = found.clone();
    found.retain(|(name, ..)| {
        !all.iter()
            .any(|(other, ..)| other != name && other.contains(name))
    });
    let is = found.iter().take(4).map(|(name, minutes, summer)| {
        let now = clock::words(&There(ahead(*minutes, *summer, utc)), utc);
        format!("in {name} it is {now} now")
    });
    let is = is.collect::<Vec<_>>().join(", ");
    (!is.is_empty()).then_some(is)
}

#[cfg(test)]
#[test]
fn knows_the_time_elsewhere() {
    let at = |year, month, day, hour: i64| clock::days(year, month, day) * DAY + hour * HOUR;
    let winter = at(2026, 12, 30, 20);
    let there = |words: &str, utc| time_there(words, None, utc);
    let is = |words: &str, utc, end: &str| {
        let said = there(words, utc).unwrap();
        assert!(said.ends_with(&format!("{end} now")), "{said}");
    };
    is(
        "what time is it in tokyo",
        winter,
        "Thursday 2026-12-31 05:00",
    );
    is(
        "What time is it in New York?",
        winter,
        "Wednesday 2026-12-30 15:00",
    );
    is(
        "whats the time in london rn",
        winter,
        "Wednesday 2026-12-30 20:00",
    );
    is(
        "what time is it in sydney",
        winter,
        "Thursday 2026-12-31 07:00",
    );
    is(
        "what time is it in india",
        winter,
        "Thursday 2026-12-31 01:30",
    );
    is(
        "what time is it in auckland",
        winter,
        "Thursday 2026-12-31 09:00",
    );
    let summer = at(2026, 7, 1, 12);
    is("what time is it in berlin", summer, "14:00");
    is("what time is it in los angeles", summer, "05:00");
    is("what time is it in sydney", summer, "22:00");
    // The hours in which it changes.
    is("time in berlin", at(2026, 3, 29, 0), "01:00");
    is("time in berlin", at(2026, 3, 29, 1), "03:00");
    is("time in new york", at(2026, 3, 8, 6), "01:00");
    is("time in new york", at(2026, 3, 8, 7), "03:00");
    is("time in new york", at(2026, 11, 1, 5), "01:00");
    is("time in new york", at(2026, 11, 1, 6), "01:00");
    is("time in sydney", at(2026, 4, 4, 15), "02:00");
    is("time in sydney", at(2026, 4, 4, 16), "02:00");
    is("time in sydney", at(2026, 10, 3, 16), "03:00");
    let after = |words, before| time_there(words, Some(before), winter);
    assert!(after("and in new york", "what time is it in tokyo").is_some());
    assert!(after("and in new york", "how is the weather in tokyo").is_none());
    assert!(
        after(
            "what about sydney",
            "what time is it in tokyo\nis it dark there"
        )
        .is_some()
    );
    for words in [
        "what time is it",
        "what time does the match in london start",
        "i was in paris",
        "what time is it in springfield",
    ] {
        assert_eq!(there(words, winter), None, "{words}");
    }
}
