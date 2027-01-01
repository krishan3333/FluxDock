//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! How jump lists are written down, and what of them fits in a menu. Nothing here
//! trusts what it reads: a list that ends early gives what came before.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Larger files are not read.
pub const LARGEST: usize = 2 * 1024 * 1024;
/// Recent and frequent files.
pub const MOST_KNOWN: usize = 5;
/// The user chose these one by one.
pub const MOST_PINNED: usize = 10;
const MOST_NAMED: usize = 8;
/// Everything but the pinned ones.
const MOST: usize = 14;
const MOST_CATEGORIES: u32 = 16;
pub const MOST_LINKS: u32 = 32;

const VERSION: u32 = 2;
/// Ends each category.
const FOOTER: u32 = 0xbabf_fbab;
/// The class of a shortcut, which comes before each one.
const LINK: [u8; 16] = [1, 20, 2, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46];

/// What an entry does. Windows' own shortcuts are kept whole and given back to
/// it, so that no command line is ever put together here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    /// A shortcut.
    Link(Vec<u8>),
    /// Where something is, as the shell writes it.
    Place(Vec<u8>),
    /// A task of a Store application.
    Task { app: String, arguments: String },
}

/// Where the picture of an entry comes from.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Icon {
    /// One of several in a file.
    Numbered(PathBuf, i32),
    Picture(PathBuf),
    /// Whatever the shell shows for this file.
    Of(PathBuf),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub name: String,
    pub icon: Option<Icon>,
    /// The file it opens, if it is one.
    pub file: Option<PathBuf>,
    pub action: Action,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Section {
    /// Empty when the application gave it none.
    pub title: String,
    pub items: Vec<Item>,
}

/// A part of the list the application itself put together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Category<T> {
    Named(String, Vec<T>),
    Recent,
    Frequent,
    Tasks(Vec<T>),
}

/// The files Windows noted down for an application.
#[derive(Default)]
pub struct Known {
    pub pinned: Vec<Item>,
    pub recent: Vec<Item>,
    pub frequent: Vec<Item>,
}

/// The name of the file with the lists of an application: a checksum of its id.
pub fn file_name(id: &str) -> String {
    const POLYNOMIAL: u64 = 0x92c6_4265_d321_39a4;
    let bytes = id
        .to_uppercase()
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect::<Vec<_>>();
    let sum = bytes.into_iter().fold(u64::MAX, |sum, byte| {
        (0..8).fold(sum ^ u64::from(byte), |sum, _| {
            (sum >> 1) ^ if sum & 1 == 1 { POLYNOMIAL } else { 0 }
        })
    });
    format!("{sum:x}")
}

/// Programs without an id are known by their path, where the longest known folder
/// is replaced by its own id.
pub fn with_known_folder(program: &str, folders: &[(String, &str)]) -> Option<String> {
    let inside = |folder: &str| {
        let start = program.get(..folder.len())?;
        let rest = &program[folder.len()..];
        (start.eq_ignore_ascii_case(folder) && rest.starts_with('\\')).then_some(rest)
    };
    folders
        .iter()
        .filter_map(|(folder, id)| Some((folder.len(), inside(folder)?, id)))
        .max_by_key(|(length, ..)| *length)
        .map(|(_, rest, id)| format!("{id}{rest}"))
}

/// An application may have several under one family, such as `Family!App.Work`,
/// whose list is kept for `Family!App`.
pub fn with_shorter_ids(id: &str) -> Vec<String> {
    let mut ids = vec![id.to_owned()];
    if let Some((family, mut app)) = id.split_once('!') {
        while let Some((shorter, _)) = app.rsplit_once('.').filter(|(start, _)| !start.is_empty()) {
            ids.push(format!("{family}!{shorter}"));
            app = shorter;
        }
    }
    ids
}

/// Reads numbers one after the other.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        Some(taken)
    }

    fn short(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }

    fn number(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn long(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }

    /// Its length in characters comes first.
    fn text(&mut self) -> Option<String> {
        let length = usize::from(self.short()?);
        let units: Vec<u16> = self
            .take(length * 2)?
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .take_while(|&unit| unit != 0)
            .collect();
        Some(String::from_utf16_lossy(&units))
    }
}

