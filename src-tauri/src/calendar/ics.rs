//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Reads a calendar file (iCalendar, RFC 5545) as Google Calendar and Outlook
//! serve them: its events between two times, with repeating ones laid out.

use std::collections::{HashMap, HashSet};

use super::{
    dates::{read_day, read_time, Date, DAY},
    repeat::Rule,
};
use crate::platform::time_zones::{self, Zone};

/// The most times one repeating event is laid out.
const MOST_TIMES: usize = 1000;
/// The most events read from one file, and kept from it.
const MOST_EVENTS: usize = 20_000;
/// Years outside these are taken for "never" or a mistake, and left out.
const YEARS: std::ops::RangeInclusive<i32> = 1900..=2200;
/// The longest an event is taken to last, in minutes: a year.
const LONGEST: i64 = 366 * DAY_MINUTES;
pub const DAY_MINUTES: i64 = 24 * 60;
/// The title of an event that has none, as in calendars that only tell when
/// someone is busy.
const NAMELESS: &str = "Busy";
const LONGEST_TITLE: usize = 300;
const LONGEST_NAME: usize = 40;

/// One event, or one time of a repeating one.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub title: String,
    /// Minutes since 1970 on the clock of this computer.
    pub start: i64,
    pub end: i64,
    /// `start` is the midnight the day begins with.
    pub all_day: bool,
}

/// Turns a time in UTC into what the user's clock shows, in seconds.
type Local<'a> = &'a dyn Fn(i64) -> Option<i64>;

/// The events that touch `from..to` (minutes on the user's clock), the first
/// ones first. `None` when it is no calendar at all but, say, a web page.
pub fn read(text: &str, from: i64, to: i64) -> Option<Vec<Event>> {
    read_with(text, from, to, &time_zones::local)
}

fn read_with(text: &str, from: i64, to: i64, local: Local) -> Option<Vec<Event>> {
    let lines = unfold(text);
    let begins = |line: &String| {
        let line = line.trim_start_matches('\u{feff}').trim_end();
        line.eq_ignore_ascii_case("BEGIN:VCALENDAR")
    };
    if !lines.iter().any(begins) {
        return None;
    }
    let written = written_events(&lines);
    // Times of repeating events that were moved elsewhere, by event.
    let moved: HashSet<(&str, i64)> = written
        .iter()
        .filter(|event| !event.uid.is_empty())
        .filter_map(|event| {
            let planned = event.replaces.as_ref()?.local(local)?;
            Some((event.uid.as_str(), planned))
        })
        .collect();
    let mut events: Vec<Event> = written
        .iter()
        .filter(|event| !event.cancelled)
        .flat_map(|event| {
            let times = event.times(from, to, local).into_iter();
            times.filter(|time| {
                event.replaces.is_some() || !moved.contains(&(event.uid.as_str(), time.start))
            })
        })
        .filter(|event| event.start < to && event.end.max(event.start + 1) > from)
        .take(MOST_EVENTS)
        .collect();
    events.sort_by(|a, b| (a.start, &a.title).cmp(&(b.start, &b.title)));
    Some(events)
}

/// The calendar's own name, when it gives one.
pub fn name(text: &str) -> Option<String> {
    let lines = unfold(text);
    let given = lines
        .iter()
        .filter_map(|line| Property::read(line))
        .find(|property| property.name == "X-WR-CALNAME")?;
    let name: String = unescape(&given.value).chars().take(LONGEST_NAME).collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// The lines, long ones joined again: one that goes on starts with a space.
fn unfold(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        match (line.strip_prefix([' ', '\t']), lines.last_mut()) {
            (Some(rest), Some(last)) => last.push_str(rest),
            _ => lines.push(line.to_owned()),
        }
    }
    lines
}

/// One line: `NAME;PARAMETER=x:value`.
struct Property {
    name: String,
    parameters: Vec<(String, String)>,
    value: String,
}

impl Property {
    fn read(line: &str) -> Option<Self> {
        // The value starts at the first colon outside quotes.
        let mut quoted = false;
        let (colon, _) = line.char_indices().find(|&(_, letter)| {
            quoted ^= letter == '"';
            letter == ':' && !quoted
        })?;
        let mut head = line[..colon].split(';');
        Some(Self {
            name: head.next()?.to_ascii_uppercase(),
            parameters: head
                .filter_map(|parameter| parameter.split_once('='))
                .map(|(name, value)| {
                    let value = value.trim_matches('"').to_owned();
                    (name.to_ascii_uppercase(), value)
                })
                .collect(),
            value: line[colon + 1..].to_owned(),
        })
    }

