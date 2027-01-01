//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! The days a repeating event falls on: RRULE of RFC 5545, for events that
//! repeat daily or less often. Times are seconds on the event's own clock.

use super::dates::{month_start, read_day, read_time, weekday, Date, DAY};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Every {
    Day,
    Week,
    Month,
    Year,
}

/// The last time it may be, told in UTC or as the event's own clock shows.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Until {
    Utc(i64),
    Clock(i64),
}

#[derive(Debug)]
pub struct Rule {
    every: Every,
    interval: i64,
    count: Option<u32>,
    until: Option<Until>,
    /// From 0 for Monday.
    week_start: u8,
    /// Weekdays; with a number, the first, second or last of them.
    days: Vec<(i64, u8)>,
    month_days: Vec<i64>,
    year_days: Vec<i64>,
    months: Vec<i64>,
    places: Vec<i64>,
}

fn weekday_named(name: &str) -> Option<u8> {
    let names = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
    let index = names.iter().position(|known| *known == name)?;
    Some(index as u8)
}

/// Whole numbers from 1 (or -1) to `most`, by commas.
fn numbers(text: &str, most: i64) -> Option<Vec<i64>> {
    let number = |text: &str| number(text.trim(), most);
    text.split(',').map(number).collect()
}

fn number(text: &str, most: i64) -> Option<i64> {
    let number: i64 = text.parse().ok()?;
    (number != 0 && number.abs() <= most).then_some(number)
}

fn until(text: &str) -> Option<Until> {
    if let Some(day) = read_day(text) {
        return Some(Until::Clock(day * DAY + DAY - 1));
    }
    match text.strip_suffix('Z') {
        Some(text) => read_time(text).map(Until::Utc),
        None => read_time(text).map(Until::Clock),
    }
}

impl Rule {
    /// `None` for a rule that is wrong, or that this cannot follow: more often
    /// than daily, or by the number of the week or the hour.
    pub fn read(text: &str) -> Option<Self> {
        let text = text.trim().to_ascii_uppercase();
        let parts = text
            .split(';')
            .filter(|part| !part.is_empty())
            .map(|part| part.split_once('='))
            .collect::<Option<Vec<_>>>()?;
        let every = match parts.iter().find(|(name, _)| *name == "FREQ")?.1 {
            "DAILY" => Every::Day,
            "WEEKLY" => Every::Week,
            "MONTHLY" => Every::Month,
            "YEARLY" => Every::Year,
            _ => return None,
        };
        let mut rule = Self {
            every,
            interval: 1,
            count: None,
            until: None,
            week_start: 0,
            days: Vec::new(),
            month_days: Vec::new(),
            year_days: Vec::new(),
            months: Vec::new(),
            places: Vec::new(),
        };
        for (name, value) in parts {
            match name {
                "INTERVAL" => {
                    let interval = value.parse::<u16>().ok().filter(|count| *count > 0)?;
                    rule.interval = interval.into();
                }
                "COUNT" => rule.count = Some(value.parse().ok()?),
                "UNTIL" => rule.until = Some(until(value)?),
                "WKST" => rule.week_start = weekday_named(value)?,
                "BYDAY" => {
                    let day = |day: &str| {
                        let day = day.trim();
                        let (which, name) = day.split_at_checked(day.len().checked_sub(2)?)?;
                        let which = match which {
                            "" => 0,
                            which => number(which, 53)?,
                        };
                        Some((which, weekday_named(name)?))
                    };
                    rule.days = value.split(',').map(day).collect::<Option<_>>()?;
                }
                "BYMONTHDAY" => rule.month_days = numbers(value, 31)?,
                "BYYEARDAY" => rule.year_days = numbers(value, 366)?,
                "BYMONTH" => {
                    rule.months = numbers(value, 12)?;
                    if rule.months.iter().any(|month| *month < 0) {
                        return None;
                    }
                }
                "BYSETPOS" => rule.places = numbers(value, 366)?,
                name if name.starts_with("BY") => return None,
                _ => {}
            }
        }
        Some(rule)
    }