/// Reads the list an application put together. `link` reads one shortcut from the
/// beginning of what it is given, and says how long it was.
pub fn custom<T>(
    file: &[u8],
    mut link: impl FnMut(&[u8]) -> Option<(Option<T>, usize)>,
) -> Vec<Category<T>> {
    let mut found = Vec::new();
    let mut bytes = Bytes(file);
    if file.len() > LARGEST || bytes.number() != Some(VERSION) {
        return found;
    }
    let count = bytes.number().unwrap_or(0).min(MOST_CATEGORIES);
    bytes.number();
    for _ in 0..count {
        let Some(category) = category(&mut bytes, &mut link) else {
            break;
        };
        found.extend(category);
        if bytes.number() != Some(FOOTER) {
            break;
        }
    }
    found
}

/// Kinds of files that later versions may add are nothing to show.
fn category<T>(
    bytes: &mut Bytes,
    link: &mut impl FnMut(&[u8]) -> Option<(Option<T>, usize)>,
) -> Option<Option<Category<T>>> {
    let mut links = |bytes: &mut Bytes| {
        let count = bytes.number()?;
        let mut items = Vec::new();
        for _ in 0..count.min(MOST_LINKS) {
            if bytes.take(LINK.len())? != LINK {
                return None;
            }
            let (item, length) = link(bytes.0)?;
            bytes.take(length)?;
            items.extend(item);
        }
        // What comes after the rest cannot be found without reading them.
        (count <= MOST_LINKS).then_some(items)
    };
    Some(match bytes.number()? {
        0 => {
            let title = bytes.text()?;
            Some(Category::Named(title, links(bytes)?))
        }
        1 => match bytes.number()? {
            1 => Some(Category::Frequent),
            2 => Some(Category::Recent),
            _ => None,
        },
        2 => Some(Category::Tasks(links(bytes)?)),
        _ => return None,
    })
}

/// A line of the list Windows itself keeps.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Its shortcut has this name, written in hexadecimal.
    pub id: u64,
    pub path: String,
    uses: f32,
    used_at: u64,
    /// Where the user pinned it.
    pin: Option<u32>,
}

pub fn entries(list: &[u8]) -> Vec<Entry> {
    let mut found = Vec::new();
    let mut bytes = Bytes(list);
    let (Some(version), Some(count)) = (bytes.number(), bytes.number()) else {
        return found;
    };
    if bytes.take(24).is_none() {
        return found;
    }
    while found.len() < count as usize {
        let Some(entry) = entry(&mut bytes, version) else {
            break;
        };
        found.push(entry);
    }
    found
}

fn entry(bytes: &mut Bytes, version: u32) -> Option<Entry> {
    bytes.take(88)?;
    let id = bytes.long()?;
    let uses = f32::from_bits(bytes.number()?);
    let used_at = bytes.long()?;
    let pin = u32::try_from(bytes.number()? as i32).ok();
    let newer = version > 1;
    if newer {
        bytes.take(16)?;
    }
    let path = bytes.text()?;
    if newer {
        // Properties, which are mostly empty.
        let length = bytes.number()?;
        bytes.take(length as usize)?;
    }
    Some(Entry {
        id,
        path,
        uses,
        used_at,
        pin,
    })
}

pub fn pinned(entries: &[Entry]) -> Vec<&Entry> {
    let mut list: Vec<_> = entries.iter().filter(|entry| entry.pin.is_some()).collect();
    list.sort_by_key(|entry| entry.pin);
    list
}

pub fn recent(entries: &[Entry]) -> Vec<&Entry> {
    let mut list: Vec<_> = entries.iter().filter(|entry| entry.pin.is_none()).collect();
    list.sort_by_key(|entry| std::cmp::Reverse(entry.used_at));
    list
}

pub fn frequent(entries: &[Entry]) -> Vec<&Entry> {
    let mut list = recent(entries);
    list.sort_by(|a, b| b.uses.total_cmp(&a.uses));
    list
}

/// What was listed already, so that nothing is there twice.
#[derive(Default)]
struct Seen(Vec<(String, Option<String>, Option<String>)>);

impl Seen {
    /// Files of the same name in different folders are different ones, and so are
    /// tasks that say something else to the same application.
    fn is_new(&mut self, item: &Item) -> bool {
        let lower = |text: &str| text.to_lowercase();
        let arguments = match &item.action {
            Action::Task { arguments, .. } => Some(lower(arguments)),
            _ => None,
        };
        let file = item
            .file
            .as_ref()
            .map(|file| lower(&file.to_string_lossy()));
        let key = (lower(&item.name), file, arguments);
        let new = !self.0.contains(&key);
        if new {
            self.0.push(key);
        }
        new
    }
}

