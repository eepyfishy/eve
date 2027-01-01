//! Local time on this PC, and when a routine comes next.
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MINUTE: i64 = 60_000;
pub const DAY: i64 = 24 * 60 * MINUTE;
pub const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
const NAMES: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64)
}

/// Days since 1 January 1970, by the usual calendar.
pub fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

pub fn date(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    (year + era * 400 + i64::from(month <= 2), month, day)
}

/// A place's clock: how local time and the world's time belong together.
pub trait Zone {
    /// Local time as if it were the world's time.
    fn local(&self, utc_ms: i64) -> i64;
    fn utc(&self, local_ms: i64) -> i64;
}

/// The clock of this PC, with its summer time.
pub struct Here;

#[cfg(windows)]
mod windows {
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct SystemTime {
        pub year: u16,
        pub month: u16,
        pub weekday: u16,
        pub day: u16,
        pub hour: u16,
        pub minute: u16,
        pub second: u16,
        pub ms: u16,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn SystemTimeToTzSpecificLocalTime(
            zone: *const u8,
            from: *const SystemTime,
            to: *mut SystemTime,
        ) -> i32;
        pub fn TzSpecificLocalTimeToSystemTime(
            zone: *const u8,
            from: *const SystemTime,
            to: *mut SystemTime,
        ) -> i32;
    }
    pub fn split(ms: i64) -> SystemTime {
        let (year, month, day) = super::date(ms.div_euclid(super::DAY));
        let rest = ms.rem_euclid(super::DAY);
        SystemTime {
            year: year as u16,
            month: month as u16,
            weekday: 0,
            day: day as u16,
            hour: (rest / 3_600_000) as u16,
            minute: (rest / 60_000 % 60) as u16,
            second: (rest / 1000 % 60) as u16,
            ms: (rest % 1000) as u16,
        }
    }
    pub fn join(t: SystemTime) -> i64 {
        super::days(t.year.into(), t.month.into(), t.day.into()) * super::DAY
            + i64::from(t.hour) * 3_600_000
            + i64::from(t.minute) * 60_000
            + i64::from(t.second) * 1000
            + i64::from(t.ms)
    }
}

impl Zone for Here {
    #[cfg(windows)]
    fn local(&self, utc_ms: i64) -> i64 {
        let from = windows::split(utc_ms);
        let mut to = windows::SystemTime::default();
        // SAFETY: both point to plain data of the right shape; null means
        // the zone this PC is set to.
        let done =
            unsafe { windows::SystemTimeToTzSpecificLocalTime(std::ptr::null(), &from, &mut to) };
        if done == 0 { utc_ms } else { windows::join(to) }
    }
    #[cfg(windows)]
    fn utc(&self, local_ms: i64) -> i64 {
        let from = windows::split(local_ms);
        let mut to = windows::SystemTime::default();
        // SAFETY: as above.
        let done =
            unsafe { windows::TzSpecificLocalTimeToSystemTime(std::ptr::null(), &from, &mut to) };
        if done == 0 {
            local_ms
        } else {
            windows::join(to)
        }
    }
    // Other systems come later; until then they use the world's time.
    #[cfg(not(windows))]
    fn local(&self, utc_ms: i64) -> i64 {
        utc_ms
    }
    #[cfg(not(windows))]
    fn utc(&self, local_ms: i64) -> i64 {
        local_ms
    }
}

pub fn weekday(local_ms: i64) -> usize {
    (local_ms.div_euclid(DAY) + 3).rem_euclid(7) as usize
}

/// "Sunday", for a day of this zone.
pub fn day_name(local_ms: i64) -> &'static str {
    NAMES[weekday(local_ms)]
}

pub fn minutes(at: &str) -> Option<i64> {
    let (hour, minute) = at.split_once(':')?;
    let (hour, minute): (i64, i64) = (hour.parse().ok()?, minute.parse().ok()?);
    ((0..24).contains(&hour) && (0..60).contains(&minute)).then_some(hour * 60 + minute)
}

/// Only the day.
pub fn day(zone: &dyn Zone, utc_ms: i64) -> String {
    let (year, month, day) = date(zone.local(utc_ms).div_euclid(DAY));
    format!("{year}-{month:02}-{day:02}")
}

/// "Friday 2026-12-25 19:00".
pub fn words(zone: &dyn Zone, utc_ms: i64) -> String {
    let local = zone.local(utc_ms);
    let (year, month, day) = date(local.div_euclid(DAY));
    let minute = local.rem_euclid(DAY) / MINUTE;
    format!(
        "{} {year}-{month:02}-{day:02} {:02}:{:02}",
        NAMES[weekday(local)],
        minute / 60,
        minute % 60
    )
}

