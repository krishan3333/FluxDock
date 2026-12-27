//! What is worth showing out of everything in Windows' notification centre.

use std::collections::HashSet;

use serde::Serialize;

use crate::applications::AppIdentity;

/// The island has room for this many.
pub const LIMIT: usize = 3;
/// Enough for the one line there is room for.
const MAX_LENGTH: usize = 160;

/// Tells one notification from all others. One that a program replaces may keep
/// its number, but not its time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    /// As Windows counts time.
    pub created: i64,
    pub id: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub key: Key,
    /// `None` when nothing can be opened.
    pub app: Option<AppIdentity>,
    pub name: String,
    pub title: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NoticeView {
    /// Text, because JavaScript cannot hold the number.
    id: String,
    app: Option<String>,
    name: String,
    title: String,
    text: String,
}

impl Notice {
    /// The first text is the title.
    pub fn new(key: Key, app: Option<AppIdentity>, name: String, texts: &[String]) -> Self {
        let mut lines = texts.iter().map(|text| one_line(text));
        Self {
            key,
            app,
            name: one_line(&name),
            title: lines.next().unwrap_or_default(),
            text: lines.find(|line| !line.is_empty()).unwrap_or_default(),
        }
    }

    pub fn id(&self) -> String {
        format!("{}-{}", self.key.created, self.key.id)
    }

    pub fn view(&self) -> NoticeView {
        NoticeView {
            id: self.id(),
            app: self.app.as_ref().map(|app| app.id.clone()),
            name: self.name.clone(),
            title: self.title.clone(),
            text: self.text.clone(),
        }
    }
}

/// The first line that says something, without what would not fit anyway.
fn one_line(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty());
    line.unwrap_or_default().chars().take(MAX_LENGTH).collect()
}

/// In memory only, and only the latest few.
#[derive(Default)]
pub struct Feed {
    /// `None` until the first look that Windows allows. What is there already
    /// is old news.
    known: Option<HashSet<Key>>,
    /// Latest first.
    notices: Vec<Notice>,
}

impl Feed {
    /// Takes note of what is there now, and forgets what is not. `None` when
    /// Windows does not allow looking. Returns the new ones worth reading,
    /// latest first, and whether any were forgotten.
    pub fn look(&mut self, present: Option<HashSet<Key>>) -> (Vec<Key>, bool) {
        let before = self.notices.len();
        let is_there = |key: &Key| present.as_ref().is_some_and(|keys| keys.contains(key));
        self.notices.retain(|notice| is_there(&notice.key));
        let mut new: Vec<_> = match (&self.known, &present) {
            (Some(known), Some(present)) => present.difference(known).copied().collect(),
            _ => Vec::new(),
        };
        self.known = present;
        new.sort_unstable_by(|a, b| b.cmp(a));
        new.truncate(LIMIT);
        (new, self.notices.len() != before)
    }

    pub fn add(&mut self, new: Vec<Notice>) {
        self.notices.extend(new);
        self.notices
            .sort_by_key(|notice| std::cmp::Reverse(notice.key));
        self.notices.truncate(LIMIT);
    }

    pub fn notices(&self) -> &[Notice] {
        &self.notices
    }

    pub fn remove(&mut self, id: &str) {
        self.notices.retain(|notice| notice.id() != id);
    }

    /// They stay in Windows' own notification centre.
    pub fn clear(&mut self) {
        self.notices.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(created: i64) -> Key {
        Key { created, id: 1 }
    }

    fn notice(key: Key) -> Notice {
        Notice::new(key, None, "Mail".into(), &["Hello".into()])
    }

    /// Looks and reads, as the follower does.
    fn look(feed: &mut Feed, present: &[i64]) -> Vec<i64> {
        let (new, _) = feed.look(Some(present.iter().copied().map(key).collect()));
        feed.add(new.iter().copied().map(notice).collect());
        new.iter().map(|key| key.created).collect()
    }

    fn listed(feed: &Feed) -> Vec<i64> {
        feed.notices().iter().map(|n| n.key.created).collect()
    }

    #[test]
    fn only_what_arrives_later_is_new() {
        let mut feed = Feed::default();
        assert!(look(&mut feed, &[1, 2]).is_empty());
        assert_eq!(look(&mut feed, &[1, 2, 3]), [3]);
        assert!(look(&mut feed, &[1, 2, 3]).is_empty());
        assert_eq!(listed(&feed), [3]);
    }

    #[test]
    fn keeps_the_latest_few() {
        let mut feed = Feed::default();
        look(&mut feed, &[]);
        assert_eq!(look(&mut feed, &[1, 5, 3, 2, 4]), [5, 4, 3]);
        assert_eq!(look(&mut feed, &[1, 5, 3, 2, 4, 6]), [6]);
        assert_eq!(listed(&feed), [6, 5, 4]);
    }

    #[test]
    fn what_the_user_dealt_with_in_windows_goes_away() {
        let mut feed = Feed::default();
        look(&mut feed, &[]);
        look(&mut feed, &[1, 2]);
        assert!(feed.look(Some([key(2)].into())).1);
        assert_eq!(listed(&feed), [2]);
        assert!(!feed.look(Some([key(2)].into())).1);
    }

    #[test]
    fn permission_does_not_turn_old_ones_into_news() {
        let mut feed = Feed::default();
        assert_eq!(feed.look(None), (vec![], false));
        assert!(look(&mut feed, &[1, 2]).is_empty());
        assert_eq!(look(&mut feed, &[1, 2, 3]), [3]);
        assert_eq!(feed.look(None), (vec![], true)); // It was taken back.
        assert!(listed(&feed).is_empty());
        assert!(look(&mut feed, &[1, 2, 3, 4]).is_empty());
    }

    #[test]
    fn cleared_ones_do_not_come_back() {
        let mut feed = Feed::default();
        look(&mut feed, &[]);
        look(&mut feed, &[1, 2]);
        let id = notice(key(1)).id();
        feed.remove(&id);
        assert_eq!(listed(&feed), [2]);
        feed.clear();
        assert!(look(&mut feed, &[1, 2]).is_empty());
        assert!(listed(&feed).is_empty());
    }

    #[test]
    fn a_replaced_one_is_new_again() {
        let mut feed = Feed::default();
        look(&mut feed, &[]);
        look(&mut feed, &[1]);
        assert_eq!(look(&mut feed, &[9]), [9]);
        assert_eq!(listed(&feed), [9]);
    }

    #[test]
    fn only_one_short_line_is_kept() {
        let texts = ["Ada".into(), " \n ".into(), "\n First \nSecond".into()];
        let notice = Notice::new(key(1), None, "Chat".into(), &texts);
        assert_eq!((&*notice.title, &*notice.text), ("Ada", "First"));
        let long = Notice::new(key(1), None, String::new(), &["é".repeat(1000)]);
        assert_eq!(long.title.chars().count(), MAX_LENGTH);
        assert!(long.text.is_empty());
    }
}
