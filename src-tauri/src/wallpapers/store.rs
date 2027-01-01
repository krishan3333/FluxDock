//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! What is kept on disk: lists, pictures, and copies of the user's own wallpaper.
//! Everything is in one folder of our own, and its size has a limit.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use serde::{de::DeserializeOwned, Deserialize, Serialize};

use super::sources::{is_safe, Picture, Section};
use crate::{
    platform::{
        clock,
        drop_target::same_path,
        picture::{self, Format, Source},
        wallpaper::{self, Shown},
    },
    utils::{files::replace, Error, Result},
};

const MOST_RECENT: usize = 12;
/// Whole pictures that were only looked at. They make going back and forth fast.
const MOST_LOOKED_AT: usize = 16;
/// As large as the largest displays. Everything is kept as JPEG at most this size.
const LONGEST_SIDE: u32 = 5120;

/// What a display showed before the first picture of ours.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Own {
    pub display: String,
    /// The name of our copy; `None` for a plain colour.
    pub file: Option<String>,
}

/// The last picture that was put up by itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Daily {
    pub day: i64,
    pub section: Section,
    pub id: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub original: Vec<Own>,
    /// The original lay across all displays.
    pub spanned: bool,
    /// Latest first.
    pub recent: Vec<Picture>,
    /// The user's own picture that was chosen last, and maybe not put up yet.
    pub chosen: Option<Picture>,
    pub daily: Option<Daily>,
}

impl Kept {
    pub fn remember(&mut self, picture: &Picture) {
        self.recent.retain(|known| known.id != picture.id);
        self.recent.insert(0, picture.clone());
        self.recent.truncate(MOST_RECENT);
    }

    fn needs(&self, id: &str) -> bool {
        self.recent.iter().chain(&self.chosen).any(|p| p.id == id)
    }

    /// The user's own picture for every display there is now. One that came later
    /// gets that of another.
    pub fn originals(&self, now: &[Shown], folder: &Path) -> Vec<Shown> {
        let any = self.original.iter().find_map(|own| own.file.as_ref());
        let of = |display: &str| {
            let own = self.original.iter().find(|own| own.display == display);
            own.map_or(any, |own| own.file.as_ref())
        };
        now.iter()
            .map(|shown| Shown {
                display: shown.display.clone(),
                picture: of(&shown.display).map(|file| folder.join(file)),
            })
            .collect()
    }
}

/// A section's pictures as they were fetched last.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Listed {
    pub day: i64,
    /// Milliseconds since 1970.
    pub at: u64,
    /// The size of the display they were asked for.
    pub size: (u32, u32),
    pub pictures: Vec<Picture>,
}

pub struct Store(PathBuf);

fn jpeg(id: &str) -> String {
    format!("{id}.jpg")
}

/// Which picture a file made by `cut` shows.
fn id_of_cut(name: &str) -> Option<&str> {
    let id = name.strip_suffix(".jpg")?.rsplit_once('_')?.0;
    is_safe(id).then_some(id)
}

/// Written beside and moved into place, so that no half file is ever used.
fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let part = path.with_extension("part");
    fs::write(&part, bytes)?;
    fs::rename(&part, path)
}

/// Windows keeps a JPEG without an ending when the original file is gone.
fn ending_for_copy(path: &Path) -> String {
    let ending = path.extension().unwrap_or_default().to_string_lossy();
    let ending = ending.to_lowercase();
    if picture::ENDINGS.contains(&ending.as_str()) {
        ending
    } else {
        "jpg".into()
    }
}

fn files_in(folder: &Path) -> Vec<(String, PathBuf, SystemTime)> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .filter_map(|entry| {
            let about = entry.metadata().ok().filter(fs::Metadata::is_file)?;
            let name = entry.file_name().into_string().ok()?;
            Some((name, entry.path(), about.modified().ok()?))
        })
        .collect()
}

fn remove(path: &Path) {
    if let Err(error) = fs::remove_file(path) {
        log::debug!("A picture that is not needed stays: {error}");
    }
}

impl Store {
    pub fn new(folder: PathBuf) -> Result<Self> {
        let store = Self(folder);
        for name in ["small", "whole", "shown", "original"] {
            fs::create_dir_all(store.0.join(name))?;
        }
        Ok(store)
    }

    fn small(&self, id: &str) -> PathBuf {
        self.0.join("small").join(jpeg(id))
    }

    fn whole(&self, id: &str) -> PathBuf {
        self.0.join("whole").join(jpeg(id))
    }

    pub fn originals(&self) -> PathBuf {
        self.0.join("original")
    }

