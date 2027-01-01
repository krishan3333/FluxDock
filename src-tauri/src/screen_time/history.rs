//! What is kept: for each day how long every application was in front, hour by
//! hour, and how long it ran behind others. No titles, no addresses.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::applications::AppIdentity;

/// Days since 1 January 1970, by the user's own calendar.
pub type Day = i64;

/// The days from one to another, both included.
pub type Span = (Day, Day);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MonthKey {
    pub year: i64,
    pub month: u8,
}

impl MonthKey {
    pub fn of(day: Day) -> Self {
        // The calendar of 400 years repeats itself. Counted from 1 March, leap
        // days come last in their year.
        let shifted = day + 719_468;
        let era = shifted.div_euclid(146_097);
        let of_era = shifted.rem_euclid(146_097);
        let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year + year / 4 - year / 100);
        let month = (5 * of_year + 2) / 153;
        let month = if month < 10 { month + 3 } else { month - 9 };
        Self {
            year: year + era * 400 + i64::from(month <= 2),
            month: month as u8,
        }
    }

    #[cfg(test)]
    fn previous(self) -> Self {
        Self::of(self.first_day() - 1)
    }

    pub fn first_day(self) -> Day {
        day_number(self.year, self.month, 1)
    }

    pub fn last_day(self) -> Day {
        let next = Self::of(self.first_day() + 31);
        next.first_day() - 1
    }
}

pub fn day_number(year: i64, month: u8, day: u8) -> Day {
    let month = i64::from(month);
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + i64::from(day) - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// Milliseconds of one day.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Used {
    /// In front, by the hour of the clock.
    pub front: BTreeMap<u8, u32>,
    /// Running while something else was in front.
    pub behind: u32,
}

impl Used {
    fn in_front(&self) -> u64 {
        self.front.values().copied().map(u64::from).sum()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Known {
    #[serde(flatten)]
    pub app: AppIdentity,
    /// By which it is found in the background.
    pub file: Option<String>,
}

/// One file's worth. Applications are known by their names, because many are in
/// another folder after every update.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Month {
    days: BTreeMap<Day, BTreeMap<String, Used>>,
    apps: BTreeMap<String, Known>,
}

impl Month {
    fn used(&mut self, day: Day, known: &Known) -> &mut Used {
        let name = &known.app.name;
        if self.apps.get(name) != Some(known) {
            self.apps.insert(name.clone(), known.clone());
        }
        let apps = self.days.entry(day).or_default();
        apps.entry(name.clone()).or_default()
    }

    pub fn add_front(&mut self, day: Day, hour: u8, known: &Known, time: u32) {
        *self.used(day, known).front.entry(hour).or_default() += time;
    }

    pub fn add_behind(&mut self, day: Day, known: &Known, time: u32) {
        self.used(day, known).behind += time;
    }

    pub fn is_empty(&self) -> bool {
        self.days.is_empty()
    }

    pub fn days(&self) -> impl Iterator<Item = Day> + '_ {
        self.days.keys().copied()
    }

    pub fn apps(&self) -> impl Iterator<Item = &Known> {
        self.apps.values()
    }

    /// Returns whether there were any.
    pub fn forget_before(&mut self, day: Day) -> bool {
        let count = self.days.len();
        self.days.retain(|other, _| *other >= day);
        let days = &self.days;
        self.apps
            .retain(|name, _| days.values().any(|apps| apps.contains_key(name)));
        self.days.len() != count
    }