    /// What is not said goes by the first time.
    fn filled(mut self, first: i64) -> Self {
        if self.days.is_empty() && self.month_days.is_empty() && self.year_days.is_empty() {
            let date = Date::of(first);
            match self.every {
                Every::Year => {
                    if self.months.is_empty() {
                        self.months = vec![date.month.into()];
                    }
                    self.month_days = vec![date.day.into()];
                }
                Every::Month => self.month_days = vec![date.day.into()],
                Every::Week => self.days = vec![(0, weekday(first))],
                Every::Day => {}
            }
        }
        self
    }

    /// The day, week, month or year this many steps after the one `first` is
    /// in: its first day, and the day after it.
    fn period(&self, first: i64, step: i64) -> Option<(i64, i64)> {
        let step = step.checked_mul(self.interval)?;
        let date = Date::of(first);
        match self.every {
            Every::Day => Some((first + step, first + step + 1)),
            Every::Week => {
                let into = (weekday(first) + 7 - self.week_start) % 7;
                let start = first - i64::from(into) + step * 7;
                Some((start, start + 7))
            }
            Every::Month => {
                let months = i64::from(date.year) * 12 + i64::from(date.month) - 1 + step;
                Some((month_start(months)?, month_start(months + 1)?))
            }
            Every::Year => {
                let months = (i64::from(date.year) + step) * 12;
                Some((month_start(months)?, month_start(months + 12)?))
            }
        }
    }

    /// Whether the `BY…` parts of the rule take this day.
    fn takes(&self, day: i64) -> bool {
        let Date {
            year,
            month,
            day: of_month,
        } = Date::of(day);
        let months = i64::from(year) * 12;
        let bounds = |from, to| Some((month_start(from)?, month_start(to)?));
        let this_month = months + i64::from(month) - 1;
        let (Some((month_from, month_to)), Some((year_from, year_to))) = (
            bounds(this_month, this_month + 1),
            bounds(months, months + 12),
        ) else {
            return false;
        };
        let is = |list: &[i64], number: i64, length: i64| {
            list.is_empty() || list.contains(&number) || list.contains(&(number - length - 1))
        };
        // Whether it is the nth of its weekday in the month, or in the
        // year for a yearly rule that names no month.
        let is_nth = |which: i64| {
            if which == 0 || matches!(self.every, Every::Day | Every::Week) {
                return true;
            }
            let (from, to) = if self.every == Every::Year && self.months.is_empty() {
                (year_from, year_to)
            } else {
                (month_from, month_to)
            };
            if which > 0 {
                (day - from) / 7 + 1 == which
            } else {
                (to - 1 - day) / 7 + 1 == -which
            }
        };
        (self.months.is_empty() || self.months.contains(&month.into()))
            && is(&self.month_days, of_month.into(), month_to - month_from)
            && is(&self.year_days, day - year_from + 1, year_to - year_from)
            && (self.days.is_empty()
                || self
                    .days
                    .iter()
                    .any(|(which, name)| *name == weekday(day) && is_nth(*which)))
    }