/// What the menu shows: pinned files, whatever the application chose, and its
/// tasks, for which there is always room. Without a list of its own, recent ones.
pub fn arrange(own: Option<Vec<Category<Item>>>, known: Known) -> Vec<Section> {
    let mut sections = Vec::new();
    let mut seen = Seen::default();
    let mut add = |title: String, items: Vec<Item>, most: usize| {
        let items: Vec<_> = items
            .into_iter()
            .filter(|item| !item.name.is_empty() && seen.is_new(item))
            .take(most)
            .collect();
        let count = items.len();
        if count > 0 {
            sections.push(Section { title, items });
        }
        count
    };
    let own = own.unwrap_or_else(|| vec![Category::Recent]);
    let (tasks, others): (Vec<_>, Vec<_>) = own
        .into_iter()
        .partition(|category| matches!(category, Category::Tasks(_)));
    let tasks: Vec<Item> = tasks
        .into_iter()
        .flat_map(|category| match category {
            Category::Tasks(items) => items,
            _ => Vec::new(),
        })
        .collect();

    add("Pinned".into(), known.pinned, MOST_PINNED);
    let mut room = MOST.saturating_sub(tasks.len());
    for category in others {
        let (title, items, most) = match category {
            Category::Recent => ("Recent".into(), known.recent.clone(), MOST_KNOWN),
            Category::Frequent => ("Frequent".into(), known.frequent.clone(), MOST_KNOWN),
            Category::Named(title, items) => (title.trim().to_owned(), items, MOST_NAMED),
            Category::Tasks(_) => continue,
        };
        room -= add(title, items, most.min(room));
    }
    add("Tasks".into(), tasks, MOST);
    sections
}

/// Only the last part of a path, and nothing at all for an address or a number
/// that only a program understands.
pub fn readable(text: &str) -> Option<String> {
    let text = text.trim();
    let whole = text.starts_with("\\\\") || text.as_bytes().get(1..3) == Some(b":\\");
    if let Some(name) = Path::new(text).file_name().filter(|_| whole) {
        return Some(name.to_string_lossy().into_owned());
    }
    (!text.is_empty() && !is_address(text)).then(|| text.to_owned())
}

fn is_address(text: &str) -> bool {
    if text.starts_with("::{") {
        return true;
    }
    let Some((scheme, rest)) = text.split_once(':') else {
        return false;
    };
    let fits = |byte: u8| byte.is_ascii_alphanumeric() || b"+-.".contains(&byte);
    scheme.len() > 1 && scheme.bytes().all(fits) && !rest.is_empty() && !text.contains(' ')
}

/// The file below a package's folder that an address such as
/// `ms-appx:///Assets/New.png` names. Never one outside of it.
pub fn package_file(address: &str, scheme: &str) -> Option<PathBuf> {
    let start = address.get(..scheme.len())?;
    let rest = address[scheme.len()..].strip_prefix("://")?;
    if !start.eq_ignore_ascii_case(scheme) {
        return None;
    }
    let (_, path) = rest.split_once('/')?;
    let path = decode(path).replace('/', "\\");
    let inside = !path.is_empty()
        && !path.starts_with('\\')
        && !path.contains(':')
        && !path.split('\\').any(|part| part == "..");
    inside.then(|| path.into())
}

