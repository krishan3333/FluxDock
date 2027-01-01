//! The latest pictures in Windows' Screenshots folder, and new ones of the whole
//! screen.

use std::{
    fs,
    path::{Component, Path, PathBuf},
    time::SystemTime,
};

use serde::Serialize;

use super::{files, formats::ending_of};
use crate::{
    clipboard::{Content, Picture},
    platform::{
        capture, clipboard,
        picture::{self, Format, Source},
        user,
    },
    utils::{Error, Result},
};

const LATEST: usize = 12;
const ENDINGS: [&str; 3] = ["png", "jpg", "jpeg"];
/// Of a small picture in the list, for sharp screens as well.
const SMALL: u32 = 480;

#[derive(Serialize)]
pub struct Shot {
    /// The name of its file, which is what the other commands want.
    name: String,
    /// Milliseconds since 1970.
    at: u64,
}

impl Shot {
    pub fn name(&self) -> &str {
        &self.name
    }
}

fn latest_in(folder: &Path) -> Vec<Shot> {
    let mut all: Vec<Shot> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let about = entry.metadata().ok()?;
            let known = about.is_file() && ENDINGS.contains(&ending_of(&entry.path()).as_str());
            let at = about
                .modified()
                .ok()?
                .duration_since(SystemTime::UNIX_EPOCH);
            known.then_some(Shot {
                name: entry.file_name().into_string().ok()?,
                at: at.ok()?.as_millis() as u64,
            })
        })
        .collect();
    all.sort_by_key(|shot| std::cmp::Reverse(shot.at));
    all.truncate(LATEST);
    all
}

/// Nothing when there is no such folder yet.
pub fn latest() -> Vec<Shot> {
    capture::folder()
        .map(|folder| latest_in(&folder))
        .unwrap_or_default()
}

/// A screenshot by its name, and nothing else on this computer.
pub fn find(name: &str) -> Result<PathBuf> {
    in_folder(&capture::folder()?, name)
}

fn in_folder(folder: &Path, name: &str) -> Result<PathBuf> {
    let parts: Vec<_> = Path::new(name).components().collect();
    let plain = matches!(parts[..], [Component::Normal(_)]) && !name.contains(':');
    let path = folder.join(name);
    if plain && ENDINGS.contains(&ending_of(&path).as_str()) && path.is_file() {
        Ok(path)
    } else {
        Err(Error::FileGone)
    }
}

/// A small copy of it.
pub fn small(name: &str) -> Result<Vec<u8>> {
    let pixels = picture::read(Source::File(&find(name)?), SMALL)?;
    picture::encode(&pixels, Format::Jpeg)
}

/// As a picture, to paste into a chat or a document.
pub fn copy(name: &str) -> Result<()> {
    let pixels = picture::read(Source::File(&find(name)?), u32::MAX)?;
    let png = picture::encode(&pixels, Format::Png)?;
    to_clipboard(png, (pixels.width, pixels.height))
}

fn to_clipboard(png: Vec<u8>, (width, height): (u32, u32)) -> Result<()> {
    clipboard::write(&Content::Image(Picture {
        png: png.into(),
        width,
        height,
    }))
}

/// Keeps a picture of all displays where the others are, and copies it like the
/// Snipping Tool does. Returns its name.
pub fn take() -> Result<String> {
    let pixels = capture::screen()?.pixels;
    let png = picture::encode(&pixels, Format::Png)?;
    let folder = capture::folder()?;
    fs::create_dir_all(&folder)?;
    let name = format!("Screenshot {}", file_time(&user::local_time()));
    let file = files::write_new(&folder, &name, "png", &png)?;
    if let Err(error) = to_clipboard(png, (pixels.width, pixels.height)) {
        log::info!("The screenshot is kept but not copied: {error}");
    }
    let name = file.file_name().unwrap_or_default();
    Ok(name.to_string_lossy().into_owned())
}

/// `2027-01-31 09:05:07.123` as Windows writes it in names: `2027-01-31 090507`.
fn file_time(time: &str) -> String {
    let time = time.split('.').next().unwrap_or(time);
    time.replace(':', "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_like_those_of_windows() {
        assert_eq!(file_time("2027-01-31 09:05:07.123"), "2027-01-31 090507");
    }

    #[test]
    fn only_pictures_in_the_folder_itself_are_found() {
        let folder = std::env::temp_dir().join(format!("fluxdock-shots-{}", std::process::id()));
        let inner = folder.join("inner");
        fs::create_dir_all(&inner).unwrap();
        for name in ["a.png", "b.JPG", "c.txt", "inner\\d.png"] {
            fs::write(folder.join(name), "x").unwrap();
        }
        let mut names: Vec<_> = latest_in(&folder)
            .into_iter()
            .map(|shot| shot.name)
            .collect();
        names.sort();
        assert_eq!(names, ["a.png", "b.JPG"]);
        assert!(in_folder(&folder, "a.png").is_ok());
        let whole = folder.join("a.png").to_string_lossy().into_owned();
        for wrong in [
            "inner\\d.png",
            "..\\a.png",
            "c.txt",
            "gone.png",
            "a.png:x.png",
            "",
            &whole,
        ] {
            assert!(in_folder(&folder, wrong).is_err(), "{wrong}");
        }
        fs::remove_dir_all(&folder).unwrap();
    }
}