/// The date they gave, moved to the weekday they named: the one next to it, and
/// the first to come when there is no date.
pub fn on_weekday(zone: &dyn Zone, utc_ms: i64, given: &str, want: usize) -> String {
    let today = zone.local(utc_ms).div_euclid(DAY);
    let mut parts = given.splitn(3, '-').map(|part| part.parse::<i64>().ok());
    let given = (|| Some(days(parts.next()??, parts.next()??, parts.next()??)))();
    let near = given.filter(|day| (today..today + 400).contains(day));
    let fits = |day: &i64| weekday(day * DAY) == want && *day >= today;
    let day = match near {
        Some(day) => [0, -1, 1, -2, 2, -3, 3]
            .iter()
            .map(|by| day + by)
            .find(fits),
        None => None,
    };
    let day = day
        .or_else(|| (today..today + 7).find(fits))
        .unwrap_or(today);
    let (year, month, day) = date(day);
    format!("{year}-{month:02}-{day:02}")
}

/// The same day in the next year for one that is months ago.
pub fn to_come(zone: &dyn Zone, utc_ms: i64, given: &str) -> String {
    let today = zone.local(utc_ms).div_euclid(DAY);
    let mut parts = given.splitn(3, '-').map(|part| part.parse::<i64>().ok());
    let moved = (|| {
        let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
        let ago = today - days(year, month, day);
        (60..366)
            .contains(&ago)
            .then(|| format!("{}-{month:02}-{day:02}", year + 1))
    })();
    moved.unwrap_or_else(|| given.into())
}

pub fn year(zone: &dyn Zone, utc_ms: i64) -> i64 {
    date(zone.local(utc_ms).div_euclid(DAY)).0
}

/// Small models count days badly.
pub fn to_new_year(zone: &dyn Zone, utc_ms: i64) -> i64 {
    let today = zone.local(utc_ms).div_euclid(DAY);
    let year = date(today).0;
    (1..).find(|days| date(today + days).0 != year).unwrap_or(0)
}

/// When something happens: on some weekdays at a time, or once on a date.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct When {
    /// "19:00".
    pub at: String,
    /// "mon" to "sun"; empty when it is only once.
    #[serde(default)]
    pub days: Vec<String>,
    /// "2026-12-31", for something that is only once.
    #[serde(default)]
    pub date: String,
}

impl When {
    /// Once, some minutes from now.
    pub fn after(zone: &dyn Zone, now: i64, minutes: i64) -> Self {
        // Rounded up, so that it is never too early.
        let local = zone.local(now + minutes.min(366 * 24 * 60) * MINUTE + MINUTE - 1);
        let (year, month, day) = date(local.div_euclid(DAY));
        let minute = local.rem_euclid(DAY) / MINUTE;
        Self {
            at: format!("{:02}:{:02}", minute / 60, minute % 60),
            days: Vec::new(),
            date: format!("{year}-{month:02}-{day:02}"),
        }
    }

    /// The time for behind a question, in any language: "14:50", with the date
    /// unless it is today. None when the question has the time in it.
    pub fn shown(&self, question: &str, zone: &dyn Zone, now: i64) -> Option<String> {
        let (year, month, day) = date(zone.local(now).div_euclid(DAY));
        // A day further on is worth its date: "next Tuesday" can mean two.
        let (y, m, d) = date(zone.local(now).div_euclid(DAY) + 1);
        let soon = self.date.is_empty()
            || self.date == format!("{year}-{month:02}-{day:02}")
            || self.date == format!("{y}-{m:02}-{d:02}");
        if soon
            && (question.contains(self.at.trim_start_matches('0')) || self.half_day_in(question))
        {
            return None;
        }
        Some(if self.repeats() {
            self.words()
        } else if self.date.is_empty() || self.date == format!("{year}-{month:02}-{day:02}") {
            self.at.clone()
        } else {
            format!("{} {}", self.date, self.at)
        })
    }

    /// Whether the time of day is in a text.
    pub fn told_in(&self, text: &str) -> bool {
        text.contains(self.at.trim_start_matches('0')) || self.half_day_in(text)
    }

    /// "7 PM" for 19:00.
    fn half_day_in(&self, text: &str) -> bool {
        let text = text.to_lowercase().replace(['.', ' '], "");
        let Some(minute) = minutes(&self.at) else {
            return false;
        };
        let (hour, minute) = (minute / 60, minute % 60);
        let half = if hour < 12 { "am" } else { "pm" };
        let hour = (hour + 11) % 12 + 1;
        let whole = minute == 0 && text.contains(&format!("{hour}{half}"));
        whole || text.contains(&format!("{hour}:{minute:02}{half}"))
    }

    pub fn repeats(&self) -> bool {
        !self.days.is_empty()
    }

    /// The next moment after `now`; none when there is no such moment.
    pub fn next(&self, zone: &dyn Zone, now: i64) -> Option<i64> {
        let minute = minutes(&self.at)?;
        let today = zone.local(now).div_euclid(DAY);
        let moment = |day: i64| zone.utc(day * DAY + minute * MINUTE);
        if self.repeats() {
            if !self.days.iter().all(|day| DAYS.contains(&day.as_str())) {
                return None;
            }
            return (today..=today + 8)
                .filter(|day| self.days.iter().any(|d| d == DAYS[weekday(day * DAY)]))
                .map(moment)
                .find(|at| *at > now);
        }
        if self.date.is_empty() {
            // Once, with only a time: the next time the clock says so.
            return (today..=today + 1).map(moment).find(|at| *at > now);
        }
        let mut parts = self
            .date
            .splitn(3, '-')
            .map(|part| part.parse::<i64>().ok());
        let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
        let on = days(year, month, day);
        // A day that is not in the calendar, such as 30 February, is another.
        (date(on) == (year, month, day))
            .then(|| moment(on))
            .filter(|at| *at > now)
    }

