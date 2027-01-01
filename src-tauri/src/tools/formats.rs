//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! The kinds of files there are, and what each can be made into.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::platform::picture;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Picture,
    Sound,
    Video,
    Document,
    Pdf,
    Sheet,
    Slides,
}

const SOUND: [&str; 9] = [
    "mp3", "m4a", "wav", "flac", "wma", "aac", "ogg", "opus", "amr",
];
const VIDEO: [&str; 10] = [
    "mp4", "mov", "mkv", "avi", "wmv", "webm", "m4v", "3gp", "mts", "mpg",
];
const DOCUMENT: [&str; 7] = ["docx", "doc", "docm", "dotx", "rtf", "odt", "txt"];
const SHEET: [&str; 6] = ["xlsx", "xls", "xlsm", "xlsb", "ods", "csv"];
const SLIDES: [&str; 6] = ["pptx", "ppt", "pptm", "ppsx", "pps", "odp"];

const KINDS: [(Kind, &[&str]); 7] = [
    (Kind::Picture, &picture::ENDINGS),
    (Kind::Sound, &SOUND),
    (Kind::Video, &VIDEO),
    (Kind::Document, &DOCUMENT),
    (Kind::Pdf, &["pdf"]),
    (Kind::Sheet, &SHEET),
    (Kind::Slides, &SLIDES),
];

/// Every ending that can be converted.
pub fn endings() -> Vec<&'static str> {
    let all = KINDS.iter().flat_map(|(_, endings)| endings.iter());
    all.copied().collect()
}

pub fn ending_of(path: &Path) -> String {
    path.extension()
        .map(|ending| ending.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

impl Kind {
    pub fn of(path: &Path) -> Option<Self> {
        let ending = ending_of(path);
        KINDS
            .iter()
            .find(|(_, endings)| endings.contains(&ending.as_str()))
            .map(|(kind, _)| *kind)
    }

    /// Needs an office program, or is a PDF.
    pub fn is_document(self) -> bool {
        !matches!(self, Self::Picture | Self::Sound | Self::Video)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum To {
    Png,
    Jpg,
    Pdf,
    Bmp,
    Tiff,
    Mp4,
    /// 720 lines at most.
    Mp4Small,
    Mp3,
    M4a,
    Wav,
    Flac,
    Docx,
    Rtf,
    Txt,
    Xlsx,
    /// A file for each sheet.
    Csv,
    Pptx,
}

impl To {
    pub fn ending(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpg => "jpg",
            Self::Pdf => "pdf",
            Self::Bmp => "bmp",
            Self::Tiff => "tiff",
            Self::Mp4 | Self::Mp4Small => "mp4",
            Self::Mp3 => "mp3",
            Self::M4a => "m4a",
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Docx => "docx",
            Self::Rtf => "rtf",
            Self::Txt => "txt",
            Self::Xlsx => "xlsx",
            Self::Csv => "csv",
            Self::Pptx => "pptx",
        }
    }
}

/// What on this computer can convert documents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Office,
    Libre,
}

/// The files of the first one's kind, which can be converted together.
pub fn together(files: Vec<PathBuf>) -> Option<(Kind, Vec<PathBuf>)> {
    let kind = files.iter().find_map(|file| Kind::of(file))?;
    let same = files
        .into_iter()
        .filter(|file| Kind::of(file) == Some(kind));
    Some((kind, same.collect()))
}

/// What to offer with what is on this computer, except for what they are already.
pub fn offers(kind: Kind, files: &[PathBuf], engine: Option<Engine>) -> Vec<To> {
    let all: &[To] = match (kind, engine) {
        (Kind::Picture, _) => &[To::Png, To::Jpg, To::Pdf, To::Tiff, To::Bmp],
        (Kind::Sound, _) => &[To::Mp3, To::M4a, To::Wav, To::Flac],
        (Kind::Video, _) => &[To::Mp4, To::Mp4Small, To::Mp3, To::Wav],
        // LibreOffice takes the text of a PDF for drawings.
        (Kind::Pdf, Some(Engine::Libre)) => &[To::Jpg, To::Png, To::Docx],
        (Kind::Pdf, Some(Engine::Office)) => &[To::Jpg, To::Png, To::Docx, To::Txt],
        (Kind::Pdf, None) => &[To::Jpg, To::Png],
        (_, None) => &[],
        (Kind::Document, _) => &[To::Pdf, To::Docx, To::Txt, To::Rtf, To::Jpg, To::Png],
        (Kind::Sheet, _) => &[To::Pdf, To::Xlsx, To::Csv],
        (Kind::Slides, _) => &[To::Pdf, To::Pptx, To::Jpg, To::Png],
    };
    let is_already = |to: To, file: &PathBuf| match ending_of(file).as_str() {
        "jpeg" | "jfif" => to == To::Jpg,
        "tif" => to == To::Tiff,
        ending => to != To::Mp4Small && ending == to.ending(),
    };
    all.iter()
        .copied()
        .filter(|to| !files.iter().all(|file| is_already(*to, file)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn kinds_are_told_apart_by_their_endings() {
        let of = |name: &str| Kind::of(Path::new(name));
        assert_eq!(of("D:\\a.JPG"), Some(Kind::Picture));
        assert_eq!(of("D:\\a.DOCX"), Some(Kind::Document));
        assert_eq!((of("D:\\a.exe"), of("D:\\folder")), (None, None));
        assert!(endings()
            .iter()
            .all(|ending| of(&format!("a.{ending}")).is_some()));
    }

    #[test]
    fn a_mixed_lot_goes_by_the_first_that_can_be_converted() {
        let (kind, files) = together(paths(&["x.zip", "a.png", "b.mp3", "c.jpg"])).unwrap();
        assert_eq!((kind, files), (Kind::Picture, paths(&["a.png", "c.jpg"])));
        assert!(together(paths(&["x.zip"])).is_none());
    }

    #[test]
    fn what_they_are_already_is_not_offered() {
        let offers = |kind, names: &[&str]| offers(kind, &paths(names), Some(Engine::Office));
        assert!(!offers(Kind::Picture, &["a.jpeg"]).contains(&To::Jpg));
        assert!(offers(Kind::Picture, &["a.jpeg", "b.png"]).contains(&To::Jpg));
        assert!(offers(Kind::Document, &["a.doc"]).contains(&To::Docx));
        let film = offers(Kind::Video, &["a.mp4"]);
        assert!(!film.contains(&To::Mp4) && film.contains(&To::Mp4Small));
    }

    #[test]
    fn without_an_office_only_what_windows_can_do_is_offered() {
        let offers = |kind, name| offers(kind, &paths(&[name]), None);
        assert_eq!(offers(Kind::Pdf, "a.pdf"), [To::Jpg, To::Png]);
        assert!(offers(Kind::Document, "a.docx").is_empty());
        assert!(!offers(Kind::Picture, "a.webp").is_empty());
    }
}
