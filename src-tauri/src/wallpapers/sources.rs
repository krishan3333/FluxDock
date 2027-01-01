//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Where the pictures come from: each day's list for a section, and the
//! addresses. The start of a picture's id says which service has it. None of
//! them is told anything about the user except the size of the display.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    platform::http,
    utils::{Error, Result},
};

/// Nothing is ever asked of anybody else.
const HOSTS: [&str; 6] = [
    "www.bing.com",
    "wallhaven.cc",
    "th.wallhaven.cc",
    "w.wallhaven.cc",
    "picsum.photos",
    "fastly.picsum.photos",
];
/// Bing lists at most 8 days at a time, from up to 7 days back.
const BING_PAGES: [&str; 2] = ["idx=0&n=8", "idx=7&n=8"];
const PHOTOS: i64 = 24;
/// A section goes through this many pages of its best pictures, one a day.
const DAYS: i64 = 30;
/// Asked for at least this much, however large the display.
const ENOUGH: (u32, u32) = (3840, 2160);
pub const SMALL: (u32, u32) = (640, 360);

const LONGEST_LIST: usize = 512 * 1024;
const LARGEST_SMALL: usize = 2 * 1024 * 1024;
const LARGEST_PICTURE: usize = 40 * 1024 * 1024;
const LONGEST_TEXT: usize = 160;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Section {
    Calm,
    Nature,
    Space,
    City,
    Minimal,
    Anime,
    /// Bing's pictures of the day.
    Today,
    /// Photos from Unsplash, through Picsum.
    Photos,
}