    pub fn words(&self) -> String {
        let at = &self.at;
        if DAYS.iter().all(|day| self.days.iter().any(|d| d == day)) {
            format!("Every day at {at}")
        } else if self.repeats() {
            let names = DAYS.iter().zip(NAMES);
            let on = names.filter(|(day, _)| self.days.iter().any(|d| d == *day));
            let on = on.map(|(_, name)| name).collect::<Vec<_>>().join(", ");
            format!("Every {on} at {at}")
        } else if self.date.is_empty() {
            format!("Once at {at}")
        } else {
            format!("Once on {} at {at}", self.date)
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Seven hours ahead of the world's time.
    pub struct Ahead;
    impl Zone for Ahead {
        fn local(&self, utc: i64) -> i64 {
            utc + 7 * 3_600_000
        }
        fn utc(&self, local: i64) -> i64 {
            local - 7 * 3_600_000
        }
    }
    /// Friday 25 December 2026, 11:20 there.
    pub const FRIDAY: i64 = 1_798_172_400_000;

    fn when(at: &str, days: &[&str], date: &str) -> When {
        When {
            at: at.into(),
            days: days.iter().map(|day| day.to_string()).collect(),
            date: date.into(),
        }
    }

    #[test]
    fn a_time_said_in_half_days_is_not_said_twice() {
        let when = |at: &str| When {
            at: at.into(),
            days: vec![],
            date: String::new(),
        };
        for (at, say, shown) in [
            ("19:00", "I'll remind you at 7 PM.", false),
            ("19:30", "at 7:30 p.m. then", false),
            ("12:00", "At 12pm.", false),
            ("19:00", "At 7 AM.", true),
            ("19:15", "At 7 PM.", true),
            ("00:00", "At 12 am", false),
        ] {
            let real = when(at).shown(say, &Ahead, 0);
            assert_eq!(real.is_some(), shown, "{at} {say}");
        }
    }

    #[test]
    fn a_routine_comes_at_its_next_time() {
        assert_eq!(words(&Ahead, FRIDAY), "Friday 2026-12-25 11:20");
        let next = |w: When| w.next(&Ahead, FRIDAY).map(|at| words(&Ahead, at));
        assert_eq!(
            next(when("19:00", &["sun"], "")).unwrap(),
            "Sunday 2026-12-27 19:00"
        );
        assert_eq!(
            next(when("19:00", &["fri"], "")).unwrap(),
            "Friday 2026-12-25 19:00"
        );
        assert_eq!(
            next(when("11:20", &["fri"], "")).unwrap(),
            "Friday 2027-01-01 11:20"
        );
        assert_eq!(
            next(when("07:00", &DAYS, "")).unwrap(),
            "Saturday 2026-12-26 07:00"
        );
        assert_eq!(
            next(when("7:05", &[], "")).unwrap(),
            "Saturday 2026-12-26 07:05"
        );
        assert_eq!(
            next(when("09:00", &[], "2028-02-29")).unwrap(),
            "Tuesday 2028-02-29 09:00"
        );
        for wrong in [
            when("25:00", &["sun"], ""),
            when("noon", &[], ""),
            when("09:00", &["sunday"], ""),
            when("09:00", &[], "2027-02-29"),
            when("09:00", &[], "2026-12-24"),
        ] {
            assert_eq!(next(wrong), None);
        }
    }

    #[test]
    fn the_calendar_goes_there_and_back() {
        for day in (-200_000..200_000).step_by(37) {
            let (y, m, d) = date(day);
            assert_eq!(days(y, m, d), day);
        }
        let now = now_ms();
        assert_eq!(Here.utc(Here.local(now)), now);
        assert!((Here.local(now) - now).abs() <= 14 * 3_600_000);
    }

    #[test]
    fn in_some_minutes_is_never_too_early() {
        let when = When::after(&Ahead, FRIDAY + 1, 20);
        assert_eq!(
            (when.at.as_str(), when.date.as_str()),
            ("11:41", "2026-12-25")
        );
        assert_eq!(When::after(&Ahead, FRIDAY, 20).at, "11:40");
        assert_eq!(When::after(&Ahead, FRIDAY, 13 * 60).date, "2026-12-26");
    }

    #[test]
    fn a_routine_in_words() {
        assert_eq!(when("07:00", &DAYS, "").words(), "Every day at 07:00");
        assert_eq!(
            when("07:00", &["wed", "mon"], "").words(),
            "Every Monday, Wednesday at 07:00"
        );
    }
}