    fn parameter(&self, name: &str) -> Option<&str> {
        let found = self.parameters.iter().find(|(known, _)| known == name);
        found.map(|(_, value)| value.as_str())
    }
}

/// Where a time is told.
#[derive(Clone)]
enum Told {
    Utc,
    In(Zone),
    /// As the user's own clock shows it.
    Here,
}

/// A time as the file gives it, in seconds on the clock it is told by.
#[derive(Clone)]
struct When {
    at: i64,
    told: Told,
    /// A whole day rather than a time.
    day: bool,
}

/// Zones are looked up once per file; there are few, and many events.
#[derive(Default)]
struct Zones(HashMap<String, Option<Zone>>);

impl Zones {
    /// An unknown one is taken for the user's own.
    fn named(&mut self, name: &str) -> Told {
        let zone = self.0.entry(name.to_owned()).or_insert_with(|| {
            // Some write a path first: `/mozilla.org/20050126_1/Europe/Berlin`.
            let after = |(index, _): (usize, &str)| &name[index + 1..];
            let mut tails = std::iter::once(name).chain(name.match_indices('/').map(after));
            tails.find_map(Zone::named)
        });
        zone.clone().map_or(Told::Here, Told::In)
    }

    fn when(&mut self, value: &str, property: &Property) -> Option<When> {
        let value = value.trim();
        let known = |at: &i64| YEARS.contains(&Date::of(at.div_euclid(DAY)).year);
        let is_day = property
            .parameter("VALUE")
            .is_some_and(|kind| kind.eq_ignore_ascii_case("DATE"));
        if is_day || value.len() == 8 {
            let at = read_day(value).map(|day| day * DAY).filter(known)?;
            return Some(When {
                at,
                told: Told::Here,
                day: true,
            });
        }
        let (value, told) = match (value.strip_suffix(['Z', 'z']), property.parameter("TZID")) {
            (Some(value), _) => (value, Told::Utc),
            (None, Some(zone)) => (value, self.named(zone)),
            (None, None) => (value, Told::Here),
        };
        Some(When {
            at: read_time(value).filter(known)?,
            told,
            day: false,
        })
    }

    /// EXDATE may hold several.
    fn all(&mut self, property: &Property) -> Vec<When> {
        let values = property.value.split(',');
        values
            .filter_map(|value| self.when(value, property))
            .collect()
    }
}

impl When {
    /// Minutes on the user's clock.
    fn local(&self, local: Local) -> Option<i64> {
        let at = match &self.told {
            Told::Here => self.at,
            Told::Utc => local(self.at)?,
            Told::In(zone) => local(zone.utc(self.at)?)?,
        };
        Some(at.div_euclid(60))
    }

    fn utc(&self) -> Option<i64> {
        match &self.told {
            Told::In(zone) => zone.utc(self.at),
            Told::Utc | Told::Here => Some(self.at),
        }
    }

    /// What the clock `other` is told by shows then. One as written stays as it
    /// is, and one in UTC does for an event that is told as written.
    fn on_clock_of(&self, other: &Told) -> Option<i64> {
        match (&self.told, other) {
            (Told::Here, _) => Some(self.at),
            (_, Told::In(zone)) => zone.clock(self.utc()?),
            _ => self.utc(),
        }
    }
}

/// An event as written in the file.
struct Written {
    uid: String,
    title: String,
    start: When,
    end: Option<When>,
    /// Minutes, from DURATION.
    duration: Option<i64>,
    rule: Option<String>,
    skipped: Vec<When>,
    /// Which planned time of a repeating event this one is instead of.
    replaces: Option<When>,
    cancelled: bool,
}

