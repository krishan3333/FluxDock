//! The rules of the to-do list: limits, order and when a reminder rings.

use serde::{Deserialize, Serialize};

use crate::utils::{Error, Result};

/// Same as in `src/utils/reminders.ts`.
const MOST: usize = 200;
const MOST_CHARACTERS: usize = 200;
const FURTHEST: u64 = 5 * 366 * 24 * 3_600_000;
const SNOOZE: u64 = 10 * 60_000;

/// What the clock on the wall shows, wherever that wall is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalTime {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
}

/// A time of day follows the user into another time zone; `in 20 min` does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Due {
    /// Milliseconds since 1970.
    Moment {
        at: u64,
    },
    /// Only shown on that day, without a reminder.
    Day {
        year: u16,
        month: u16,
        day: u16,
    },
    Time(LocalTime),
}

/// What the user asks for.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum When {
    /// From the moment it is added.
    After {
        seconds: u64,
    },
    Day {
        year: u16,
        month: u16,
        day: u16,
    },
    Time(LocalTime),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum TodoAction {
    Add { text: String, when: Option<When> },
    SetDone { id: u64, done: bool },
    Snooze { id: u64 },
    Remove { id: u64 },
    ClearDone,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Alarm {
    #[default]
    Waiting,
    /// Until the user answers, even after a restart.
    Ringing,
    Answered,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Todo {
    id: u64,
    text: String,
    due: Option<Due>,
    done: bool,
    #[serde(default)]
    alarm: Alarm,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TodoView {
    id: u64,
    text: String,
    due: Option<Due>,
    done: bool,
    ringing: bool,
}

impl TodoView {
    #[cfg(test)]
    pub fn ringing(&self) -> bool {
        self.ringing
    }
}

/// Oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct List(Vec<Todo>);

/// Turns a time on the clock into milliseconds since 1970, or `None` when there
/// is no such time.
pub type Clock = fn(LocalTime) -> Option<u64>;

impl Todo {
    /// When it should ring, unless it has or never will.
    fn rings_at(&self, clock: Clock) -> Option<u64> {
        if self.done || self.alarm != Alarm::Waiting {
            return None;
        }
        self.moment(clock)
    }

    fn moment(&self, clock: Clock) -> Option<u64> {
        match self.due? {
            Due::Moment { at } => Some(at),
            Due::Time(time) => clock(time),
            Due::Day { .. } => None,
        }
    }
}

fn due(when: When, now: u64, clock: Clock) -> Result<Due> {
    let known = |time| clock(time).ok_or(Error::Todo("That date or time does not exist"));
    let (due, at) = match when {
        When::After { seconds } => {
            let at = now.saturating_add(seconds.saturating_mul(1000));
            (Due::Moment { at }, at)
        }
        When::Day { year, month, day } => {
            let noon = LocalTime {
                year,
                month,
                day,
                hour: 12,
                minute: 0,
            };
            // A day is over when it is, wherever noon was.
            let end = known(noon)?.saturating_add(12 * 3_600_000);
            (Due::Day { year, month, day }, end)
        }
        When::Time(time) => (Due::Time(time), known(time)?),
    };
    if at <= now {
        return Err(Error::Todo("That time has already passed"));
    }
    if at - now > FURTHEST {
        return Err(Error::Todo("That is more than five years away"));
    }
    Ok(due)
}

impl List {
    pub fn apply(&mut self, action: TodoAction, now: u64, clock: Clock) -> Result<()> {
        match action {
            TodoAction::Add { text, when } => {
                let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
                if text.is_empty() || text.chars().count() > MOST_CHARACTERS {
                    return Err(Error::Todo("A to-do needs between 1 and 200 characters"));
                }
                if self.0.len() >= MOST {
                    return Err(Error::Todo(
                        "The to-do list is full with 200 items. Remove some first",
                    ));
                }
                let todo = Todo {
                    id: self.0.iter().map(|todo| todo.id).max().unwrap_or(0) + 1,
                    text,
                    due: when.map(|when| due(when, now, clock)).transpose()?,
                    done: false,
                    alarm: Alarm::Waiting,
                };
                self.0.push(todo);
            }
            TodoAction::SetDone { id, done } => {
                let todo = self.find(id)?;
                todo.done = done;
                // Undoing a tick must not ring for a time that is over.
                let over = todo.moment(clock).is_some_and(|at| at <= now);
                todo.alarm = if over {
                    Alarm::Answered
                } else {
                    Alarm::Waiting
                };
            }
            TodoAction::Snooze { id } => {
                let todo = self.find(id)?;
                todo.due = Some(Due::Moment { at: now + SNOOZE });
                todo.done = false;
                todo.alarm = Alarm::Waiting;
            }
            TodoAction::Remove { id } => self.0.retain(|todo| todo.id != id),
            TodoAction::ClearDone => self.0.retain(|todo| !todo.done),
        }
        Ok(())
    }

    fn find(&mut self, id: u64) -> Result<&mut Todo> {
        let todo = self.0.iter_mut().find(|todo| todo.id == id);
        todo.ok_or(Error::Todo("That to-do is no longer in the list"))
    }

    /// Rings everything whose time has come. Returns whether there was any.
    pub fn ring(&mut self, now: u64, clock: Clock) -> bool {
        let mut any = false;
        for todo in &mut self.0 {
            if todo.rings_at(clock).is_some_and(|at| at <= now) {
                todo.alarm = Alarm::Ringing;
                any = true;
            }
        }
        any
    }

    /// The next time something rings.
    pub fn next(&self, clock: Clock) -> Option<u64> {
        self.0.iter().filter_map(|todo| todo.rings_at(clock)).min()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn view(&self) -> Vec<TodoView> {
        self.0
            .iter()
            .map(|todo| TodoView {
                id: todo.id,
                text: todo.text.clone(),
                due: todo.due,
                done: todo.done,
                ringing: !todo.done && todo.alarm == Alarm::Ringing,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: u64 = 60_000;
    const HOUR: u64 = 60 * MINUTE;
    const DAY: u64 = 24 * HOUR;

    /// Every month has 31 days here, which is enough to count with.
    fn greenwich(time: LocalTime) -> Option<u64> {
        let real = (1..=12).contains(&time.month) && (1..=31).contains(&time.day);
        let days = u64::from(time.year - 2027) * 372
            + u64::from(time.month.checked_sub(1)?) * 31
            + u64::from(time.day.checked_sub(1)?);
        real.then(|| days * DAY + u64::from(time.hour) * HOUR + u64::from(time.minute) * MINUTE)
    }

    /// Two hours further east, where every time comes two hours sooner.
    fn athens(time: LocalTime) -> Option<u64> {
        greenwich(time)?.checked_sub(2 * HOUR)
    }

    fn time(day: u16, hour: u16) -> LocalTime {
        LocalTime {
            year: 2027,
            month: 1,
            day,
            hour,
            minute: 0,
        }
    }

    fn add(list: &mut List, text: &str, when: Option<When>, now: u64) -> Result<()> {
        let text = text.into();
        list.apply(TodoAction::Add { text, when }, now, greenwich)
    }

    fn ringing(list: &List) -> Vec<u64> {
        let view = list.view().into_iter();
        view.filter(|todo| todo.ringing)
            .map(|todo| todo.id)
            .collect()
    }

    #[test]
    fn rings_once_and_until_answered() {
        let mut list = List::default();
        add(&mut list, "tea", Some(When::After { seconds: 60 }), HOUR).unwrap();
        add(&mut list, "milk", None, HOUR).unwrap();
        assert_eq!(list.next(greenwich), Some(HOUR + MINUTE));
        assert!(!list.ring(HOUR + MINUTE - 1, greenwich));
        assert!(list.ring(HOUR + MINUTE, greenwich));
        // Neither again nor silenced by a clock that is set back.
        assert!(!list.ring(HOUR + MINUTE * 2, greenwich));
        assert!(!list.ring(0, greenwich));
        assert_eq!((ringing(&list), list.next(greenwich)), (vec![1], None));

        let done = TodoAction::SetDone { id: 1, done: true };
        list.apply(done, DAY, greenwich).unwrap();
        assert!(ringing(&list).is_empty());
        let undone = TodoAction::SetDone { id: 1, done: false };
        list.apply(undone, DAY, greenwich).unwrap();
        assert!(!list.ring(DAY * 2, greenwich) && ringing(&list).is_empty());
    }

    #[test]
    fn unticking_something_still_to_come_rings_later() {
        let mut list = List::default();
        add(&mut list, "call", Some(When::Time(time(2, 9))), 0).unwrap();
        for done in [true, false] {
            let action = TodoAction::SetDone { id: 1, done };
            list.apply(action, HOUR, greenwich).unwrap();
            assert_eq!(list.next(greenwich).is_none(), done);
        }
        assert!(list.ring(DAY + 9 * HOUR, greenwich));
    }

    #[test]
    fn snoozing_waits_ten_minutes_from_now() {
        let mut list = List::default();
        add(&mut list, "call", Some(When::Time(time(1, 9))), 0).unwrap();
        list.ring(DAY, greenwich);
        list.apply(TodoAction::Snooze { id: 1 }, DAY, greenwich)
            .unwrap();
        assert!(ringing(&list).is_empty());
        assert_eq!(list.next(greenwich), Some(DAY + 10 * MINUTE));
    }

    #[test]
    fn times_of_day_follow_the_time_zone_and_durations_do_not() {
        let mut list = List::default();
        add(&mut list, "call", Some(When::Time(time(1, 9))), 0).unwrap();
        assert_eq!(list.next(greenwich), Some(9 * HOUR));
        assert_eq!(list.next(athens), Some(7 * HOUR));
        assert!(!list.ring(8 * HOUR, greenwich) && list.ring(8 * HOUR, athens));
        let mut list = List::default();
        let after = When::After { seconds: 9 * 3600 };
        add(&mut list, "tea", Some(after), 0).unwrap();
        assert_eq!(list.next(greenwich), list.next(athens));
    }

    #[test]
    fn days_are_shown_but_do_not_ring() {
        let mut list = List::default();
        let day = |day| When::Day {
            year: 2027,
            month: 1,
            day,
        };
        // Until the day is over.
        add(&mut list, "rent", Some(day(1)), 23 * HOUR).unwrap();
        assert!(add(&mut list, "rent", Some(day(1)), 25 * HOUR).is_err());
        assert!(!list.ring(DAY * 9, greenwich) && list.next(greenwich).is_none());
    }

    #[test]
    fn refuses_what_makes_no_sense() {
        let mut list = List::default();
        let mut refused = |text: &str, when| add(&mut list, text, when, DAY).unwrap_err();
        for (text, when, reason) in [
            (" \n ", None, "characters"),
            (&*"é".repeat(MOST_CHARACTERS + 1), None, "characters"),
            ("a", Some(When::Time(time(1, 9))), "passed"),
            ("a", Some(When::After { seconds: 0 }), "passed"),
            ("a", Some(When::Time(time(32, 9))), "exist"),
            ("a", Some(When::After { seconds: u64::MAX }), "five years"),
        ] {
            let error = refused(text, when).to_string();
            assert!(error.contains(reason), "{error}");
        }
        assert!(list.is_empty());

        let long = "é".repeat(MOST_CHARACTERS);
        add(&mut list, &format!(" {long}\n"), None, 0).unwrap();
        assert_eq!(list.view()[0].text, long);
        for _ in 1..MOST {
            add(&mut list, "a  b", None, 0).unwrap();
        }
        let error = add(&mut list, "one more", None, 0).unwrap_err();
        assert!(error.to_string().contains("full"));
        assert_eq!(list.view()[1].text, "a b");
        let gone = TodoAction::SetDone { id: 0, done: true };
        assert!(list.apply(gone, 0, greenwich).is_err());
    }

    #[test]
    fn removing_and_clearing_leave_the_rest() {
        let mut list = List::default();
        for text in ["a", "b", "c"] {
            add(&mut list, text, None, 0).unwrap();
        }
        for action in [
            TodoAction::SetDone { id: 2, done: true },
            TodoAction::ClearDone,
            TodoAction::Remove { id: 1 },
        ] {
            list.apply(action, 0, greenwich).unwrap();
        }
        let left: Vec<_> = list.view().into_iter().map(|todo| todo.text).collect();
        assert_eq!(left, ["c"]);
    }

    #[test]
    fn speaks_the_language_of_the_interface() {
        let add: TodoAction = serde_json::from_str(
            r#"{"kind":"add","text":"a","when":{"kind":"time","year":2027,"month":1,"day":2,"hour":9,"minute":5}}"#,
        )
        .unwrap();
        let mut list = List::default();
        list.apply(add, 0, greenwich).unwrap();
        for other in [
            r#"{"kind":"add","text":"b","when":{"kind":"after","seconds":60}}"#,
            r#"{"kind":"add","text":"c","when":{"kind":"day","year":2027,"month":1,"day":2}}"#,
            r#"{"kind":"add","text":"d","when":null}"#,
            r#"{"kind":"setDone","id":4,"done":true}"#,
            r#"{"kind":"snooze","id":2}"#,
            r#"{"kind":"remove","id":3}"#,
            r#"{"kind":"clearDone"}"#,
        ] {
            let action = serde_json::from_str(other).unwrap();
            list.apply(action, 0, greenwich).unwrap();
        }
        assert_eq!(
            serde_json::to_string(&list.view()).unwrap(),
            r#"[{"id":1,"text":"a","due":{"kind":"time","year":2027,"month":1,"day":2,"hour":9,"minute":5},"done":false,"ringing":false},{"id":2,"text":"b","due":{"kind":"moment","at":600000},"done":false,"ringing":false}]"#
        );
        let saved = serde_json::to_vec(&list).unwrap();
        assert_eq!(serde_json::from_slice::<List>(&saved).unwrap(), list);
    }
}