/// Turns `%20` back into a space.
fn decode(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        let code = after
            .get(..2)
            .filter(|_| byte == b'%')
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, 16).ok());
        bytes.push(code.unwrap_or(byte));
        rest = if code.is_some() { &after[2..] } else { after };
    }
    String::from_utf8(bytes).unwrap_or_else(|_| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, file: Option<&str>) -> Item {
        Item {
            name: name.into(),
            icon: None,
            file: file.map(PathBuf::from),
            action: Action::Link(vec![1]),
        }
    }

    fn items(what: &str, count: usize) -> Vec<Item> {
        (0..count)
            .map(|index| item(&format!("{what} {index}"), None))
            .collect()
    }

    fn shape(sections: &[Section]) -> Vec<(&str, usize)> {
        sections
            .iter()
            .map(|section| (section.title.as_str(), section.items.len()))
            .collect()
    }

    #[test]
    fn files_are_named_as_windows_names_them() {
        for id in ["Microsoft.Windows.Explorer", "microsoft.windows.explorer"] {
            assert_eq!(file_name(id), "f01b4d95cf55d32a");
        }
        assert_eq!(file_name("Chrome"), "5d696d521de238c3");
        assert_eq!(file_name("308046B0AF4A39CB"), "6824f4a902c78fbd");
    }

    #[test]
    fn the_longest_known_folder_counts() {
        let folders = [
            ("C:\\Windows".to_owned(), "{W}"),
            ("C:\\Windows\\System32".to_owned(), "{S}"),
        ];
        let known = |path| with_known_folder(path, &folders);
        assert_eq!(
            known("c:\\windows\\system32\\notepad.exe").unwrap(),
            "{S}\\notepad.exe"
        );
        assert_eq!(
            known("C:\\Windows\\explorer.exe").unwrap(),
            "{W}\\explorer.exe"
        );
        assert_eq!(known("C:\\WindowsApps\\a.exe"), None);
        assert_eq!(known("C:\\Windowß"), None);
        assert_eq!(
            with_shorter_ids("Teams_8w!Teams.Work"),
            ["Teams_8w!Teams.Work", "Teams_8w!Teams"]
        );
        assert_eq!(with_shorter_ids("Chrome"), ["Chrome"]);
    }

    fn numbers(list: &[u32]) -> Vec<u8> {
        list.iter()
            .flat_map(|number| number.to_le_bytes())
            .collect()
    }

    fn text(text: &str) -> Vec<u8> {
        let units: Vec<u16> = text.encode_utf16().collect();
        let length = (units.len() as u16).to_le_bytes().into_iter();
        length
            .chain(units.into_iter().flat_map(u16::to_le_bytes))
            .collect()
    }

    /// Shortcuts of one byte each here. Zero is a line between others.
    fn one_byte(bytes: &[u8]) -> Option<(Option<u8>, usize)> {
        let byte = *bytes.first()?;
        Some(((byte != 0).then_some(byte), 1))
    }

    fn sample() -> Vec<u8> {
        let link = |byte: u8| [&LINK[..], &[byte]].concat();
        [
            numbers(&[VERSION, 4, 0, 0]),
            text("Up next"),
            numbers(&[2]),
            link(7),
            link(0),
            numbers(&[FOOTER, 1, 2, FOOTER, 1, 99, FOOTER, 2, 1]),
            link(9),
            numbers(&[FOOTER]),
        ]
        .concat()
    }

    #[test]
    fn reads_what_an_application_put_together() {
        let named = Category::Named("Up next".into(), vec![7]);
        let all = [named, Category::Recent, Category::Tasks(vec![9])];
        assert_eq!(custom(&sample(), one_byte), all);
        let mut newer = sample();
        newer[0] = 3;
        assert!(custom(&newer, one_byte).is_empty());
    }

    #[test]
    fn a_broken_list_gives_what_came_before() {
        let whole = sample();
        let all = custom(&whole, one_byte);
        for length in 0..whole.len() {
            let part = custom(&whole[..length], one_byte);
            assert!(all.starts_with(&part), "{length}");
        }
        for (place, value) in (0..whole.len()).flat_map(|place| [(place, 0), (place, 255)]) {
            let mut broken = whole.clone();
            broken[place] = value;
            custom(&broken, one_byte);
            // Nor may a shortcut that claims to be endless lead anywhere.
            custom(&broken, |_| Some((Some(1), usize::MAX)));
        }
    }

    fn list(version: u32, files: &[(u64, f32, u64, i32, &str)]) -> Vec<u8> {
        let mut bytes = numbers(&[version, files.len() as u32, 0, 0, 0, 0, 0, 0]);
        for &(id, uses, used_at, pin, path) in files {
            bytes.extend([0; 88]);
            bytes.extend(id.to_le_bytes());
            bytes.extend(uses.to_le_bytes());
            bytes.extend(used_at.to_le_bytes());
            bytes.extend(pin.to_le_bytes());
            if version > 1 {
                bytes.extend([0; 16]);
            }
            bytes.extend(text(path));
            if version > 1 {
                let extra = if path.contains("://") { 24 } else { 0 };
                bytes.extend(numbers(&[extra]));
                bytes.resize(bytes.len() + extra as usize, 0xab);
            }
        }
        bytes
    }

    #[test]
    fn reads_the_list_windows_keeps() {
        let files = [
            (1, 2.0, 100, -1, "https://example.com/a.docx"),
            (2, 5.0, 50, 1, "C:\\pinned.txt"),
            (3, f32::NAN, 300, -1, "C:\\late.txt"),
            (4, 9.0, 200, -1, "C:\\often.txt"),
            (5, 1.0, 10, 0, "C:\\first.txt"),
        ];
        for version in [1, 4, 6] {
            let bytes = list(version, &files);
            let found = entries(&bytes);
            assert_eq!(found.len(), 5);
            assert_eq!(found[1].path, "C:\\pinned.txt");
            let ids = |list: Vec<&Entry>| list.iter().map(|entry| entry.id).collect::<Vec<_>>();
            assert_eq!(ids(pinned(&found)), [5, 2]);
            assert_eq!(ids(recent(&found)), [3, 4, 1]);
            assert!(ids(frequent(&found)).ends_with(&[4, 1]));
            for length in 0..bytes.len() {
                assert!(entries(&bytes[..length]).len() < 5);
            }
        }
        assert!(entries(&numbers(&[6, u32::MAX, 0, 0, 0, 0, 0, 0])).is_empty());
    }

    #[test]
    fn there_is_always_room_for_tasks_and_pins() {
        let known = || Known {
            pinned: items("Pin", 60),
            recent: items("Recent", 12),
            frequent: items("Often", 12),
        };
        let own = vec![
            Category::Recent,
            Category::Named(" ".into(), items("Chat", 20)),
            Category::Tasks(items("Task", 4)),
        ];
        assert_eq!(
            shape(&arrange(Some(own), known())),
            [
                ("Pinned", MOST_PINNED),
                ("Recent", 5),
                ("", 5),
                ("Tasks", 4)
            ]
        );
        assert_eq!(shape(&arrange(None, known()))[1..], [("Recent", 5)]);
        // An application that shows only tasks wants nothing else.
        let tasks = vec![Category::Tasks(items("Task", 99))];
        let only = arrange(
            Some(tasks),
            Known {
                pinned: Vec::new(),
                ..known()
            },
        );
        assert_eq!(shape(&only), [("Tasks", MOST)]);
    }

    #[test]
    fn nothing_is_listed_twice() {
        let known = Known {
            pinned: vec![item("a.txt", Some("C:\\a.txt"))],
            recent: vec![
                item("a.txt", Some("c:\\A.TXT")),
                item("a.txt", Some("C:\\other\\a.txt")),
                item("", None),
            ],
            frequent: Vec::new(),
        };
        assert_eq!(shape(&arrange(None, known)), [("Pinned", 1), ("Recent", 1)]);
    }

    #[test]
    fn only_names_people_can_read_are_shown() {
        let is = |text: &str| readable(text).unwrap_or_default();
        assert_eq!(is("C:\\Users\\me\\sv.xml"), "sv.xml");
        assert_eq!(is("\\\\server\\share\\notes.txt"), "notes.txt");
        assert_eq!(is("C:\\"), "C:\\");
        for fine in ["New window", "Meeting 15:30", "Re: lunch"] {
            assert_eq!(is(fine), fine);
        }
        for odd in [
            " ",
            "slack://channel/?id=1",
            "tel:4442727",
            "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}",
            "knownfolder:{754AC886}",
        ] {
            assert_eq!(readable(odd), None, "{odd}");
        }
    }

    #[test]
    fn a_picture_never_leaves_its_package() {
        let file = |address| package_file(address, "ms-appx");
        assert_eq!(
            file("ms-appx:///Assets/New%20Chat.png"),
            Some("Assets\\New Chat.png".into())
        );
        assert_eq!(file("MS-APPX://host/a.png"), Some("a.png".into()));
        for bad in [
            "ms-appx:///../a.png",
            "ms-appx:///%2e%2e/a.png",
            "ms-appx:///C:/a.png",
            "ms-appx:////server/a.png",
            "ms-appx:///",
            "ms-appdata:///local/a.png",
            "é",
        ] {
            assert_eq!(file(bad), None, "{bad}");
        }
        assert_eq!(decode("100%"), "100%");
    }
}