    fn read_json<T: DeserializeOwned>(&self, name: &str) -> io::Result<Option<T>> {
        match fs::read(self.0.join(name)) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// One that cannot be read is an error: writing it anew would forget the
    /// user's own wallpaper.
    pub fn kept(&self) -> Result<Kept> {
        let kept = self.read_json("kept.json");
        Ok(kept.map(Option::unwrap_or_default)?)
    }

    pub fn keep(&self, kept: &Kept) -> Result<()> {
        let json = serde_json::to_vec(kept)?;
        // A power cut must not cost the way back to the user's own wallpaper.
        Ok(replace(&self.0.join("kept.json"), &json)?)
    }

    pub fn listed(&self, section: Section) -> Listed {
        let name = format!("list-{}.json", section.name());
        let listed = self.read_json(&name).unwrap_or_default();
        listed.unwrap_or_default()
    }

    pub fn list(&self, section: Section, listed: &Listed) -> Result<()> {
        let name = format!("list-{}.json", section.name());
        Ok(write_whole(
            &self.0.join(name),
            &serde_json::to_vec(listed)?,
        )?)
    }

    /// What is known about a picture that was listed, chosen or used.
    pub fn about(&self, id: &str) -> Option<Picture> {
        let listed = || {
            let lists = Section::ALL.into_iter().map(|section| self.listed(section));
            lists
                .flat_map(|listed| listed.pictures)
                .find(|p| p.id == id)
        };
        let kept = self.kept().ok()?;
        let known = kept.recent.into_iter().chain(kept.chosen);
        known
            .into_iter()
            .find(|picture| picture.id == id)
            .or_else(listed)
    }

    /// The bytes of a small picture, made with `fetch` the first time.
    pub fn small_or(
        &self,
        id: &str,
        longest: u32,
        fetch: impl FnOnce() -> Result<Vec<u8>>,
    ) -> Result<Vec<u8>> {
        cached(&self.small(id), longest, fetch)
    }

    /// The file of the whole picture, made with `fetch` the first time.
    pub fn whole_or(&self, id: &str, fetch: impl FnOnce() -> Result<Vec<u8>>) -> Result<PathBuf> {
        let file = self.whole(id);
        cached(&file, LONGEST_SIDE, fetch)?;
        Ok(file)
    }

    /// Keeps a copy of a picture of the user's, under an id of its own.
    pub fn adopt(&self, file: &Path) -> Result<Picture> {
        let id = format!("own-{}", clock::now());
        let pixels = picture::read(Source::File(file), LONGEST_SIDE)?;
        let jpeg = picture::encode(&pixels, Format::Jpeg)?;
        write_whole(&self.whole(&id), &jpeg)?;
        let title = file.file_stem().unwrap_or_default().to_string_lossy();
        Ok(Picture {
            id,
            title: title.into_owned(),
            width: pixels.width,
            height: pixels.height,
            ..Default::default()
        })
    }

    /// The picture in exactly the size of a display.
    pub fn cut(&self, id: &str, whole: &Path, size: (u32, u32)) -> Result<PathBuf> {
        let name = format!("{id}_{}x{}.jpg", size.0, size.1);
        let file = self.0.join("shown").join(name);
        if !file.exists() {
            let pixels = picture::read_cut(Source::File(whole), size)?;
            write_whole(&file, &picture::encode(&pixels, Format::Jpeg)?)?;
        }
        Ok(file)
    }

    /// The id of the picture of ours that lies at this path.
    pub fn id_of(&self, path: &Path) -> Option<String> {
        let ours = path
            .parent()
            .is_some_and(|folder| same_path(folder, &self.0.join("shown")));
        let name = path.file_name()?.to_str()?;
        ours.then(|| id_of_cut(name).map(str::to_owned))?
    }

    fn is_ours(&self, path: &Path) -> bool {
        let folder = path.parent();
        folder.is_some_and(|folder| {
            same_path(folder, &self.0.join("shown")) || same_path(folder, &self.originals())
        })
    }

    /// Whether a display shows something of the user's that is not kept yet. A
    /// plain colour never takes the place of a picture that was kept before.
    fn is_new(&self, shown: &Shown, kept: &Kept) -> bool {
        match &shown.picture {
            Some(picture) => !self.is_ours(picture),
            None => !kept
                .original
                .iter()
                .any(|own| own.display == shown.display || own.file.is_some()),
        }
    }

    /// Copies what the user has on the desktop, unless that was done before.
    /// Nothing may be put up when this fails.
    pub fn keep_original(&self, now: &[Shown], spanned: bool, kept: &mut Kept) -> Result<()> {
        let new: Vec<_> = now
            .iter()
            .filter(|shown| self.is_new(shown, kept))
            .collect();
        if new.is_empty() {
            return Ok(());
        }
        let stamp = clock::now();
        for (index, shown) in new.into_iter().enumerate() {
            let file = match &shown.picture {
                Some(path) => Some(self.copy_original(path, &format!("{stamp}-{index}"))?),
                None => None,
            };
            kept.original.retain(|own| own.display != shown.display);
            kept.original.push(Own {
                display: shown.display.clone(),
                file,
            });
        }
        kept.spanned = spanned;
        self.keep(kept)
    }

    fn copy_original(&self, path: &Path, name: &str) -> Result<String> {
        let file = format!("{name}.{}", ending_for_copy(path));
        if fs::copy(path, self.originals().join(&file)).is_ok() {
            return Ok(file);
        }
        // The file is gone, but Windows has a copy of what it shows.
        let file = format!("{name}.jpg");
        let copied = wallpaper::windows_copy()
            .ok_or(Error::FileGone)
            .and_then(|copy| Ok(fs::copy(copy, self.originals().join(&file))?));
        copied.map(|_| file).map_err(|error| {
            log::warn!("Could not keep the wallpaper: {error}");
            Error::told("Your own wallpaper could not be kept, so nothing was changed")
        })
    }

    /// Deletes what nothing needs any more. Only after a change has settled.
    pub fn tidy(&self, kept: &Kept, now: &[Shown]) {
        let listed: Vec<_> = Section::ALL
            .into_iter()
            .flat_map(|section| self.listed(section).pictures)
            .map(|picture| jpeg(&picture.id))
            .collect();
        for (name, path, _) in files_in(&self.0.join("small")) {
            let id = name.strip_suffix(".jpg");
            // One that is half written is being fetched.
            if id.is_some_and(|id| !listed.contains(&name) && !kept.needs(id)) {
                remove(&path);
            }
        }
        let mut whole = files_in(&self.0.join("whole"));
        whole.retain(|(name, ..)| name.strip_suffix(".jpg").is_some_and(|id| !kept.needs(id)));
        whole.sort_by_key(|(.., at)| std::cmp::Reverse(*at));
        for (_, path, _) in whole.iter().skip(MOST_LOOKED_AT) {
            remove(path);
        }
        // Windows loses its picture when the file goes, so this is left alone
        // unless it says what every display shows.
        if now.is_empty() {
            return;
        }
        let elsewhere = wallpaper::on_virtual_desktops();
        for (name, path, _) in files_in(&self.0.join("shown")) {
            if can_go(&name, &path, now, &elsewhere) {
                remove(&path);
            }
        }
        for (name, path, _) in files_in(&self.originals()) {
            let needed = kept
                .original
                .iter()
                .any(|own| own.file.as_ref() == Some(&name));
            let shown = now.iter().filter_map(|shown| shown.picture.as_ref());
            let shown = shown.chain(&elsewhere).any(|shown| same_path(shown, &path));
            if !needed && !shown {
                remove(&path);
            }
        }
    }
}

fn can_go(name: &str, path: &Path, now: &[Shown], elsewhere: &[PathBuf]) -> bool {
    let shown = now.iter().filter_map(|shown| shown.picture.as_ref());
    id_of_cut(name).is_some() && !shown.chain(elsewhere).any(|shown| same_path(shown, path))
}

/// Everything that comes from outside is decoded and written anew, so that only
/// real pictures get any further.
fn cached(file: &Path, longest: u32, fetch: impl FnOnce() -> Result<Vec<u8>>) -> Result<Vec<u8>> {
    if let Ok(bytes) = fs::read(file) {
        return Ok(bytes);
    }
    let fetched = fetch()?;
    let pixels = picture::read(Source::Bytes(&fetched), longest).map_err(|error| {
        log::warn!("Got something that is not a picture: {error}");
        Error::told("That picture is damaged")
    })?;
    let jpeg = picture::encode(&pixels, Format::Jpeg)?;
    write_whole(file, &jpeg)?;
    Ok(jpeg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::picture::Pixels;

    /// A store that goes again.
    struct Temporary(Store);

    impl Temporary {
        fn new(name: &str) -> Self {
            let name = format!("fluxdock-wallpapers-{name}-{}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&folder);
            Self(Store::new(folder).unwrap())
        }
    }

    impl Drop for Temporary {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0 .0);
        }
    }

    fn on(display: &str, picture: Option<&Path>) -> Shown {
        Shown {
            display: display.into(),
            picture: picture.map(Path::to_owned),
        }
    }

    fn png() -> Vec<u8> {
        let pixels = Pixels {
            width: 64,
            height: 40,
            bgra: [[90, 60, 30, 255]; 64 * 40].concat(),
        };
        picture::encode(&pixels, Format::Png).unwrap()
    }

    fn known(id: &str) -> Picture {
        Picture {
            id: id.into(),
            ..Default::default()
        }
    }

    #[test]
    fn the_users_own_wallpaper_is_kept_before_the_first_change() {
        let store = Temporary::new("original");
        let Temporary(store) = &store;
        let holiday = store.0.join("holiday.png");
        fs::write(&holiday, png()).unwrap();
        let mut kept = store.kept().unwrap();
        let now = [on("A", Some(&holiday)), on("B", None)];
        store.keep_original(&now, true, &mut kept).unwrap();
        assert_eq!(store.kept().unwrap(), kept);
        assert!(kept.spanned && kept.original[1].file.is_none());
        fs::remove_file(&holiday).unwrap();

        // Ours, and our copy of theirs, are nothing new.
        let ours = store.0.join("shown\\ps-7_1920x1080.jpg");
        let back = kept.originals(&now, &store.originals());
        let copy = back[0].picture.clone().unwrap();
        assert_eq!(fs::read(&copy).unwrap(), png());
        let before = kept.clone();
        let now = [on("A", Some(&ours)), on("B", Some(&copy)), on("B", None)];
        store.keep_original(&now, false, &mut kept).unwrap();
        assert_eq!(kept, before);
        // One that was plugged in since gets that of another; B had none.
        let now = [on("A", None), on("B", None), on("C", None)];
        let back = kept.originals(&now, &store.originals());
        assert_eq!(back[1].picture, None);
        assert_eq!(
            (&back[0].picture, &back[2].picture),
            (&Some(copy.clone()), &Some(copy))
        );
    }

    #[test]
    fn only_real_pictures_are_taken_and_cut_to_the_display() {
        let store = Temporary::new("cut");
        let Temporary(store) = &store;
        let bad = store.whole_or("ps-1", || Ok(b"<html>busy</html>".to_vec()));
        assert!(bad.is_err() && !store.whole("ps-1").exists());
        let whole = store.whole_or("ps-1", || Ok(png())).unwrap();
        // Only fetched once.
        store.whole_or("ps-1", || Err(Error::Refused)).unwrap();
        let cut = store.cut("ps-1", &whole, (32, 18)).unwrap();
        let pixels = picture::read(Source::File(&cut), 1000).unwrap();
        assert_eq!((pixels.width, pixels.height), (32, 18));
        assert_eq!(store.id_of(&cut).as_deref(), Some("ps-1"));
        assert_eq!(store.id_of(Path::new("D:\\ps-1_32x18.jpg")), None);
        let file = store.0.join("mine.png");
        fs::write(&file, png()).unwrap();
        let own = store.adopt(&file).unwrap();
        assert_eq!((own.title.as_str(), own.width), ("mine", 64));
        assert!(is_safe(&own.id) && store.whole(&own.id).exists());
    }

    #[test]
    fn what_is_shown_or_kept_is_never_deleted() {
        let store = Temporary::new("tidy");
        let Temporary(store) = &store;
        let file = |folder: &str, name: &str| {
            let path = store.0.join(folder).join(name);
            fs::write(&path, "x").unwrap();
            path
        };
        let shown = file("shown", "ps-1_1920x1080.jpg");
        let old = file("shown", "ps-2_1920x1080.jpg");
        let strange = file("shown", "holiday.jpg");
        let (own, lost) = (file("original", "1-0.jpg"), file("original", "0-0.jpg"));
        let recent = file("small", "ps-3.jpg");
        let listed = file("small", "ps-4.jpg");
        let other = file("small", "ps-5.jpg");
        let mut kept = Kept {
            original: vec![Own {
                display: "A".into(),
                file: Some("1-0.jpg".into()),
            }],
            ..Default::default()
        };
        kept.remember(&known("ps-3"));
        let list = Listed {
            pictures: vec![known("ps-4")],
            ..Default::default()
        };
        store.list(Section::Photos, &list).unwrap();
        assert_eq!(store.about("ps-4"), Some(known("ps-4")));

        // Windows did not say what it shows.
        store.tidy(&kept, &[]);
        assert!(old.exists() && lost.exists());
        store.tidy(&kept, &[on("A", Some(&shown))]);
        for path in [&shown, &strange, &own, &recent, &listed] {
            assert!(path.exists(), "{path:?}");
        }
        for path in [old, lost, other] {
            assert!(!path.exists(), "{path:?}");
        }
    }

    #[test]
    fn recent_ones_are_listed_once_and_old_files_still_read() {
        let mut kept = Kept::default();
        for index in 0..20 {
            kept.remember(&known(&format!("ps-{}", index % 15)));
        }
        assert_eq!(kept.recent.len(), MOST_RECENT);
        assert_eq!(kept.recent[0].id, "ps-4");
        let json = serde_json::to_string(&kept).unwrap();
        assert_eq!(serde_json::from_str::<Kept>(&json).unwrap(), kept);
        assert_eq!(serde_json::from_str::<Kept>("{}").unwrap(), Kept::default());
    }
}