/// The events of the file, without alarms and time zones.
fn written_events(lines: &[String]) -> Vec<Written> {
    let mut zones = Zones::default();
    let mut events = Vec::new();
    let mut properties: Option<Vec<Property>> = None;
    let mut inner = 0;
    for line in lines {
        let starts = |text: &str| {
            line.get(..text.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(text))
        };
        let is = |text: &str| line.trim_end().eq_ignore_ascii_case(text);
        if is("BEGIN:VEVENT") {
            (properties, inner) = (Some(Vec::new()), 0);
        } else if is("END:VEVENT") {
            let read = properties.take();
            events.extend(read.and_then(|read| Written::read(&read, &mut zones)));
            if events.len() >= MOST_EVENTS {
                break;
            }
        } else if let Some(properties) = &mut properties {
            if starts("BEGIN:") {
                inner += 1;
            } else if starts("END:") {
                inner -= 1;
            } else if inner == 0 {
                properties.extend(Property::read(line));
            }
        }
    }
    events
}

impl Written {
    fn read(properties: &[Property], zones: &mut Zones) -> Option<Self> {
        let find = |name: &str| properties.iter().find(|property| property.name == name);
        let mut time = |name: &str| zones.all(find(name)?).into_iter().next();
        let (start, end, replaces) = (time("DTSTART")?, time("DTEND"), time("RECURRENCE-ID"));
        let title = find("SUMMARY").map(|property| unescape(&property.value));
        let title: String = title
            .as_deref()
            .map(str::trim)
            .filter(|title| !title.is_empty())
            .unwrap_or(NAMELESS)
            .chars()
            .take(LONGEST_TITLE)
            .collect();
        Some(Self {
            uid: find("UID").map_or_else(String::new, |property| property.value.clone()),
            title,
            start,
            end,
            duration: find("DURATION").and_then(|property| duration(&property.value)),
            rule: find("RRULE").map(|property| property.value.clone()),
            skipped: properties
                .iter()
                .filter(|property| property.name == "EXDATE")
                .flat_map(|property| zones.all(property))
                .collect(),
            replaces,
            cancelled: find("STATUS")
                .is_some_and(|property| property.value.trim().eq_ignore_ascii_case("CANCELLED")),
        })
    }

    /// How many minutes each time lasts.
    fn length(&self, local: Local) -> i64 {
        let measure = |end: &When| Some(end.local(local)? - self.start.local(local)?);
        let measured = self.end.as_ref().and_then(measure);
        measured
            .filter(|minutes| *minutes > 0)
            .or(self.duration)
            .unwrap_or(if self.start.day { DAY_MINUTES } else { 0 })
            .min(LONGEST)
    }

    /// Its times that may touch `from..to`.
    fn times(&self, from: i64, to: i64, local: Local) -> Vec<Event> {
        let length = self.length(local);
        let event = |when: When| {
            let start = when.local(local)?;
            Some(Event {
                title: self.title.clone(),
                start,
                end: start + length,
                all_day: when.day,
            })
        };
        let rule = self.rule.as_deref().filter(|_| self.replaces.is_none());
        match rule.and_then(|rule| self.repeats(rule, from - length, to)) {
            Some(times) => times.into_iter().filter_map(event).collect(),
            // Once, or by a rule that cannot be followed.
            None => event(self.start.clone()).into_iter().collect(),
        }
    }

    /// The times a repeating event starts between `from` and `to`.
    fn repeats(&self, rule: &str, from: i64, to: i64) -> Option<Vec<When>> {
        let rule = Rule::read(rule)?;
        let told = &self.start.told;
        let skipped: HashSet<i64> = self
            .skipped
            .iter()
            .filter_map(|skipped| skipped.on_clock_of(told))
            .collect();
        let utc = |at: i64| match told {
            Told::In(zone) => zone.utc(at),
            Told::Utc | Told::Here => Some(at),
        };
        // Wide of what is wanted: no two clocks are more than a day apart.
        let (from, to) = (from * 60 - DAY, to * 60 + DAY);
        let times = rule.times(self.start.at, from, to, MOST_TIMES, &utc);
        let when = |at| When {
            at,
            ..self.start.clone()
        };
        let kept = times.into_iter().filter(|at| !skipped.contains(at));
        Some(kept.map(when).collect())
    }
}

