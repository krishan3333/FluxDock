//! One encrypted file for each month, so that only the current one is written
//! again and again, and old ones simply go.

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use super::history::{Day, Month, MonthKey};
use crate::{
    platform::secret,
    utils::{Error, Result},
};

/// At most so much is lost when the power fails.
const SAVE_EVERY: Duration = Duration::from_secs(120);
/// The date is believed once so many of the last four weeks' days were counted.
/// A computer that starts with a wrong one would otherwise lose everything.
const SURE: usize = 3;
const WEEKS: Day = 28;

/// The month that is being counted.
struct Open {
    key: MonthKey,
    month: Month,
    /// Its file is there but could not be read just now, so this holds only what
    /// was counted since.
    unread: bool,
    dirty: bool,
    saved: Instant,
}

pub struct Store {
    folder: PathBuf,
    open: Option<Open>,
    /// How often everything was deleted.
    pub deleted: u32,
}

impl Store {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            open: None,
            deleted: 0,
        }
    }

    fn path(&self, key: MonthKey) -> PathBuf {
        self.folder
            .join(format!("{}-{:02}.bin", key.year, key.month))
    }

    /// Changes what was counted on a day.
    pub fn change(&mut self, day: Day, edit: impl FnOnce(&mut Month)) {
        let key = MonthKey::of(day);
        if self.open.as_ref().is_some_and(|open| open.key != key) {
            self.close();
        }
        let path = self.path(key);
        let open = self.open.get_or_insert_with(|| {
            let (month, unread) = match read(&path) {
                Ok(month) => (month, false),
                Err(error) => {
                    log::warn!("Could not read the screen time: {error}");
                    (Month::default(), true)
                }
            };
            Open {
                key,
                month,
                unread,
                dirty: false,
                saved: Instant::now(),
            }
        });
        edit(&mut open.month);
        open.dirty = true;
        if open.saved.elapsed() >= SAVE_EVERY {
            self.save();
        }
    }

    /// Writes what is new. What fails is tried again the next time.
    pub fn save(&mut self) {
        let Some(mut open) = self.open.take() else {
            return;
        };
        let path = self.path(open.key);
        if open.dirty {
            open.saved = Instant::now();
            match write_open(&path, &mut open) {
                Ok(()) => open.dirty = false,
                Err(error) => log::error!("Could not save the screen time: {error}"),
            }
        }
        self.open = Some(open);
    }

    /// Saves, and keeps nothing in memory.
    pub fn close(&mut self) {
        self.save();
        self.open = None;
    }

    /// The months that have some of these days, and whether any could not be read.
    pub fn months(&self, from: Day, to: Day) -> (Vec<Month>, bool) {
        let mut found = Vec::new();
        let mut trouble = false;
        for key in self.keys() {
            if key.last_day() < from || key.first_day() > to {
                continue;
            }
            match self.month(key) {
                Ok(month) => found.push(month),
                Err(error) => {
                    log::warn!("Could not read the screen time: {error}");
                    trouble = true;
                }
            }
        }
        (found, trouble)
    }

    fn month(&self, key: MonthKey) -> Result<Month> {
        match self.open.as_ref().filter(|open| open.key == key) {
            Some(open) if open.unread => {
                let mut month = read(&self.path(key))?;
                month.add_up(open.month.clone());
                Ok(month)
            }
            Some(open) => Ok(open.month.clone()),
            None => read(&self.path(key)),
        }
    }

    /// Every month there is, in order.
    fn keys(&self) -> Vec<MonthKey> {
        let key = |path: PathBuf| {
            let (year, month) = path
                .file_name()?
                .to_str()?
                .strip_suffix(".bin")?
                .split_once('-')?;
            let month = month
                .parse()
                .ok()
                .filter(|month| (1..=12).contains(month))?;
            Some(MonthKey {
                year: year.parse().ok()?,
                month,
            })
        };
        let files = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let mut keys: Vec<_> = files.filter_map(|file| key(file.path())).collect();
        keys.extend(self.open.as_ref().map(|open| open.key));
        keys.sort();
        keys.dedup();
        keys
    }

    /// The first day of all that are kept, up to `today`.
    pub fn first_day(&self, today: Day) -> Option<Day> {
        self.keys().into_iter().find_map(|key| {
            let month = self.month(key).ok()?;
            let first = month.days().next().filter(|day| *day <= today);
            first
        })
    }

    pub fn is_empty(&self) -> bool {
        self.keys().is_empty()
    }

    /// Lets go of everything older than the last `keep` days.
    pub fn forget_old(&mut self, today: Day, keep: Day) {
        let (recent, _) = self.months(today - WEEKS + 1, today);
        let days = recent.iter().flat_map(Month::days);
        if days
            .filter(|day| (today - WEEKS + 1..=today).contains(day))
            .count()
            < SURE
        {
            return;
        }
        let first = today - keep + 1;
        for key in self.keys() {
            if key.first_day() >= first {
                break;
            }
            if let Err(error) = self.forget_in(key, first) {
                log::warn!("Could not delete old screen time: {error}");
            }
        }
    }

    fn forget_in(&mut self, key: MonthKey, first: Day) -> Result<()> {
        if let Some(open) = self.open.as_mut().filter(|open| open.key == key) {
            open.dirty |= open.month.forget_before(first);
            return Ok(());
        }
        let path = self.path(key);
        if key.last_day() >= first {
            let mut month = read(&path)?;
            if !month.forget_before(first) {
                return Ok(());
            }
            if !month.is_empty() {
                return write(&path, &month);
            }
        }
        Ok(fs::remove_file(path)?)
    }

    /// Also what could not be read.
    pub fn delete(&mut self) -> Result<()> {
        self.deleted += 1;
        self.open = None;
        match fs::remove_dir_all(&self.folder) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                log::error!("Could not delete the screen time: {error}");
                Err(Error::Explained(
                    "Some of it is in use and could not be deleted. Try again in a moment",
                ))
            }
            _ => Ok(()),
        }
    }
}

