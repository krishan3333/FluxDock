//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Pictures for the desktop, from a few services or from the user.
//!
//! Nothing is asked for until the user turns online wallpapers on. What they had
//! before is copied first, and is always there to go back to.

mod sources;
mod store;

use std::{
    sync::{Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use tauri::{ipc::Response, AppHandle, Manager};

pub use sources::{Picture, Section};

use crate::{
    dock::{refresh_surroundings, DockState},
    events,
    platform::{
        clock,
        file_dialog::{self, Question},
        picture::{self, Format, Source},
        screen, user,
        wallpaper::{self, Shown},
    },
    utils::{blocking, Error, Result},
};
use store::{Daily, Kept, Listed, Store};

const MINUTE: Duration = Duration::from_secs(60);
/// After not getting through, or while a game fills the screen.
const RETRY: Duration = Duration::from_secs(15 * 60);
/// Bing has a new picture at another time than midnight here.
const LOOK_AGAIN: Duration = Duration::from_secs(2 * 60 * 60);
/// A large copy to look at before putting it up.
const LARGE: u32 = 1280;

#[derive(Default)]
pub struct Wallpapers {
    /// One at a time changes the desktop, or deletes files.
    changing: Mutex<()>,
    daily: Mutex<Clock>,
    woken: Condvar,
}

/// Of the thread that puts up a new picture every day.
#[derive(Default)]
struct Clock {
    runs: bool,
    look_now: bool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn store(app: &AppHandle) -> Result<Store> {
    Store::new(app.path().app_local_data_dir()?.join("wallpapers"))
}

fn is_online(app: &AppHandle) -> Result<()> {
    let online = app.state::<DockState>().preferences().online_wallpapers;
    online
        .then_some(())
        .ok_or_else(|| Error::told("Online wallpapers are turned off"))
}

#[derive(Serialize)]
pub struct DisplayView {
    id: String,
    number: u32,
    width: i32,
    height: i32,
    /// The id of our picture on it; `None` for the user's own.
    picture: Option<String>,
}

#[derive(Serialize)]
pub struct WallpapersView {
    displays: Vec<DisplayView>,
    recent: Vec<Picture>,
    /// There is a wallpaper from before to go back to.
    original: bool,
    /// Windows changes the wallpaper by itself.
    slideshow: bool,
}

#[tauri::command(async)]
pub fn wallpapers(app: AppHandle) -> Result<WallpapersView> {
    let store = store(&app)?;
    let kept = store.kept()?;
    let shown = wallpaper::shown()?;
    let displays = screen::displays().into_iter().map(|display| {
        let shown = shown.iter().find(|shown| shown.display == display.id);
        let picture = shown.and_then(|shown| shown.picture.as_deref());
        DisplayView {
            picture: picture.and_then(|path| store.id_of(path)),
            number: display.number,
            width: display.area.width,
            height: display.area.height,
            id: display.id,
        }
    });
    Ok(WallpapersView {
        displays: displays.collect(),
        recent: kept.recent,
        original: !kept.original.is_empty(),
        slideshow: wallpaper::is_slideshow(),
    })
}

/// The size of the largest display, which pictures are asked for in.
fn largest() -> (u32, u32) {
    let sizes = screen::displays().into_iter().map(|display| size(&display));
    sizes
        .max_by_key(|(width, height)| u64::from(*width) * u64::from(*height))
        .unwrap_or((1920, 1080))
}

fn size(display: &screen::Display) -> (u32, u32) {
    let side = |side: i32| side.max(1) as u32;
    (side(display.area.width), side(display.area.height))
}

/// Days since 1970 on the user's own clock, and how much is left of this one.
fn today() -> (i64, Duration) {
    let time = user::local_time();
    let numbers: Vec<i64> = time
        .split(['-', ' ', ':', '.'])
        .filter_map(|number| number.parse().ok())
        .collect();
    let [year, month, day, hour, minute, ..] = numbers[..] else {
        return ((clock::now() / 86_400_000) as i64, LOOK_AGAIN);
    };
    let left = 24 * 60 - (hour * 60 + minute);
    (
        day_number(year, month, day),
        MINUTE * left.clamp(1, 24 * 60) as u32,
    )
}

/// Days since 1970. The year begins in March, so that a leap day comes last.
fn day_number(year: i64, month: i64, day: i64) -> i64 {
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let leap_days = year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
    year * 365 + leap_days + (month * 153 + 2) / 5 + day - 719_469
}

/// Asked for once a day, except for Bing's, which can change at any time.
fn is_fresh(listed: &Listed, section: Section, day: i64, size: (u32, u32), now: u64) -> bool {
    let age = Duration::from_millis(now.saturating_sub(listed.at));
    !listed.pictures.is_empty()
        && listed.day == day
        && listed.size == size
        && (section != Section::Today || age < LOOK_AGAIN)
}

fn list(store: &Store, section: Section) -> Result<Vec<Picture>> {
    let (day, size, now) = (today().0, largest(), clock::now());
    let known = store.listed(section);
    if is_fresh(&known, section, day, size, now) {
        return Ok(known.pictures);
    }
    let pictures = match sources::fetch(section, day, size) {
        Ok(pictures) => pictures,
        // Yesterday's are better than none.
        Err(error) if known.pictures.is_empty() => return Err(error),
        Err(error) => {
            log::info!("Kept the old list of wallpapers: {error}");
            return Ok(known.pictures);
        }
    };
    let listed = Listed {
        day,
        at: now,
        size,
        pictures,
    };
    store.list(section, &listed)?;
    Ok(listed.pictures)
}

#[tauri::command]
pub async fn wallpaper_section(app: AppHandle, section: Section) -> Result<Vec<Picture>> {
    blocking(move || {
        is_online(&app)?;
        list(&store(&app)?, section)
    })
    .await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Which {
    /// A small copy of one in a list, or a large one to look at.
    Picture { id: String, large: bool },
    /// What a display shows now.
    Desktop { display: String },
    /// The user's own, from before.
    Original,
}

/// Returns the bytes of a JPEG rather than JSON.
#[tauri::command]
pub async fn wallpaper_picture(app: AppHandle, which: Which) -> Result<Response> {
    blocking(move || {
        let store = store(&app)?;
        let small = |path: &std::path::Path| {
            let pixels = picture::read(Source::File(path), sources::SMALL.0)?;
            picture::encode(&pixels, Format::Jpeg)
        };
        let bytes = match which {
            Which::Picture { id, large } => {
                if !sources::is_safe(&id) {
                    return Err(Error::FileGone);
                }
                if large {
                    let whole = whole(&app, &store, &id)?;
                    let pixels = picture::read(Source::File(&whole), LARGE)?;
                    picture::encode(&pixels, Format::Jpeg)?
                } else {
                    store.small_or(&id, sources::SMALL.0, || {
                        // The user's own has no service to ask.
                        if let Ok(whole) = store.whole_or(&id, || Err(Error::FileGone)) {
                            return Ok(std::fs::read(whole)?);
                        }
                        is_online(&app)?;
                        sources::picture(&id, sources::SMALL, true)
                    })?
                }
            }
            Which::Desktop { display } => {
                let shown = wallpaper::shown()?;
                let shown = shown.into_iter().find(|shown| shown.display == display);
                match shown.and_then(|shown| shown.picture) {
                    Some(path) => small(&path).or_else(|error| {
                        // The file is gone, but Windows still shows it.
                        wallpaper::windows_copy().map_or(Err(error), |copy| small(&copy))
                    })?,
                    None => Vec::new(),
                }
            }
            Which::Original => {
                let original = store.kept()?.original;
                let file = original.into_iter().find_map(|own| own.file);
                match file {
                    Some(file) => small(&store.originals().join(file))?,
                    None => Vec::new(),
                }
            }
        };
        Ok(Response::new(bytes))
    })
    .await
}

fn whole(app: &AppHandle, store: &Store, id: &str) -> Result<std::path::PathBuf> {
    store.whole_or(id, || {
        is_online(app)?;
        sources::picture(id, largest(), false)
    })
}

/// Lets the user choose a picture of their own. It is not put up yet.
#[tauri::command]
pub async fn choose_wallpaper(app: AppHandle) -> Result<Option<Picture>> {
    blocking(move || {
        let chosen = file_dialog::choose(&Question {
            title: "Choose a picture for the desktop",
            kind: "Pictures",
            endings: &picture::ENDINGS,
            several: false,
        })?;
        let Some(file) = chosen.first() else {
            return Ok(None);
        };
        let store = store(&app)?;
        let picture = store.adopt(file).map_err(|error| {
            log::warn!("Could not use a picture: {error}");
            Error::told("Windows cannot read that picture")
        })?;
        let wallpapers = app.state::<Wallpapers>();
        let _one = lock(&wallpapers.changing);
        let mut kept = store.kept()?;
        kept.chosen = Some(picture.clone());
        store.keep(&kept)?;
        Ok(Some(picture))
    })
    .await
}

/// Puts a picture on one display, or on all of them.
#[tauri::command]
pub async fn set_wallpaper(app: AppHandle, id: String, display: Option<String>) -> Result<()> {
    blocking(move || {
        let wallpapers = app.state::<Wallpapers>();
        let _one = lock(&wallpapers.changing);
        put_up(&app, &store(&app)?, &id, display.as_deref(), None)
    })
    .await
}

/// Only while holding `changing`.
fn put_up(
    app: &AppHandle,
    store: &Store,
    id: &str,
    display: Option<&str>,
    daily: Option<Daily>,
) -> Result<()> {
    let picture = store.about(id).ok_or(Error::FileGone)?;
    let whole = whole(app, store, id)?;
    let now = wallpaper::shown()?;
    let displays = screen::displays();
    let wanted = now
        .iter()
        .filter(|shown| display.is_none_or(|display| shown.display == display))
        .map(|shown| {
            let own = displays.iter().find(|display| display.id == shown.display);
            let size = own.map_or_else(largest, size);
            Ok(Shown {
                display: shown.display.clone(),
                picture: Some(store.cut(id, &whole, size)?),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    if wanted.is_empty() {
        return Err(Error::told("That display is not connected any more"));
    }
    let mut kept = store.kept()?;
    store.keep_original(&now, wallpaper::is_spanned(), &mut kept)?;
    wallpaper::show(&wanted, false)?;
    kept.remember(&picture);
    kept.daily = daily.or(kept.daily);
    store.keep(&kept)?;
    settle(app, store, &kept);
    Ok(())
}

/// After a change: the dock may take its colour from the wallpaper.
fn settle(app: &AppHandle, store: &Store, kept: &Kept) {
    match wallpaper::shown() {
        Ok(now) => store.tidy(kept, &now),
        Err(error) => log::debug!("Nothing was tidied up: {error}"),
    }
    refresh_surroundings(app);
    events::wallpapers(app);
}

/// Goes back to what the user had before.
#[tauri::command]
pub async fn restore_wallpaper(app: AppHandle) -> Result<()> {
    blocking(move || {
        let wallpapers = app.state::<Wallpapers>();
        let _one = lock(&wallpapers.changing);
        let store = store(&app)?;
        let kept = store.kept()?;
        if kept.original.is_empty() {
            return Err(Error::told("This is still your own wallpaper"));
        }
        let own = kept.originals(&wallpaper::shown()?, &store.originals());
        wallpaper::show(&own, kept.spanned)?;
        settle(&app, &store, &kept);
        Ok(())
    })
    .await
}

/// The section a new picture should come from every day, if the user wants one.
fn wanted(app: &AppHandle) -> Option<Section> {
    let preferences = app.state::<DockState>().preferences();
    preferences
        .daily_wallpaper
        .filter(|_| preferences.online_wallpapers)
}

/// Looks whether it is time for a new picture. Called when the settings, the
/// clock or the day may have changed. A thread exists only while it is wanted.
pub fn follow(app: &AppHandle) {
    let wallpapers = app.state::<Wallpapers>();
    let mut clock = lock(&wallpapers.daily);
    clock.look_now = true;
    if clock.runs {
        wallpapers.woken.notify_all();
    } else if wanted(app).is_some() {
        clock.runs = true;
        let app = app.clone();
        thread::spawn(move || keep_changing(&app));
    }
}

fn keep_changing(app: &AppHandle) {
    let wallpapers = app.state::<Wallpapers>();
    loop {
        let section = {
            let mut clock = lock(&wallpapers.daily);
            clock.look_now = false;
            let wanted = wanted(app);
            clock.runs = wanted.is_some();
            match wanted {
                Some(section) => section,
                None => return,
            }
        };
        let wait = change_for_today(app, section).unwrap_or_else(|error| {
            log::info!("No new wallpaper yet: {error}");
            RETRY
        });
        let clock = lock(&wallpapers.daily);
        drop(
            wallpapers
                .woken
                .wait_timeout_while(clock, wait, |clock| !clock.look_now),
        );
    }
}

/// Puts up today's picture, once. Returns when to look again.
fn change_for_today(app: &AppHandle, section: Section) -> Result<Duration> {
    if app.state::<DockState>().may_be_in_a_game() {
        return Ok(RETRY);
    }
    let (day, left) = today();
    let tomorrow = left + MINUTE;
    let store = store(app)?;
    let is_done = |kept: &Kept| {
        let last = kept.daily.as_ref();
        last.is_some_and(|last| (last.day, last.section) == (day, section))
    };
    if is_done(&store.kept()?) {
        return Ok(tomorrow);
    }
    let pictures = list(&store, section)?;
    let first = pictures.into_iter().next().ok_or(Error::BadAnswer)?;
    let wallpapers = app.state::<Wallpapers>();
    let _one = lock(&wallpapers.changing);
    if store.kept()?.daily.is_some_and(|last| last.id == first.id) {
        return Ok(tomorrow.min(LOOK_AGAIN));
    }
    let daily = Daily {
        day,
        section,
        id: first.id.clone(),
    };
    put_up(app, &store, &first.id, None, Some(daily))?;
    Ok(tomorrow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_counted_without_gaps() {
        assert_eq!(day_number(1970, 1, 1), 0);
        assert_eq!(day_number(2000, 3, 1), 11_017);
        assert_eq!(day_number(2027, 1, 1), 20_819);
        assert_eq!(day_number(2028, 3, 1) - day_number(2028, 2, 28), 2);
        assert_eq!(day_number(2027, 3, 1) - day_number(2027, 2, 28), 1);
        let (day, left) = today();
        assert!(day > 20_000 && left <= MINUTE * 24 * 60);
    }

    #[test]
    fn lists_are_asked_for_once_a_day() {
        let size = (1920, 1080);
        let listed = Listed {
            day: 5,
            at: 1000,
            size,
            pictures: vec![Picture::default()],
        };
        let later = 1000 + LOOK_AGAIN.as_millis() as u64;
        assert!(is_fresh(&listed, Section::Calm, 5, size, later));
        assert!(!is_fresh(&listed, Section::Calm, 6, size, later));
        // Another display needs larger ones.
        assert!(!is_fresh(&listed, Section::Calm, 5, (3840, 2160), later));
        assert!(!is_fresh(&listed, Section::Today, 5, size, later));
        assert!(is_fresh(&listed, Section::Today, 5, size, later - 1));
        assert!(!is_fresh(&Listed::default(), Section::Calm, 0, (0, 0), 0));
    }
}
