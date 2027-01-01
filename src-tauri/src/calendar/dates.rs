//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Sums with dates. A time on some clock is counted in seconds, and a day in
//! days, since 1970 on that same clock.

pub const DAY: i64 = 24 * 3600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Date {
    pub year: i32,
    /// From 1 to 12.
    pub month: u32,
    pub day: u32,
}

impl Date {
    /// `None` for days that do not exist.
    pub fn new(year: i32, month: u32, day: u32) -> Option<Self> {
        let date = Self { year, month, day };
        let exists = (1..=12).contains(&month) && Self::of(date.number()) == date;
        exists.then_some(date)
    }

    /// Days since 1970.
    pub fn number(self) -> i64 {
        // Years counted from March put the leap day last.
        let year = i64::from(self.year) - i64::from(self.month <= 2);
        let era = year.div_euclid(400);
        let of_era = year.rem_euclid(400);
        let month = (i64::from(self.month) + 9) % 12;
        let of_year = (153 * month + 2) / 5 + i64::from(self.day) - 1;
        era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
    }

    pub fn of(number: i64) -> Self {
        let days = number + 719_468;
        let era = days.div_euclid(146_097);
        let of_era = days.rem_euclid(146_097);
        let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year + year / 4 - year / 100);
        let from_march = (5 * of_year + 2) / 153;
        let month = if from_march < 10 {
            from_march + 3
        } else {
            from_march - 9
        };
        Self {
            year: (year + era * 400 + i64::from(month <= 2)) as i32,
            month: month as u32,
            day: (of_year - (153 * from_march + 2) / 5 + 1) as u32,
        }
    }
}

/// From 0 for Monday to 6 for Sunday.
pub fn weekday(number: i64) -> u8 {
    (number + 3).rem_euclid(7) as u8
}

/// The first day of a month, counted in months since the year 0.
pub fn month_start(months: i64) -> Option<i64> {
    let year = i32::try_from(months.div_euclid(12)).ok()?;
    Some(Date::new(year, months.rem_euclid(12) as u32 + 1, 1)?.number())
}

/// Reads `20270131` as a day.
pub fn read_day(text: &str) -> Option<i64> {
    let digits = |range| -> Option<u32> { digits(text.get(range)?) };
    if text.len() != 8 {
        return None;
    }
    let year = i32::try_from(digits(0..4)?).ok()?;
    Some(Date::new(year, digits(4..6)?, digits(6..8)?)?.number())
}

/// Reads `20270131T093000` as a time.
pub fn read_time(text: &str) -> Option<i64> {
    let (day, time) = text.split_once('T')?;
    if time.len() != 6 {
        return None;
    }
    let part = |range, limit| digits(time.get(range)?).filter(|value| *value < limit);
    // A leap second belongs to the minute it ends.
    let (hour, minute, second) = (part(0..2, 24)?, part(2..4, 60)?, part(4..6, 61)?);
    Some(read_day(day)? * DAY + i64::from(hour * 3600 + minute * 60 + second.min(59)))
}

fn digits(text: &str) -> Option<u32> {
    let plain = text.bytes().all(|byte| byte.is_ascii_digit());
    plain.then(|| text.parse().ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u32, day: u32) -> Date {
        Date { year, month, day }
    }

    #[test]
    fn days_count_there_and_back_over_centuries() {
        assert_eq!(date(1970, 1, 1).number(), 0);
        assert_eq!(date(2026, 12, 7).number(), 20_794);
        let (from, to) = (date(1799, 12, 25).number(), date(2101, 1, 5).number());
        for number in from..to {
            let (day, next) = (Date::of(number), Date::of(number + 1));
            assert_eq!(day.number(), number);
            assert!((next.day == day.day + 1) != (next.day == 1), "{day:?}");
        }
    }

    #[test]
    fn weekdays_match_known_dates() {
        assert_eq!(weekday(date(2026, 12, 7).number()), 0);
        assert_eq!(weekday(date(2000, 2, 29).number()), 1);
        assert_eq!(weekday(date(1969, 12, 28).number()), 6);
    }

    #[test]
    fn only_times_that_exist_are_read() {
        assert_eq!(read_day("20270101"), Some(date(2027, 1, 1).number()));
        assert_eq!(read_time("19700102T010203"), Some(DAY + 3600 + 2 * 60 + 3));
        for wrong in [
            "",
            "2027011",
            "20270229",
            "20271301",
            "20270100",
            "2027+101",
            "\u{e9}\u{e9}\u{e9}\u{e9}",
        ] {
            assert_eq!(read_day(wrong), None, "{wrong}");
        }
        for wrong in [
            "20270101",
            "20270101T24",
            "20270101T240000",
            "20270101T006000",
            "20270101T00000\u{e9}",
        ] {
            assert_eq!(read_time(wrong), None, "{wrong}");
        }
    }
}
