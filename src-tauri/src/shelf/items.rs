//! The rules of the shelf: order, limit and what the UI sees of it.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::platform::drop_target::same_path;

/// More than this is no longer a handful to carry along.
pub const MOST: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    File,
    Folder,
    /// It was moved, renamed or deleted, or its drive does not answer.
    Missing,
}

#[derive(Clone)]
struct Item {
    id: u64,
    path: PathBuf,
    kind: Kind,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemView {
    id: u64,
    name: String,
    /// Where it is.
    folder: String,
    kind: Kind,
}

/// Latest first.
#[derive(Default)]
pub struct Items {
    items: Vec<Item>,
    last_id: u64,
}

impl Items {
    /// Returns how many did not fit. What is there already stays where it is.
    pub fn add(&mut self, paths: Vec<PathBuf>) -> usize {
        let mut added: Vec<Item> = Vec::new();
        let mut left_out = 0;
        for path in paths {
            let mut known = self.items.iter().chain(&added);
            if !path.is_absolute() || known.any(|item| same_path(&item.path, &path)) {
                continue;
            }
            if self.items.len() + added.len() >= MOST {
                left_out += 1;
                continue;
            }
            self.last_id += 1;
            added.push(Item {
                id: self.last_id,
                path,
                kind: Kind::File,
            });
        }
        self.items.splice(0..0, added);
        left_out
    }

    pub fn paths(&self) -> Vec<(u64, PathBuf)> {
        let path = |item: &Item| (item.id, item.path.clone());
        self.items.iter().map(path).collect()
    }

    /// Those that are still there, and how many are not.
    pub fn present(&self) -> (Vec<PathBuf>, usize) {
        let there = self.items.iter().filter(|item| item.kind != Kind::Missing);
        let paths: Vec<_> = there.map(|item| item.path.clone()).collect();
        let missing = self.items.len() - paths.len();
        (paths, missing)
    }

    pub fn find(&self, id: u64) -> Option<PathBuf> {
        let item = self.items.iter().find(|item| item.id == id)?;
        Some(item.path.clone())
    }

    /// Returns whether that is news.
    pub fn set_kind(&mut self, id: u64, kind: Kind) -> bool {
        let item = self.items.iter_mut().find(|item| item.id == id);
        item.is_some_and(|item| std::mem::replace(&mut item.kind, kind) != kind)
    }

    pub fn remove(&mut self, id: u64) {
        self.items.retain(|item| item.id != id);
    }

    pub fn remove_paths(&mut self, paths: &[&PathBuf]) {
        self.items
            .retain(|item| !paths.iter().any(|path| same_path(path, &item.path)));
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn view(&self) -> Vec<ItemView> {
        self.items.iter().map(Item::view).collect()
    }
}

impl Item {
    fn view(&self) -> ItemView {
        let text = |path: &Path| path.to_string_lossy().into_owned();
        ItemView {
            id: self.id,
            // A whole drive has no name.
            name: self
                .path
                .file_name()
                .map_or_else(|| text(&self.path), |name| text(Path::new(name))),
            folder: self.path.parent().map(text).unwrap_or_default(),
            kind: self.kind,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    fn names(items: &Items) -> Vec<String> {
        items.view().into_iter().map(|item| item.name).collect()
    }

    #[test]
    fn keeps_the_latest_first_and_each_only_once() {
        let mut items = Items::default();
        assert_eq!(items.add(paths(&["C:\\a.txt", "C:\\Docs\\b"])), 0);
        items.add(paths(&["D:\\", "c:\\A.TXT", "relative.txt", "D:\\"]));
        assert_eq!(names(&items), ["D:\\", "a.txt", "b"]);
        let view = items.view();
        assert_eq!(
            (view[0].folder.as_str(), &*view[2].folder),
            ("", "C:\\Docs")
        );

        let (id, path) = items.paths().remove(1);
        assert_eq!(items.find(id), Some(path));
        items.remove(id);
        assert_eq!(names(&items), ["D:\\", "b"]);
        assert_eq!(items.find(id), None);
        items.add(paths(&["C:\\a.txt"]));
        assert_ne!(items.paths()[0].0, id, "an identifier is never used again");
        items.remove_paths(&[&"c:\\A.txt".into(), &"C:\\other".into()]);
        assert_eq!(names(&items), ["D:\\", "b"]);
        items.clear();
        assert!(items.view().is_empty());
    }

    #[test]
    fn similar_names_are_still_different_files() {
        use std::{ffi::OsString, os::windows::ffi::OsStringExt};
        // The second is the sign for Kelvin; the last two are half characters.
        let half = |unit| PathBuf::from(OsString::from_wide(&[0x43, 0x3a, 0x5c, unit]));
        let mut items = Items::default();
        items.add(paths(&["C:\\k", "C:\\\u{212a}", "C:\\É", "C:\\é"]));
        items.add(vec![half(0xd800), half(0xd801)]);
        assert_eq!(items.view().len(), 5);
    }

    #[test]
    fn refuses_what_does_not_fit_instead_of_forgetting_others() {
        let mut items = Items::default();
        let many = |from: usize, to: usize| (from..to).map(|n| format!("C:\\{n}").into()).collect();
        assert_eq!(items.add(many(0, MOST - 1)), 0);
        assert_eq!(items.add(many(MOST - 2, MOST + 3)), 3);
        assert_eq!(items.view().len(), MOST);
        assert_eq!(names(&items)[..2], [(MOST - 1).to_string(), "0".into()]);
    }

    #[test]
    fn tells_only_about_changes() {
        let mut items = Items::default();
        items.add(paths(&["C:\\a"]));
        let id = items.paths()[0].0;
        assert!(!items.set_kind(id, Kind::File));
        assert!(items.set_kind(id, Kind::Missing));
        assert!(!items.set_kind(id, Kind::Missing));
        assert!(!items.set_kind(id + 1, Kind::Folder));
        items.add(paths(&["C:\\b"]));
        assert_eq!(items.present(), (paths(&["C:\\b"]), 1));
    }
}