    /// The times within `from..=to` that the rule gives to an event that is
    /// first at `first`, at most `most`. `utc` tells one of them in UTC.
    pub fn times(
        self,
        first: i64,
        from: i64,
        to: i64,
        most: usize,
        utc: &dyn Fn(i64) -> Option<i64>,
    ) -> Vec<i64> {
        let first_day = first.div_euclid(DAY);
        let rule = self.filled(first_day);
        let mut left = rule.count;
        let mut found = Vec::new();
        // Counted ones must be counted from the first; others can start near.
        let length = match rule.every {
            Every::Day => 1,
            Every::Week => 7,
            Every::Month => 31,
            Every::Year => 366,
        };
        let skipped = match left {
            Some(_) => 0,
            None => ((from - first) / DAY / (length * rule.interval) - 1).max(0),
        };
        for step in skipped.. {
            let Some((start, end)) = rule.period(first_day, step) else {
                break;
            };
            if start > to.div_euclid(DAY) {
                break;
            }
            // The first week begins with the event: BYSETPOS counts from there.
            let start = match rule.every {
                Every::Week => start.max(first_day),
                _ => start,
            };
            let days: Vec<i64> = (start..end).filter(|day| rule.takes(*day)).collect();
            let count = days.len() as i64;
            for (place, day) in (1..).zip(days) {
                let wanted = rule.places.is_empty()
                    || rule.places.contains(&place)
                    || rule.places.contains(&(place - count - 1));
                let at = day * DAY + first.rem_euclid(DAY);
                if !wanted || at < first {
                    continue;
                }
                let over = match rule.until {
                    Some(Until::Clock(last)) => at > last,
                    Some(Until::Utc(last)) => utc(at).is_none_or(|at| at > last),
                    None => false,
                };
                if over || at > to || left == Some(0) || found.len() >= most {
                    return found;
                }
                left = left.map(|left| left - 1);
                if at >= from {
                    found.push(at);
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(year: i32, month: u32, day: u32) -> i64 {
        let date = Date::new(year, month, day).unwrap();
        date.number() * DAY + 9 * 3600 + 30 * 60
    }

    fn days(rule: &str, first: i64) -> Vec<(u32, u32)> {
        let (from, to) = (at(2026, 1, 1), at(2026, 12, 31));
        let times = Rule::read(rule)
            .unwrap()
            .times(first, from, to, 1000, &Some);
        let day = |time: i64| Date::of(time.div_euclid(DAY));
        times
            .into_iter()
            .map(|time| (day(time).month, day(time).day))
            .collect()
    }

    #[test]
    fn the_rules_calendars_write_give_the_right_days() {
        assert_eq!(
            days("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4", at(2026, 12, 7)),
            [(12, 7), (12, 9), (12, 14), (12, 16)]
        );
        assert_eq!(
            days("FREQ=WEEKLY;INTERVAL=2;BYDAY=TU", at(2026, 12, 1)),
            [(12, 1), (12, 15), (12, 29)]
        );
        assert_eq!(
            days("FREQ=MONTHLY;BYDAY=-1FR;UNTIL=20260430", at(2026, 1, 30)),
            [(1, 30), (2, 27), (3, 27), (4, 24)]
        );
        // No 31st in half of the months.
        assert_eq!(days("FREQ=MONTHLY", at(2026, 1, 31)).len(), 7);
        assert_eq!(
            days("FREQ=MONTHLY;BYMONTHDAY=-1;COUNT=2", at(2026, 2, 1)),
            [(2, 28), (3, 31)]
        );
        // The last working day of the month.
        let working = "FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1;COUNT=2";
        assert_eq!(days(working, at(2026, 1, 1)), [(1, 30), (2, 27)]);
        assert_eq!(
            days("FREQ=YEARLY;BYMONTH=11;BYDAY=4TH", at(2020, 11, 26)),
            [(11, 26)]
        );
    }

    #[test]
    fn long_running_events_start_near_and_keep_their_step() {
        // Every other week since 2001, still on the same weeks.
        let since = at(2001, 1, 2);
        let found = days("FREQ=WEEKLY;INTERVAL=2", since);
        assert_eq!(found.len(), 26);
        let (month, day) = found[0];
        assert_eq!((at(2026, month, day) - since) % (14 * DAY), 0);
        // Leap days come every four years.
        assert!(days("FREQ=YEARLY", at(2024, 2, 29)).is_empty());
        assert_eq!(days("FREQ=DAILY", at(1990, 5, 1)).len(), 365);
    }

    #[test]
    fn the_end_in_utc_is_compared_in_utc() {
        let first = at(2026, 1, 1);
        let count = |zone: i64| {
            let rule = Rule::read("FREQ=DAILY;UNTIL=20260103T093000Z").unwrap();
            let utc = move |time| Some(time + zone);
            rule.times(first, first, at(2026, 12, 31), 1000, &utc).len()
        };
        assert_eq!((count(0), count(3600), count(-3600)), (3, 2, 3));
    }

    #[test]
    fn wrong_rules_and_those_it_cannot_follow_are_none() {
        for rule in [
            "",
            "FREQ",
            "FREQ=SOMETIMES",
            "FREQ=HOURLY",
            "INTERVAL=2",
            "FREQ=DAILY;INTERVAL=0",
            "FREQ=DAILY;COUNT=x",
            "FREQ=DAILY;BYHOUR=3",
            "FREQ=WEEKLY;BYDAY=XX",
            "FREQ=WEEKLY;BYDAY=\u{e9}",
            "FREQ=YEARLY;BYWEEKNO=3",
            "FREQ=YEARLY;BYMONTH=-1",
            "FREQ=MONTHLY;BYMONTHDAY=0",
        ] {
            assert!(Rule::read(rule).is_none(), "{rule}");
        }
    }
}