impl Section {
    pub const ALL: [Self; 8] = [
        Self::Calm,
        Self::Nature,
        Self::Space,
        Self::City,
        Self::Minimal,
        Self::Anime,
        Self::Today,
        Self::Photos,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Calm => "calm",
            Self::Nature => "nature",
            Self::Space => "space",
            Self::City => "city",
            Self::Minimal => "minimal",
            Self::Anime => "anime",
            Self::Today => "today",
            Self::Photos => "photos",
        }
    }

    /// Wallhaven's kind (100 general, 010 anime) and what to look for. Without
    /// pictures of women, which keeps them to scenery.
    fn search(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Calm => Some(("010", "landscape%20-women")),
            Self::Nature => Some(("100", "nature%20landscape%20-women")),
            Self::Space => Some(("100", "space%20-women")),
            Self::City => Some(("100", "cityscape%20-women")),
            Self::Minimal => Some(("100", "minimalism%20-women")),
            Self::Anime => Some(("010", "anime%20-women")),
            Self::Today | Self::Photos => None,
        }
    }

    fn service(self) -> Service {
        match self {
            Self::Today => Service::Bing,
            Self::Photos => Service::Picsum,
            _ => Service::Wallhaven,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Service {
    Bing,
    Wallhaven,
    Picsum,
}

impl Service {
    fn name(self) -> &'static str {
        match self {
            Self::Bing => "Bing",
            Self::Wallhaven => "Wallhaven",
            Self::Picsum => "Picsum",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Picture {
    /// Safe as part of a file name and of an address.
    pub id: String,
    /// `None` for the user's own.
    pub service: Option<Service>,
    pub title: String,
    /// What it shows, or where.
    pub about: String,
    /// Who made it.
    pub author: String,
    /// Where the service shows it.
    pub page: String,
    /// Where it comes from, when the service knows.
    pub original: String,
    pub width: u32,
    pub height: u32,
    /// To show until the picture is there, written like `#a78bfa`.
    pub color: Option<String>,
}

/// An id becomes part of a path and of an address.
pub fn is_safe(id: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    let known = ["OHR.", "wh-", "ps-", "own-"]
        .iter()
        .any(|start| id.starts_with(start));
    known && id.len() <= 120 && id.chars().all(plain) && !id.contains("..")
}

fn list<'a>(value: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    value
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn text(value: &Value, key: &str) -> String {
    let text = value.get(key).and_then(Value::as_str).unwrap_or_default();
    let plain = text.chars().filter(|c| !c.is_control());
    let text: String = plain.take(LONGEST_TEXT).collect();
    text.trim().to_owned()
}

/// Only what a browser can be sent to safely.
fn link(value: &Value, key: &str) -> String {
    let address = value.get(key).and_then(Value::as_str).unwrap_or_default();
    let fine = address.starts_with("https://")
        && address.len() <= 300
        && address.bytes().all(|byte| byte.is_ascii_graphic());
    if fine {
        address.to_owned()
    } else {
        String::new()
    }
}

fn number(value: &Value, key: &str) -> u32 {
    let number = value.get(key).and_then(Value::as_u64).unwrap_or_default();
    number.try_into().unwrap_or_default()
}

/// `An old town (© Somebody/Agency)` is what it shows and who made it.
fn split_credit(text: &str) -> (String, String) {
    text.rsplit_once("(©")
        .map(|(about, author)| (about.trim(), author.trim().trim_end_matches(')')))
        .map_or((text.to_owned(), String::new()), |(about, author)| {
            (about.to_owned(), author.to_owned())
        })
}

fn parse_bing(answer: &Value) -> Vec<Picture> {
    let one = |image: &Value| {
        let base = image.get("urlbase")?.as_str()?;
        let id = base.strip_prefix("/th?id=")?.to_owned();
        let (about, author) = split_credit(&text(image, "copyright"));
        Some(Picture {
            id,
            service: Some(Service::Bing),
            title: text(image, "title"),
            about,
            author,
            page: link(image, "copyrightlink"),
            width: ENOUGH.0,
            height: ENOUGH.1,
            ..Default::default()
        })
    };
    list(answer, "images").filter_map(one).collect()
}

/// Those marked safe for work, and how many pages there are.
fn parse_wallhaven(answer: &Value) -> (Vec<Picture>, i64) {
    let one = |image: &Value| {
        let ending = match image.get("file_type")?.as_str()? {
            "image/jpeg" => "jpg",
            "image/png" => "png",
            _ => return None,
        };
        let id = image.get("id")?.as_str()?;
        let plain = id.len() >= 4 && id.chars().all(|c| c.is_ascii_alphanumeric());
        let is_color = |color: &&str| {
            color.len() == 7
                && color.starts_with('#')
                && color[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
        };
        let color = list(image, "colors").next().and_then(Value::as_str);
        let size = image.get("file_size").and_then(Value::as_u64);
        let fits = size.unwrap_or(0) < LARGEST_PICTURE as u64;
        (plain && fits && image.get("purity")?.as_str()? == "sfw").then(|| Picture {
            id: format!("wh-{id}-{ending}"),
            service: Some(Service::Wallhaven),
            page: format!("https://wallhaven.cc/w/{id}"),
            original: link(image, "source"),
            width: number(image, "dimension_x"),
            height: number(image, "dimension_y"),
            color: color.filter(is_color).map(str::to_owned),
            ..Default::default()
        })
    };
    let pages = answer.pointer("/meta/last_page").and_then(Value::as_i64);
    (
        list(answer, "data").filter_map(one).collect(),
        pages.unwrap_or(1).clamp(1, DAYS),
    )
}

fn parse_picsum(answer: &Value) -> Vec<Picture> {
    let one = |image: &Value| {
        let (width, height) = (number(image, "width"), number(image, "height"));
        let id: u32 = image.get("id")?.as_str()?.parse().ok()?;
        (width > height).then(|| Picture {
            id: format!("ps-{id}"),
            service: Some(Service::Picsum),
            author: text(image, "author"),
            page: link(image, "url"),
            width,
            height,
            ..Default::default()
        })
    };
    let all = answer.as_array().into_iter().flatten();
    all.filter_map(one).collect()
}

/// Those that can be used, each of them once.
fn usable(all: Vec<Picture>) -> Vec<Picture> {
    let mut usable: Vec<Picture> = Vec::new();
    for picture in all {
        if is_safe(&picture.id) && usable.iter().all(|known| known.id != picture.id) {
            usable.push(picture);
        }
    }
    usable
}

/// The page for a day, and how many times all pages were gone through before.
fn page_of(day: i64, pages: i64) -> (i64, usize) {
    (
        1 + day.rem_euclid(pages),
        day.div_euclid(pages).max(0) as usize,
    )
}

/// The shape to ask for. The picture is cut to the display exactly later.
fn shape((width, height): (u32, u32)) -> &'static str {
    match f64::from(width) / f64::from(height.max(1)) {
        shape if shape < 1.0 => "9x16",
        shape if shape > 2.0 => "21x9",
        _ => "16x9",
    }
}

fn wallhaven_search((kind, query): (&str, &str), page: i64, size: (u32, u32)) -> String {
    let (width, height) = (size.0.min(ENOUGH.0), size.1.min(ENOUGH.1));
    let shape = shape(size);
    format!(
        "https://wallhaven.cc/api/v1/search?q={query}&categories={kind}&purity=100\
         &sorting=favorites&atleast={width}x{height}&ratios={shape}&page={page}"
    )
}

/// In words for the user, who should know which service has the trouble.
fn explain(service: Service, error: Error) -> Error {
    let name = service.name();
    Error::Told(
        match error {
            Error::Unreachable => {
                format!("{name} did not answer. Check the connection and try again")
            }
            _ => format!("{name} has no pictures to give right now. Try again later"),
        }
        .into(),
    )
}

/// A day's pictures of a section, the one of that day first.
pub fn fetch(section: Section, day: i64, size: (u32, u32)) -> Result<Vec<Picture>> {
    let found = ask(section, day, size)
        .and_then(|found| {
            let found = usable(found);
            if found.is_empty() {
                Err(Error::BadAnswer)
            } else {
                Ok(found)
            }
        })
        .map_err(|error| explain(section.service(), error))?;
    Ok(found)
}

fn ask(section: Section, day: i64, size: (u32, u32)) -> Result<Vec<Picture>> {
    let json = |address: &str| -> Result<Value> {
        let answer = http::download(address, &HOSTS, LONGEST_LIST)?;
        serde_json::from_slice(&answer).map_err(|_| Error::BadAnswer)
    };
    if let Some(search) = section.search() {
        let ask = |page| json(&wallhaven_search(search, page, size)).map(|a| parse_wallhaven(&a));
        let (page, mut round) = page_of(day, DAYS);
        let (mut pictures, pages) = ask(page)?;
        if pages < DAYS {
            let right;
            (right, round) = page_of(day, pages);
            if right != page {
                pictures = ask(right)?.0;
            }
        }
        let count = pictures.len().max(1);
        pictures.rotate_left(round % count);
        return Ok(pictures);
    }
    if section == Section::Photos {
        let page = page_of(day, DAYS).0;
        let address = format!("https://picsum.photos/v2/list?page={page}&limit={PHOTOS}");
        return Ok(parse_picsum(&json(&address)?));
    }
    let mut all = Vec::new();
    for page in BING_PAGES {
        let address =
            format!("https://www.bing.com/HPImageArchive.aspx?format=js&{page}&mkt=en-US");
        all.extend(parse_bing(&json(&address)?));
    }
    Ok(all)
}

/// Where a picture is, at about this size (Wallhaven only has the whole one) or
/// as a small one. `None` for the user's own.
fn address(id: &str, size: (u32, u32), small: bool) -> Option<String> {
    if !is_safe(id) {
        return None;
    }
    let (width, height) = if small { SMALL } else { size };
    if let Some(rest) = id.strip_prefix("wh-") {
        let (name, ending) = rest.split_once('-')?;
        let folder = name.get(..2)?;
        return Some(if small {
            format!("https://th.wallhaven.cc/lg/{folder}/{name}.jpg")
        } else {
            format!("https://w.wallhaven.cc/full/{folder}/wallhaven-{name}.{ending}")
        });
    }
    if let Some(number) = id.strip_prefix("ps-") {
        return Some(format!(
            "https://picsum.photos/id/{number}/{width}/{height}.jpg"
        ));
    }
    id.starts_with("OHR.")
        .then(|| format!("https://www.bing.com/th?id={id}_UHD.jpg&w={width}&h={height}&rs=1&c=4"))
}

/// Downloads a picture file. It may be anything, so it has to be decoded before
/// it is used.
pub fn picture(id: &str, size: (u32, u32), small: bool) -> Result<Vec<u8>> {
    let address = address(id, size, small).ok_or(Error::FileGone)?;
    let limit = if small {
        LARGEST_SMALL
    } else {
        LARGEST_PICTURE
    };
    let service = match id.get(..3) {
        Some("wh-") => Service::Wallhaven,
        Some("ps-") => Service::Picsum,
        _ => Service::Bing,
    };
    http::download(&address, &HOSTS, limit).map_err(|error| explain(service, error))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::platform::picture::{self, Source};

    const HD: (u32, u32) = (1920, 1080);

    fn ids(pictures: &[Picture]) -> Vec<&str> {
        pictures.iter().map(|picture| picture.id.as_str()).collect()
    }

    #[test]
    fn bings_pictures_come_with_their_credit() {
        let found = usable(parse_bing(&json!({ "images": [
            { "urlbase": "/th?id=OHR.OldTown_EN-US123", "title": " An old town ",
              "copyright": "Mostar, Bosnia (\u{a9} Somebody/Agency)",
              "copyrightlink": "https://www.bing.com/search?q=Mostar" },
            { "urlbase": "/th?id=OHR.../../evil", "title": "x" },
            { "urlbase": "https://elsewhere/OHR.A_1" },
            { "urlbase": "/th?id=OHR.B_1", "copyrightlink": "javascript:alert(1)" },
            { "title": "no address" },
        ]})));
        assert_eq!(ids(&found), ["OHR.OldTown_EN-US123", "OHR.B_1"]);
        let first = &found[0];
        assert_eq!(first.title, "An old town");
        assert_eq!(
            (first.about.as_str(), first.author.as_str()),
            ("Mostar, Bosnia", "Somebody/Agency")
        );
        assert_eq!(first.page, "https://www.bing.com/search?q=Mostar");
        assert_eq!(found[1].page, "");
        assert!(parse_bing(&json!({})).is_empty());
    }

    #[test]
    fn wallhaven_gives_only_safe_pictures_it_can_show() {
        let (found, pages) = parse_wallhaven(&json!({ "meta": { "last_page": 12 }, "data": [
            { "id": "ly9qzq", "file_type": "image/jpeg", "purity": "sfw", "dimension_x": 3840,
              "dimension_y": 2160, "colors": ["#336600", "#000000"],
              "source": "https://example.org/a" },
            { "id": "9mjoy1", "file_type": "image/png", "purity": "sfw", "source": "http://x",
              "colors": ["url(x)"] },
            { "id": "aaaaaa", "file_type": "image/png", "purity": "sketchy" },
            { "id": "cccccc", "file_type": "image/png" },
            { "id": "../../x", "file_type": "image/png", "purity": "sfw" },
            { "id": "bbbbbb", "file_type": "video/mp4", "purity": "sfw" },
            { "id": "dddddd", "file_type": "image/png", "purity": "sfw",
              "file_size": 90_000_000 },
        ]}));
        assert_eq!(ids(&found), ["wh-ly9qzq-jpg", "wh-9mjoy1-png"]);
        assert_eq!(pages, 12);
        assert_eq!((found[0].width, found[0].height), (3840, 2160));
        assert_eq!(found[0].color.as_deref(), Some("#336600"));
        assert_eq!(found[0].original, "https://example.org/a");
        assert_eq!((found[1].color.as_ref(), &*found[1].original), (None, ""));
        assert_eq!(parse_wallhaven(&json!({})), (vec![], 1));
    }

    #[test]
    fn photos_are_the_wide_ones_with_their_maker() {
        let found = parse_picsum(&json!([
            { "id": "1015", "author": "Someone", "width": 6000, "height": 4000,
              "url": "https://unsplash.com/photos/x" },
            { "id": "7", "author": "Other", "width": 3000, "height": 4000 },
            { "id": "x/..", "author": "Other", "width": 6000, "height": 4000 },
        ]));
        assert_eq!(ids(&found), ["ps-1015"]);
        assert_eq!(found[0].author, "Someone");
    }

    #[test]
    fn every_day_has_another_page_until_all_were_shown() {
        let pages: Vec<_> = (0..12).map(|day| page_of(20_000 + day, 12).0).collect();
        assert!((1..=12).all(|page| pages.contains(&page)));
        // The next time round, another of the page's pictures comes first.
        let (first, second) = (page_of(20_000, 12), page_of(20_012, 12));
        assert_eq!((second.0, second.1), (first.0, first.1 + 1));
    }

    #[test]
    fn searches_ask_for_safe_pictures_as_large_as_the_display() {
        for section in Section::ALL {
            let Some(search) = section.search() else {
                continue;
            };
            let address = wallhaven_search(search, 3, HD);
            assert!(address.contains("purity=100&"), "{address}");
            assert!(address.contains("atleast=1920x1080&ratios=16x9"));
            assert!(!address.contains(' '));
        }
        assert_eq!(shape((3440, 1440)), "21x9");
        assert_eq!(shape((1080, 1920)), "9x16");
        assert!(wallhaven_search(("1", "a"), 1, (7680, 4320)).contains("3840x2160"));
    }

    #[test]
    fn addresses_stay_with_the_services() {
        let whole = |id| address(id, HD, false);
        assert_eq!(
            whole("wh-ly9qzq-png").unwrap(),
            "https://w.wallhaven.cc/full/ly/wallhaven-ly9qzq.png"
        );
        assert_eq!(
            address("wh-ly9qzq-png", HD, true).unwrap(),
            "https://th.wallhaven.cc/lg/ly/ly9qzq.jpg"
        );
        assert_eq!(
            whole("ps-1015").unwrap(),
            "https://picsum.photos/id/1015/1920/1080.jpg"
        );
        assert!(whole("OHR.A_1")
            .unwrap()
            .ends_with("&w=1920&h=1080&rs=1&c=4"));
        for wrong in ["wh-ly", "x-1", "OHR.a/../b", "OHR.a&url=evil", "own-123"] {
            assert_eq!(whole(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn names_are_the_same_in_files_and_for_the_ui() {
        for section in Section::ALL {
            assert_eq!(serde_json::to_value(section).unwrap(), section.name());
        }
    }

    /// Changes nothing on this computer.
    #[test]
    #[ignore = "asks the services on the internet"]
    fn every_section_gives_pictures() {
        for section in Section::ALL {
            let found = fetch(section, 20_454, HD).unwrap();
            let tomorrow = fetch(section, 20_455, HD).unwrap();
            let id = &found[0].id;
            let small = picture(id, HD, true).unwrap();
            picture::read(Source::Bytes(&small), 640).unwrap();
            let whole = picture(id, HD, false).unwrap();
            let cut = picture::read_cut(Source::Bytes(&whole), HD).unwrap();
            assert_eq!((cut.width, cut.height), HD);
            println!(
                "{section:?}: {} pictures, {} KB, new tomorrow: {}",
                found.len(),
                whole.len() / 1024,
                tomorrow[0] != found[0]
            );
        }
    }
}