fn write_open(path: &Path, open: &mut Open) -> Result<()> {
    if open.unread {
        let mut month = read(path)?;
        month.add_up(std::mem::take(&mut open.month));
        open.month = month;
        open.unread = false;
    }
    write(path, &open.month)
}

/// Nothing when there is no such file. One that is damaged, or belongs to
/// another account, stays so and is set aside.
fn read(path: &Path) -> Result<Month> {
    let data = match fs::read(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Month::default()),
        data => data?,
    };
    let month = secret::unprotect(&data).and_then(|data| Ok(serde_json::from_slice(&data)?));
    month.or_else(|error| {
        log::error!("The screen time of a month is damaged and is set aside: {error}");
        fs::rename(path, path.with_extension("damaged"))?;
        Ok(Month::default())
    })
}

/// Writes to a temporary file first so a crash cannot truncate the original.
fn write(path: &Path, month: &Month) -> Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension("tmp");
    let mut file = fs::File::create(&temporary)?;
    file.write_all(&secret::protect(&serde_json::to_vec(month)?)?)?;
    file.sync_all()?;
    drop(file);
    Ok(fs::rename(&temporary, path)?)
}

#[cfg(test)]
mod tests {
    use std::os::windows::fs::OpenOptionsExt;

    use super::{
        super::history::{day_number, tests::app, History},
        *,
    };

    fn store(name: &str) -> Store {
        let name = format!("fluxdock-test-{}-screen-time-{name}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        Store::new(folder)
    }

    fn count(store: &mut Store, days: impl Iterator<Item = Day>) {
        for day in days {
            store.change(day, |month| month.add_front(day, 9, &app("Editor"), 10));
        }
    }

    fn total(store: &Store, from: Day, to: Day) -> u64 {
        History::new(store.months(from, to).0).total((from, to))
    }

    fn first_of(year: i64, month: u8) -> Day {
        day_number(year, month, 1)
    }

    #[test]
    fn is_kept_encrypted_and_by_month() {
        let mut one = store("kept");
        let day = day_number(2027, 1, 31);
        count(&mut one, day..day + 2);
        one.close();
        let mut names: Vec<_> = fs::read_dir(&one.folder)
            .unwrap()
            .map(|file| file.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["2027-01.bin", "2027-02.bin"]);
        let data = fs::read(one.folder.join("2027-01.bin")).unwrap();
        assert!(!data.windows(6).any(|part| part == b"Editor"));

        let mut again = Store::new(one.folder.clone());
        count(&mut again, day..day + 1);
        assert_eq!(total(&again, day, day + 1), 30);
        assert_eq!(again.first_day(day + 5), Some(day));
        again.delete().unwrap();
        assert!(again.is_empty() && !again.folder.exists());
        assert!(again.delete().is_ok());
    }

    #[test]
    fn old_days_are_forgotten_once_the_date_is_sure() {
        let mut store = store("old");
        let today = day_number(2027, 3, 10);
        count(&mut store, first_of(2026, 12)..today - 60);
        // As if the computer had just started with a date in the future.
        store.forget_old(today, 14);
        assert_eq!(store.first_day(today), Some(first_of(2026, 12)));
        count(&mut store, today - 20..today + 1);
        store.forget_old(today, 14);
        assert_eq!(store.first_day(today), Some(today - 13));
        assert_eq!(total(&store, 0, today), 140);
        store.close();
        // January is gone altogether, and February was trimmed.
        assert!(!store.folder.join("2026-12.bin").exists());
        assert!(!store.folder.join("2027-01.bin").exists());
        assert_eq!(total(&store, 0, today), 140);
        store.delete().unwrap();
    }

    #[test]
    fn a_file_in_use_is_never_written_over() {
        let mut store = store("held");
        let day = day_number(2027, 1, 5);
        count(&mut store, day..day + 1);
        store.close();
        let path = store.path(MonthKey::of(day));
        let mut options = fs::OpenOptions::new();
        let held = options.read(true).share_mode(0).open(&path).unwrap();
        count(&mut store, day..day + 1);
        store.save();
        assert!(store.months(day, day).1);
        assert!(store.delete().is_err());
        count(&mut store, day..day + 1);
        drop(held);
        assert_eq!(total(&store, day, day), 20);
        store.close();
        assert_eq!(total(&store, day, day), 20);
        store.delete().unwrap();
    }

    #[test]
    fn a_damaged_month_is_set_aside_and_deleted_with_the_rest() {
        let mut store = store("damaged");
        let day = day_number(2027, 1, 5);
        fs::create_dir_all(&store.folder).unwrap();
        fs::write(store.path(MonthKey::of(day)), "nonsense").unwrap();
        count(&mut store, day..day + 1);
        store.close();
        assert_eq!(total(&store, day, day), 10);
        assert!(store.folder.join("2027-01.damaged").exists());
        store.delete().unwrap();
        assert!(!store.folder.exists());
    }
}
