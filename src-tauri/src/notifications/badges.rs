//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! How many notifications of each application the user has not seen: those Windows
//! still keeps, and that came after the application was last in front. What they
//! say is never looked at.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    time::{SystemTime, UNIX_EPOCH},
};

use tauri::State;

use super::{Key, Notifications};

/// How many there are for each application, by its identifier.
pub type Counts = BTreeMap<String, usize>;

#[derive(Default)]
pub struct Badges {
    /// What each belongs to. `None` for those of nothing on the dock.
    apps: HashMap<Key, Option<String>>,
    /// When each application was in front last, as Windows counts time.
    seen: HashMap<String, i64>,
    front: Option<String>,
    sent: Counts,
}

/// Since 1601, in steps of a ten-millionth of a second.
fn now() -> i64 {
    const TO_1970: i64 = 11_644_473_600 * 10_000_000;
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    let steps = since.map_or(0, |time| time.as_nanos() / 100);
    i64::try_from(steps).unwrap_or(0) + TO_1970
}

impl Badges {
    /// Forgets those that are gone, and returns the ones not known yet.
    pub fn look(&mut self, present: Option<&HashSet<Key>>) -> Vec<Key> {
        let Some(present) = present else {
            self.apps.clear();
            return Vec::new();
        };
        self.apps.retain(|key, _| present.contains(key));
        let unknown = present.iter().filter(|key| !self.apps.contains_key(key));
        unknown.copied().collect()
    }

    pub fn add(&mut self, found: Vec<(Key, Option<String>)>) {
        self.apps.extend(found);
    }

    pub fn forget(&mut self) {
        self.apps.clear();
    }

    /// Another application is in front now, or none.
    pub fn came_forward(&mut self, app: Option<String>) {
        self.came_forward_at(app, now());
    }

    fn came_forward_at(&mut self, app: Option<String>, now: i64) {
        if app == self.front {
            return;
        }
        for app in [self.front.take(), app.clone()].into_iter().flatten() {
            self.seen.insert(app, now);
        }
        self.front = app;
    }

    fn count(&self) -> Counts {
        let mut counts = Counts::new();
        for (key, app) in &self.apps {
            let Some(app) = app.as_ref().filter(|app| self.front.as_ref() != Some(app)) else {
                continue;
            };
            if self.seen.get(app).is_none_or(|&seen| key.created > seen) {
                *counts.entry(app.clone()).or_default() += 1;
            }
        }
        counts
    }

    /// What to tell the page, if it does not know yet.
    pub fn news(&mut self) -> Option<Counts> {
        let counts = self.count();
        (counts != self.sent).then(|| {
            self.sent.clone_from(&counts);
            counts
        })
    }
}

#[tauri::command(async)]
pub fn badges(notifications: State<Notifications>) -> Counts {
    notifications.live().badges.sent.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(created: i64) -> Key {
        Key { created, id: 1 }
    }

    /// Looks at notifications of these times, each with its application.
    fn look(badges: &mut Badges, present: &[(i64, &str)]) {
        let keys = present.iter().map(|&(at, _)| key(at)).collect();
        let unknown = badges.look(Some(&keys));
        let app = |key: &Key| {
            let found = present.iter().find(|(at, _)| *at == key.created);
            found.map(|(_, app)| (*app).to_owned())
        };
        badges.add(unknown.iter().map(|key| (*key, app(key))).collect());
    }

    fn counts(badges: &Badges) -> Vec<(String, usize)> {
        badges.count().into_iter().collect()
    }

    #[test]
    fn counts_what_came_since_the_application_was_in_front() {
        let mut badges = Badges::default();
        look(&mut badges, &[(10, "chat"), (20, "chat"), (30, "mail")]);
        assert_eq!(counts(&badges), [("chat".into(), 2), ("mail".into(), 1)]);

        badges.came_forward_at(Some("chat".into()), 40);
        assert_eq!(counts(&badges), [("mail".into(), 1)]);
        // Nothing counts while it is in front, nor afterwards.
        look(&mut badges, &[(20, "chat"), (30, "mail"), (50, "chat")]);
        badges.came_forward_at(None, 60);
        assert_eq!(counts(&badges), [("mail".into(), 1)]);
        look(&mut badges, &[(50, "chat"), (70, "chat")]);
        assert_eq!(counts(&badges), [("chat".into(), 1)]);
    }

    #[test]
    fn what_was_dealt_with_in_windows_no_longer_counts() {
        let mut badges = Badges::default();
        look(&mut badges, &[(10, "chat"), (20, "mail")]);
        assert!(badges.look(Some(&[key(20)].into())).is_empty());
        assert_eq!(counts(&badges), [("mail".into(), 1)]);
        badges.look(None);
        assert!(badges.count().is_empty());
    }

    #[test]
    fn tells_only_about_changes() {
        let mut badges = Badges::default();
        assert_eq!(badges.news(), None);
        look(&mut badges, &[(10, "chat")]);
        assert_eq!(badges.news().unwrap()["chat"], 1);
        assert_eq!(badges.news(), None);
        badges.forget();
        assert!(badges.news().unwrap().is_empty());
    }

    #[test]
    fn time_is_counted_as_windows_does() {
        // The beginning of 2026.
        assert!(now() > 134_116_992_000_000_000);
    }
}
