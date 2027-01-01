//! New Windows notifications, for the Dynamic Island. Off until the user turns
//! it on.
//!
//! Windows does not announce them to programs without a package, so while this
//! is on and the dock can be seen, a thread looks every few seconds. The latest
//! few are kept in memory and nowhere else, and are never logged.

pub mod badges;
mod feed;

use std::{
    collections::{HashMap, HashSet},
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Mutex, MutexGuard, PoisonError,
    },
    thread,
    time::Duration,
};

use serde::Serialize;
use tauri::{AppHandle, Manager};

pub use badges::Counts;
pub use feed::{Key, Notice, NoticeView};

use crate::{
    applications::AppIdentity,
    dock::DockState,
    events,
    platform::{
        apps_folder,
        notifications::{self as native, Found, Reader},
    },
    utils::{Error, Result},
};
use badges::Badges;
use feed::Feed;

/// How often to look.
const EVERY: Duration = Duration::from_secs(3);
/// Older ones, such as those from during a game, are listed but not announced.
const FRESH: Duration = Duration::from_secs(10);

/// Whether Windows lets the dock read notifications.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Access {
    Allowed,
    /// Windows has yet to ask the user.
    Undecided,
    Denied,
    /// The user turned off all notifications in Windows.
    Off,
}

#[derive(Clone, Serialize)]
pub struct NoticesView {
    /// Latest first.
    notices: Vec<NoticeView>,
    /// The first one is worth showing by itself.
    news: bool,
    /// Grows with every change. Events from different threads can overtake each
    /// other on their way, and an older one must not undo a newer one.
    revision: u64,
}

#[derive(Default)]
pub struct Notifications(Mutex<Live>);

#[derive(Default)]
struct Live {
    follower: Option<Follower>,
    /// Tells a follower that was turned off from its successor.
    session: u64,
    /// Of the last change that was sent. Never starts over.
    revision: u64,
    badges: Badges,
}

struct Follower {
    feed: Feed,
    looking: bool,
    /// Whether to look; it ends when this is gone.
    look: Sender<bool>,
}

/// Follows the preferences and whether the dock can be seen.
pub fn refresh(app: &AppHandle) {
    app.state::<Notifications>().set(app, || {
        let state = app.state::<DockState>();
        let island = state.preferences().island;
        let looking = state.is_visible() && !state.is_fullscreen();
        (island.enabled && island.notifications, looking)
    });
}

/// Tells which application is in front now.
pub fn came_forward(app: &AppHandle, id: Option<String>) {
    let notifications = app.state::<Notifications>();
    let mut live = notifications.live();
    live.badges.came_forward(id);
    live.publish_badges(app);
}

impl Notifications {
    fn live(&self) -> MutexGuard<'_, Live> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Turning it off forgets everything. `wanted` tells whether it is on and
    /// whether to look. It is asked here, one caller at a time, so that an older
    /// answer cannot turn it on again after the user turned it off.
    fn set(&self, app: &AppHandle, wanted: impl FnOnce() -> (bool, bool)) {
        let mut live = self.live();
        let (on, looking) = wanted();
        if on && live.follower.is_none() {
            live.session += 1;
            match follow(app, live.session) {
                Ok(look) => {
                    live.follower = Some(Follower {
                        feed: Feed::default(),
                        looking: false,
                        look,
                    });
                }
                Err(error) => return log::error!("Could not follow notifications: {error}"),
            }
        } else if !on && live.follower.take().is_some() {
            live.publish(app, false);
        }
        if live.follower.is_none() || !app.state::<DockState>().preferences().badges {
            live.badges.forget();
            live.publish_badges(app);
        }
        if let Some(follower) = &mut live.follower {
            if follower.looking != looking {
                follower.looking = looking;
                let _ = follower.look.send(looking);
            }
        }
    }

    pub fn view(&self) -> NoticesView {
        self.live().view(false)
    }

    /// The application of a listed one, for its icon.
    pub fn app(&self, id: &str) -> Result<AppIdentity> {
        let live = self.live();
        let mut apps = live.notices().iter().filter_map(|n| n.app.as_ref());
        let app = apps.find(|app| app.id == id);
        app.cloned().ok_or(Error::UnknownApp)
    }

    /// What a notification came from, if that can be opened.
    pub fn sender(&self, id: &str) -> Result<Option<AppIdentity>> {
        let live = self.live();
        let notice = live.notices().iter().find(|notice| notice.id() == id);
        Ok(notice.ok_or(Error::NoticeGone)?.app.clone())
    }

    pub fn remove(&self, app: &AppHandle, id: &str) {
        self.edit(app, |feed| feed.remove(id));
    }

    pub fn clear(&self, app: &AppHandle) {
        self.edit(app, Feed::clear);
    }

    fn edit(&self, app: &AppHandle, edit: impl FnOnce(&mut Feed)) {
        let mut live = self.live();
        if let Some(follower) = &mut live.follower {
            edit(&mut follower.feed);
            live.publish(app, false);
        }
    }

    /// Does something with the feed, unless it was turned off meanwhile.
    fn during<T>(&self, session: u64, action: impl FnOnce(&mut Live) -> T) -> Option<T> {
        let mut live = self.live();
        (live.session == session && live.follower.is_some()).then(|| action(&mut live))
    }
}

impl Live {
    fn notices(&self) -> &[Notice] {
        let feed = self.follower.as_ref().map(|follower| &follower.feed);
        feed.map_or(&[], Feed::notices)
    }