    /// Takes in what was counted at other times.
    pub fn add_up(&mut self, other: Self) {
        for (day, apps) in other.days {
            let days = self.days.entry(day).or_default();
            for (name, used) in apps {
                let sum = days.entry(name).or_default();
                sum.behind += used.behind;
                for (hour, time) in used.front {
                    *sum.front.entry(hour).or_default() += time;
                }
            }
        }
        self.apps.extend(other.apps);
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct HourTime {
    pub time: u64,
    /// The one used most in that hour.
    pub app: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DayTime {
    pub day: Day,
    pub time: u64,
    pub app: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AppTime {
    pub id: String,
    pub name: String,
    pub front: u64,
    pub behind: u64,
}

/// Any number of months, to look at.
#[derive(Default)]
pub struct History(Vec<Month>);

impl History {
    pub fn new(months: Vec<Month>) -> Self {
        Self(months)
    }

    fn days(&self, (from, to): Span) -> impl Iterator<Item = (Day, &BTreeMap<String, Used>)> {
        let months = self.0.iter();
        // Not `range`, which panics when the end comes before the start.
        let days = months.flat_map(|month| month.days.iter().map(|(day, apps)| (*day, apps)));
        days.filter(move |(day, _)| (from..=to).contains(day))
    }

    pub fn total(&self, span: Span) -> u64 {
        let apps = self.days(span).flat_map(|(_, apps)| apps.values());
        apps.map(Used::in_front).sum()
    }

    /// Only days on which something was counted.
    pub fn each_day(&self, span: Span) -> Vec<DayTime> {
        let mut days: Vec<_> = self
            .days(span)
            .map(|(day, apps)| {
                let times = || apps.iter().map(|(name, used)| (name, used.in_front()));
                DayTime {
                    day,
                    time: times().map(|(_, time)| time).sum(),
                    app: most(times()),
                }
            })
            .collect();
        days.sort_by_key(|day| day.day);
        days
    }

    pub fn each_hour(&self, day: Day) -> Vec<HourTime> {
        (0..24)
            .map(|hour| {
                let apps = self.days((day, day)).flat_map(|(_, apps)| apps);
                let times: Vec<_> = apps
                    .filter_map(|(name, used)| Some((name, u64::from(*used.front.get(&hour)?))))
                    .collect();
                HourTime {
                    time: times.iter().map(|(_, time)| time).sum(),
                    app: most(times.into_iter()),
                }
            })
            .collect()
    }

    /// The most used first.
    pub fn each_app(&self, span: Span) -> Vec<(Known, AppTime)> {
        let mut sums: HashMap<&str, (u64, u64)> = HashMap::new();
        for (name, used) in self.days(span).flat_map(|(_, apps)| apps) {
            let (front, behind) = sums.entry(name).or_default();
            *front += used.in_front();
            *behind += u64::from(used.behind);
        }
        let mut apps: Vec<_> = sums
            .into_iter()
            .filter_map(|(name, (front, behind))| {
                // Where it was last is where its icon is most likely to be.
                let known = self.0.iter().rev().find_map(|month| month.apps.get(name))?;
                let time = AppTime {
                    id: known.app.id.clone(),
                    name: name.to_owned(),
                    front,
                    behind,
                };
                Some((known.clone(), time))
            })
            .collect();
        apps.sort_by(|(_, a), (_, b)| {
            (b.front, b.behind)
                .cmp(&(a.front, a.behind))
                .then_with(|| a.name.cmp(&b.name))
        });
        apps
    }
}

fn most<'a>(times: impl Iterator<Item = (&'a String, u64)>) -> Option<String> {
    let longest = times
        .filter(|(_, time)| *time > 0)
        .max_by_key(|(_, time)| *time);
    longest.map(|(name, _)| name.clone())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::applications::LaunchTarget;

    pub fn app(name: &str) -> Known {
        Known {
            app: AppIdentity {
                id: format!("exe:c:\\{name}.exe"),
                name: name.into(),
                target: LaunchTarget::Executable(format!("C:\\{name}.exe").into()),
            },
            file: Some(format!("{name}.exe")),
        }
    }

    #[test]
    fn days_and_months_follow_the_calendar() {
        assert_eq!(day_number(1970, 1, 1), 0);
        assert_eq!(day_number(2027, 1, 1), 20_819);
        let february = MonthKey::of(day_number(2028, 2, 29));
        assert_eq!((february.year, february.month), (2028, 2));
        assert_eq!(february.last_day(), day_number(2028, 2, 29));
        assert_eq!(february.previous().last_day(), day_number(2028, 1, 31));
        let mut before = MonthKey::of(-1);
        assert_eq!((before.year, before.month), (1969, 12));
        for day in 0..80_000 {
            let month = MonthKey::of(day);
            assert!(month.first_day() <= day && day <= month.last_day());
            assert!(month == before || month.previous() == before);
            before = month;
        }
    }

    #[test]
    fn time_adds_up_by_hour_day_and_application() {
        let mut month = Month::default();
        month.add_front(10, 9, &app("Editor"), 50);
        month.add_front(10, 9, &app("Chat"), 20);
        month.add_front(10, 14, &app("Chat"), 40);
        month.add_front(11, 0, &app("Editor"), 5);
        month.add_behind(10, &app("Chat"), 50);
        month.add_behind(11, &app("Music"), 5);
        let history = History::new(vec![month]);
        assert_eq!(history.total((10, 10)), 110);
        assert_eq!(history.total((9, 11)), 115);
        assert_eq!(history.total((11, 9)), 0);
        let hours = history.each_hour(10);
        assert_eq!((hours.len(), hours[9].time, hours[14].time), (24, 70, 40));
        assert_eq!(hours[9].app.as_deref(), Some("Editor"));
        assert_eq!(hours[10], HourTime::default());
        let days = history.each_day((1, 20));
        assert_eq!((days[0].day, days[0].time, days[1].time), (10, 110, 5));
        assert_eq!(days[0].app.as_deref(), Some("Chat"));
        let apps = history.each_app((10, 11));
        let times: Vec<_> = apps
            .iter()
            .map(|(_, app)| (app.name.as_str(), app.front, app.behind))
            .collect();
        assert_eq!(
            times,
            [("Chat", 60, 50), ("Editor", 55, 0), ("Music", 0, 5)]
        );
    }

    #[test]
    fn an_application_that_moved_is_the_same_one() {
        let mut month = Month::default();
        month.add_front(10, 9, &app("Chat"), 1);
        let mut moved = app("Chat");
        moved.app.id = "exe:c:\\new\\chat.exe".into();
        month.add_front(11, 9, &moved, 1);
        let apps = History::new(vec![month]).each_app((10, 11));
        assert_eq!((apps.len(), apps[0].1.front), (1, 2));
        assert_eq!(apps[0].1.id, moved.app.id);
    }

    #[test]
    fn old_days_go_and_so_do_applications_nobody_used_since() {
        let mut month = Month::default();
        month.add_front(10, 9, &app("Old"), 1);
        month.add_front(12, 9, &app("New"), 1);
        assert!(month.forget_before(11));
        assert!(!month.forget_before(11));
        assert_eq!(month.days().collect::<Vec<_>>(), [12]);
        assert_eq!(month.apps().count(), 1);
        month.add_up({
            let mut other = Month::default();
            other.add_front(12, 9, &app("New"), 2);
            other.add_behind(12, &app("Other"), 3);
            other
        });
        assert_eq!(History::new(vec![month]).total((12, 12)), 3);
    }
}
