//! What a file looks like without opening it.

use std::{
    fs,
    io::Read,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use serde::Serialize;

use super::FoundFile;

const MOST_TEXT: u64 = 64 * 1024;
const MOST_ENTRIES: usize = 200;
const HIDDEN: u32 = 0x2;
/// Only in the cloud: reading it would download it.
const ELSEWHERE: u32 = 0x40_0000;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilePreview {
    file: FoundFile,
    size: Option<u64>,
    /// Milliseconds since 1970.
    modified: Option<u64>,
    /// The beginning of a file that is nothing but text.
    text: Option<String>,
    /// What is in a folder; those ending in `\` are folders themselves.
    entries: Option<Vec<String>>,
}

pub fn of(path: &Path, file: FoundFile) -> FilePreview {
    let data = fs::metadata(path).ok();
    let is_file = data.as_ref().is_some_and(fs::Metadata::is_file);
    let here = data
        .as_ref()
        .is_some_and(|data| data.file_attributes() & ELSEWHERE == 0);
    FilePreview {
        size: data.as_ref().filter(|_| is_file).map(fs::Metadata::len),
        modified: data
            .as_ref()
            .and_then(|data| data.modified().ok()?.duration_since(UNIX_EPOCH).ok())
            .map(|since| since.as_millis() as u64),
        text: (is_file && here).then(|| read_text(path)).flatten(),
        entries: (!is_file && data.is_some()).then(|| {
            let mut names: Vec<_> = visible(path)
                .into_iter()
                .map(|(name, is_folder)| if is_folder { name + "\\" } else { name })
                .collect();
            names.truncate(MOST_ENTRIES);
            names
        }),
        file,
    }
}

fn read_text(path: &Path) -> Option<String> {
    let mut bytes = Vec::new();
    let file = fs::File::open(path).ok()?;
    file.take(MOST_TEXT).read_to_end(&mut bytes).ok()?;
    as_text(&bytes, bytes.len() as u64 == MOST_TEXT)
}

/// `cut` when there may be more, so that the last letter may be half a one.
fn as_text(bytes: &[u8], cut: bool) -> Option<String> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    if bytes.is_empty() || bytes.contains(&0) {
        return None;
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => Some(text.into()),
        Err(error) if cut && error.error_len().is_none() => {
            std::str::from_utf8(&bytes[..error.valid_up_to()])
                .ok()
                .map(Into::into)
        }
        Err(_) => None,
    }
}

/// Folders first, then by name, like File Explorer.
fn visible(folder: &Path) -> Vec<(String, bool)> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<_> = entries
        .flatten()
        .filter_map(|entry| {
            let data = entry.metadata().ok()?;
            let shown = data.file_attributes() & HIDDEN == 0;
            shown.then(|| {
                (
                    entry.file_name().to_string_lossy().into_owned(),
                    data.is_dir(),
                )
            })
        })
        .collect();
    found.sort_by_cached_key(|(name, is_folder)| (!is_folder, sort_key(name)));
    found
}

/// Puts `2` before `10`, as File Explorer does.
fn sort_key(name: &str) -> Vec<(u64, String)> {
    let mut parts = Vec::new();
    let mut rest = name;
    while !rest.is_empty() {
        let text = rest
            .find(|c: char| c.is_ascii_digit())
            .unwrap_or(rest.len());
        let (before, after) = rest.split_at(text);
        let digits = after
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(after.len());
        let (number, after) = after.split_at(digits);
        parts.push((u64::MAX, before.to_lowercase()));
        if !number.is_empty() {
            parts.push((number.parse().unwrap_or(u64::MAX - 1), String::new()));
        }
        rest = after;
    }
    parts
}

pub fn nearby(path: &Path, step: i32) -> Option<PathBuf> {
    if step == 0 {
        return None;
    }
    let folder = path.parent()?;
    let name = path.file_name()?.to_string_lossy();
    let names = visible(folder);
    let index = names.iter().position(|(other, _)| *other == name)?;
    let next = index.checked_add_signed(step as isize)?;
    names.get(next).map(|(name, _)| folder.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_text_is_shown_as_text() {
        assert_eq!(
            as_text(b"\xef\xbb\xbfhello", false).as_deref(),
            Some("hello")
        );
        assert_eq!(as_text(b"a\0b", false), None);
        assert_eq!(as_text(b"", false), None);
        assert_eq!(as_text(b"\xff\xfeh", true), None);
        // Half of an "é" at the end.
        assert_eq!(as_text(b"caf\xc3", true).as_deref(), Some("caf"));
        assert_eq!(as_text(b"caf\xc3", false), None);
    }

    #[test]
    fn walks_through_a_folder_in_order() {
        let folder = std::env::temp_dir().join(format!("fluxdock preview {}", std::process::id()));
        fs::create_dir_all(folder.join("z folder")).unwrap();
        for name in ["a10.txt", "a2.txt", "B.txt"] {
            fs::write(folder.join(name), name).unwrap();
        }
        let names: Vec<_> = visible(&folder).into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["z folder", "a2.txt", "a10.txt", "B.txt"]);
        let next = |name: &str, step| {
            nearby(&folder.join(name), step)
                .map(|path| path.file_name().unwrap().to_str().unwrap().to_owned())
        };
        assert_eq!(next("a2.txt", 1).as_deref(), Some("a10.txt"));
        assert_eq!(next("a2.txt", -1).as_deref(), Some("z folder"));
        assert_eq!(next("B.txt", 1), None);
        assert_eq!(next("a2.txt", 0), None);
        fs::remove_dir_all(&folder).unwrap();
    }
}