    fn view(&self, news: bool) -> NoticesView {
        NoticesView {
            notices: self.notices().iter().map(Notice::view).collect(),
            news,
            revision: self.revision,
        }
    }

    fn change(&mut self, news: bool) -> NoticesView {
        self.revision += 1;
        self.view(news)
    }

    fn publish_badges(&mut self, app: &AppHandle) {
        if let Some(counts) = self.badges.news() {
            events::badges(app, &counts);
        }
    }

    /// Only with the lock held, so that numbers and contents belong together.
    fn publish(&mut self, app: &AppHandle, news: bool) {
        events::notifications(app, &self.change(news));
    }
}

fn follow(app: &AppHandle, session: u64) -> Result<Sender<bool>> {
    let (sender, receiver) = mpsc::channel();
    let app = app.clone();
    thread::Builder::new()
        .name("notifications".into())
        .spawn(move || match Reader::new() {
            Ok(reader) => run(&app, session, &reader, &receiver),
            Err(error) => log::warn!("Notifications cannot be read: {error}"),
        })?;
    Ok(sender)
}

fn run(app: &AppHandle, session: u64, reader: &Reader, receiver: &Receiver<bool>) {
    let mut looking = false;
    let mut failing = false;
    loop {
        // Without a limit nothing happens at all until the dock is back.
        let message = if looking {
            receiver.recv_timeout(EVERY)
        } else {
            receiver.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match message {
            Ok(now) => looking = now,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if !looking {
            continue;
        }
        match look(app, session, reader) {
            Ok(()) => failing = false,
            Err(error) if !failing => {
                failing = true; // Said once, not every time.
                log::warn!("Could not look for notifications: {error}");
            }
            Err(_) => {}
        }
    }
}

fn look(app: &AppHandle, session: u64, reader: &Reader) -> Result<()> {
    let found = reader.list()?;
    let present: Option<HashSet<Key>> = found
        .as_ref()
        .map(|found| found.iter().map(|found| found.key).collect());
    if app.state::<DockState>().preferences().badges {
        count(app, session, found.as_deref(), present.as_ref());
    }
    let notifications = app.state::<Notifications>();
    let looked = notifications.during(session, |live| {
        let feed = live.follower.as_mut().map(|follower| &mut follower.feed);
        feed.map(|feed| feed.look(present)).unwrap_or_default()
    });
    let Some((new, forgotten)) = looked.filter(|(new, gone)| *gone || !new.is_empty()) else {
        return Ok(());
    };
    // Not held while reading, because the shell can be slow.
    let new: Vec<_> = found
        .iter()
        .flatten()
        .filter(|found| new.contains(&found.key))
        .collect();
    let fresh = new.iter().any(|found| found.age() <= FRESH);
    let read: Vec<Notice> = new.iter().map(|found| found.read()).collect();
    let news = fresh && !app.state::<DockState>().is_fullscreen() && !native::is_quiet();
    if forgotten || !read.is_empty() {
        notifications.during(session, |live| {
            if let Some(follower) = &mut live.follower {
                follower.feed.add(read);
            }
            live.publish(app, news);
        });
    }
    Ok(())
}

/// Finds out which applications the new ones belong to.
fn count(app: &AppHandle, session: u64, found: Option<&[Found]>, present: Option<&HashSet<Key>>) {
    let notifications = app.state::<Notifications>();
    let unknown = notifications.during(session, |live| live.badges.look(present));
    let unknown: HashSet<Key> = unknown.unwrap_or_default().into_iter().collect();
    // Many may come from the same program, and the shell can be slow.
    let mut apps: HashMap<String, Option<String>> = HashMap::new();
    let mut of = |found: &Found| {
        let sender = found.sender()?;
        let app = apps
            .entry(sender)
            .or_insert_with_key(|sender| apps_folder::find(sender).map(|app| app.id));
        app.clone()
    };
    let read = found
        .unwrap_or_default()
        .iter()
        .filter(|found| unknown.contains(&found.key))
        .map(|found| (found.key, of(found)))
        .collect();
    notifications.during(session, |live| {
        // It may have been turned off meanwhile.
        if app.state::<DockState>().preferences().badges {
            live.badges.add(read);
        }
        live.publish_badges(app);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn_on(notifications: &Notifications) -> u64 {
        let mut live = notifications.live();
        live.session += 1;
        live.follower = Some(Follower {
            feed: Feed::default(),
            looking: true,
            look: mpsc::channel().0,
        });
        live.session
    }

    /// What a follower does once it has read something.
    fn arrive(notifications: &Notifications, session: u64) -> Option<NoticesView> {
        let key = Key { created: 1, id: 1 };
        let notice = Notice::new(key, None, "Mail".into(), &["Hello".into()]);
        notifications.during(session, |live| {
            live.follower.as_mut().unwrap().feed.add(vec![notice]);
            live.change(true)
        })
    }

    #[test]
    fn nothing_is_sent_after_it_was_turned_off() {
        let notifications = Notifications::default();
        let session = turn_on(&notifications);
        let sent = arrive(&notifications, session).unwrap();
        assert_eq!(sent.notices.len(), 1);

        notifications.live().follower = None;
        let off = notifications.live().change(false);
        assert!(off.notices.is_empty());
        assert!(off.revision > sent.revision);
        assert!(arrive(&notifications, session).is_none());

        // Nor may the old follower speak for its successor.
        let next = turn_on(&notifications);
        assert!(arrive(&notifications, session).is_none());
        assert!(notifications.view().notices.is_empty());
        assert!(arrive(&notifications, next).unwrap().revision > off.revision);
    }
}