/// Minutes in a DURATION such as `PT1H30M` or `P1D`. `None` for one that is
/// not, or is too long to count.
fn duration(text: &str) -> Option<i64> {
    let text = text.trim();
    let text = text.strip_prefix('+').unwrap_or(text).strip_prefix('P')?;
    let (mut total, mut number, mut time) = (0i64, 0i64, false);
    for letter in text.chars() {
        let unit = match letter {
            '0'..='9' => {
                let digit = i64::from(letter as u8 - b'0');
                number = number.checked_mul(10)?.checked_add(digit)?;
                continue;
            }
            'T' => {
                time = true;
                continue;
            }
            'W' => 7 * DAY_MINUTES,
            'D' => DAY_MINUTES,
            'H' => 60,
            'M' if time => 1,
            'S' => 0,
            _ => return None,
        };
        total = total.checked_add(number.checked_mul(unit)?)?;
        number = 0;
    }
    Some(total)
}

/// Text on one line, with its `\,`, `\;` and `\\` undone.
fn unescape(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => match letters.next() {
                Some('n' | 'N') => plain.push(' '),
                Some(other) => plain.push(other),
                None => {}
            },
            letter => plain.push(letter),
        }
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = DAY_MINUTES;

    fn india(utc: i64) -> Option<i64> {
        Some(utc + 330 * 60)
    }

    fn day(year: i32, month: u32, day: u32) -> i64 {
        Date { year, month, day }.number() * DAY
    }

    fn cal(events: &str) -> String {
        format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//EN\r\n{events}END:VCALENDAR\r\n")
    }

    fn all(text: &str) -> Vec<Event> {
        read_with(text, day(2026, 1, 1), day(2027, 12, 31), &Some).expect("a calendar")
    }

    #[test]
    fn a_web_page_is_no_calendar() {
        assert_eq!(
            read_with("<!DOCTYPE html><html>Sign in</html>", 0, DAY, &Some),
            None
        );
        assert_eq!(read_with("", 0, DAY, &Some), None);
        assert_eq!(read_with(&cal(""), 0, DAY, &Some), Some(vec![]));
    }

    #[test]
    fn the_calendar_says_its_name() {
        assert_eq!(name(&cal("X-WR-CALNAME:Work\r\n")).as_deref(), Some("Work"));
        assert_eq!(name(&cal("X-WR-CALNAME: \r\n")), None);
        assert_eq!(name(&cal("")), None);
    }

    #[test]
    fn a_meeting_comes_out_in_local_time() {
        let e = all(&cal("BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Stand-up\r\nDTSTART:20261210T093000Z\r\nDTEND:20261210T100000Z\r\nEND:VEVENT\r\n"));
        assert_eq!(
            e,
            vec![Event {
                title: "Stand-up".into(),
                start: day(2026, 12, 10) + 9 * 60 + 30,
                end: day(2026, 12, 10) + 10 * 60,
                all_day: false
            }]
        );
        // In India it is five and a half hours later.
        let e = read_with(
            &cal(
                "BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:x\r\nDTSTART:20261210T093000Z\r\nEND:VEVENT\r\n",
            ),
            0,
            day(2030, 1, 1),
            &india,
        )
        .unwrap();
        assert_eq!(e[0].start, day(2026, 12, 10) + 15 * 60);
    }

    #[test]
    fn a_zoned_time_is_turned_into_local_time() {
        // 9:00 in New York in winter is 14:00 UTC.
        let e = all(&cal("BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:x\r\nDTSTART;TZID=America/New_York:20261210T090000\r\nDTEND;TZID=America/New_York:20261210T093000\r\nEND:VEVENT\r\n"));
        assert_eq!(
            (e[0].start, e[0].end),
            (
                day(2026, 12, 10) + 14 * 60,
                day(2026, 12, 10) + 14 * 60 + 30
            )
        );
    }

    #[test]
    fn outlooks_windows_zone_names_are_understood() {
        // 9:00 in India is 3:30 UTC.
        let e = all(&cal("BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:x\r\nDTSTART;TZID=India Standard Time:20261210T090000\r\nEND:VEVENT\r\n"));
        assert_eq!(e[0].start, day(2026, 12, 10) + 3 * 60 + 30);
    }

    #[test]
    fn a_time_without_a_zone_and_an_unknown_zone_stay_as_written() {
        let e = all(&cal("BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:x\r\nDTSTART:20261210T090000\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:b\r\nSUMMARY:y\r\nDTSTART;TZID=Nowhere Standard Time:20261211T090000\r\nEND:VEVENT\r\n"));
        assert_eq!(
            (e[0].start, e[1].start),
            (day(2026, 12, 10) + 9 * 60, day(2026, 12, 11) + 9 * 60)
        );
    }

    #[test]
    fn an_all_day_event_takes_its_day() {
        let e = all(&cal("BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Holiday\r\nDTSTART;VALUE=DATE:20261225\r\nEND:VEVENT\r\n"));
        assert_eq!(
            e,
            vec![Event {
                title: "Holiday".into(),
                start: day(2026, 12, 25),
                end: day(2026, 12, 26),
                all_day: true
            }]
        );
        let two = all(&cal("BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Trip\r\nDTSTART;VALUE=DATE:20261224\r\nDTEND;VALUE=DATE:20261226\r\nEND:VEVENT\r\n"));
        assert_eq!(
            (two[0].start, two[0].end),
            (day(2026, 12, 24), day(2026, 12, 26))
        );
    }

    #[test]
    fn a_weekly_event_repeats_without_its_skipped_week() {
        let e = all(&cal(
            "BEGIN:VEVENT\r\nUID:w\r\nSUMMARY:Gym\r\nDTSTART:20261201T180000Z\r\nDTEND:20261201T190000Z\r\nRRULE:FREQ=WEEKLY;COUNT=4\r\nEXDATE:20261208T180000Z\r\nEND:VEVENT\r\n",
        ));
        let starts: Vec<i64> = e.iter().map(|e| e.start).collect();
        assert_eq!(starts, [1, 15, 22].map(|d| day(2026, 12, d) + 18 * 60));
        assert!(e
            .iter()
            .all(|e| e.end - e.start == 60 && e.title.as_str() == "Gym"));
    }

    #[test]
    fn a_repeating_all_day_event_and_one_without_end_stay_in_the_window() {
        let birthday = all(&cal("BEGIN:VEVENT\r\nUID:b\r\nSUMMARY:Birthday\r\nDTSTART;VALUE=DATE:20200310\r\nRRULE:FREQ=YEARLY\r\nEND:VEVENT\r\n"));
        assert_eq!(
            birthday.iter().map(|e| e.start).collect::<Vec<_>>(),
            [day(2026, 3, 10), day(2027, 3, 10)]
        );
        assert!(birthday.iter().all(|e| e.all_day));
        let daily = all(&cal("BEGIN:VEVENT\r\nUID:d\r\nSUMMARY:x\r\nDTSTART:20261230T080000Z\r\nRRULE:FREQ=DAILY;UNTIL=20270102T080000Z\r\nEND:VEVENT\r\n"));
        assert_eq!(daily.len(), 4);
    }

    #[test]
    fn a_moved_time_of_a_repeating_event_replaces_the_planned_one() {
        let e = all(&cal(
            "BEGIN:VEVENT\r\nUID:m\r\nSUMMARY:Sync\r\nDTSTART:20261201T100000Z\r\nRRULE:FREQ=DAILY;COUNT=3\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:m\r\nRECURRENCE-ID:20261202T100000Z\r\nSUMMARY:Sync (moved)\r\nDTSTART:20261202T150000Z\r\nEND:VEVENT\r\n",
        ));
        let got: Vec<(i64, &str)> = e.iter().map(|e| (e.start, e.title.as_str())).collect();
        assert_eq!(
            got,
            [
                (day(2026, 12, 1) + 600, "Sync"),
                (day(2026, 12, 2) + 900, "Sync (moved)"),
                (day(2026, 12, 3) + 600, "Sync")
            ]
        );
    }

    #[test]
    fn cancelled_events_are_left_out_and_text_is_unescaped_and_unfolded() {
        let e = all(&cal(
            "BEGIN:VEVENT\r\nUID:c\r\nSTATUS:CANCELLED\r\nSUMMARY:Gone\r\nDTSTART:20261210T090000Z\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:t\r\nSUMMARY:Lunch\\, with Sam\\; then a ve\r\n ry long walk\r\nDTSTART:20261210T120000Z\r\nEND:VEVENT\r\n",
        ));
        assert_eq!(e.len(), 1);
        assert_eq!(
            e[0].title.as_str(),
            "Lunch, with Sam; then a very long walk"
        );
    }

    #[test]
    fn a_duration_gives_the_end_and_a_nameless_event_has_a_title() {
        let e = all(&cal("BEGIN:VEVENT\r\nUID:a\r\nDTSTART:20261210T090000Z\r\nDURATION:PT1H30M\r\nEND:VEVENT\r\n"));
        assert_eq!((e[0].end - e[0].start, e[0].title.as_str()), (90, "Busy"));
    }

    #[test]
    fn far_off_dates_and_huge_numbers_are_left_out_without_harm() {
        let odd = cal(
            "BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:never ends\r\nDTSTART:99991231T235959Z\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:b\r\nSUMMARY:ancient\r\nDTSTART:00010101T000000Z\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:c\r\nSUMMARY:long\r\nDTSTART:20261210T090000Z\r\nDURATION:P99999999999999999W\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:d\r\nRECURRENCE-ID:99991231T235959Z\r\nSUMMARY:x\r\nDTSTART:20261211T090000Z\r\nEND:VEVENT\r\n",
        );
        let e = read_with(&odd, 0, day(2030, 1, 1), &india).unwrap();
        let titles: Vec<&str> = e.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(titles, ["long", "x"]);
    }

    #[test]
    fn rules_more_often_than_daily_show_the_event_once() {
        let e = all(&cal("BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:x\r\nDTSTART:20200101T090000Z\r\nRRULE:FREQ=MINUTELY\r\nEND:VEVENT\r\n"));
        assert!(e.is_empty(), "its one time was in 2020");
        let e = all(&cal("BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:x\r\nDTSTART:20261210T090000Z\r\nRRULE:FREQ=HOURLY;COUNT=5\r\nEND:VEVENT\r\n"));
        assert_eq!(e.len(), 1);
    }

    #[test]
    fn events_without_an_id_are_not_taken_for_moved_ones() {
        let e = all(&cal(
            "BEGIN:VEVENT\r\nSUMMARY:mine\r\nDTSTART:20261210T090000Z\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nRECURRENCE-ID:20261210T090000Z\r\nSUMMARY:moved\r\nDTSTART:20261210T150000Z\r\nEND:VEVENT\r\n",
        ));
        assert_eq!(e.len(), 2);
    }

    #[test]
    fn a_time_the_clock_skips_and_a_mozilla_zone_still_show() {
        // New York skipped 2:30 on 8 March 2026: it is 3:30 then, 7:30 UTC.
        let e = all(&cal("BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:x\r\nDTSTART;TZID=America/New_York:20260308T023000\r\nEND:VEVENT\r\n"));
        assert_eq!(e[0].start, day(2026, 3, 8) + 7 * 60 + 30);
        let e = all(&cal("BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:x\r\nDTSTART;TZID=/mozilla.org/20050126_1/America/New_York:20261210T090000\r\nEND:VEVENT\r\n"));
        assert_eq!(e[0].start, day(2026, 12, 10) + 14 * 60);
    }

    #[test]
    fn events_and_titles_are_bounded() {
        let many: String = (0..MOST_EVENTS + 50)
            .map(|i| format!("BEGIN:VEVENT\r\nUID:{i}\r\nSUMMARY:x\r\nDTSTART:20261210T{:02}{:02}00Z\r\nEND:VEVENT\r\n", (i / 60) % 24, i % 60))
            .collect();
        assert_eq!(all(&cal(&many)).len(), MOST_EVENTS);
        // Thousands of daily repeats are cut short too.
        let daily: String = (0..30).map(|i| format!("BEGIN:VEVENT\r\nUID:{i}\r\nSUMMARY:x\r\nDTSTART:20260101T0900{:02}Z\r\nRRULE:FREQ=MINUTELY\r\nEND:VEVENT\r\n", i)).collect();
        assert!(all(&cal(&daily)).len() <= MOST_EVENTS);
        let long = all(&cal(&format!(
            "BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:{}\r\nDTSTART:20261210T090000Z\r\nEND:VEVENT\r\n",
            "y".repeat(5000)
        )));
        assert_eq!(long[0].title.chars().count(), LONGEST_TITLE);
    }

    #[test]
    fn a_broken_rule_still_shows_the_event_once() {
        let e = all(&cal("BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:x\r\nDTSTART:20261210T090000Z\r\nRRULE:FREQ=SOMETIMES\r\nEND:VEVENT\r\n"));
        assert_eq!(e.len(), 1);
    }
}
