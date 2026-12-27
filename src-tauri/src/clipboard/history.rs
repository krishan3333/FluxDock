//! The rules of the history: order, limits and pins.

use std::{
    path::PathBuf,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;

/// Pinned ones are not counted.
const MOST: usize = 60;
/// All pictures together, as they are kept: compressed.
const MOST_PICTURE_BYTES: usize = 64 * 1024 * 1024;
/// The list shows only the beginning of a long text.
const PREVIEW: usize = 4000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub png: Arc<[u8]>,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Content {
    Text(String),
    Files(Vec<PathBuf>),
    Image(Picture),
}

/// Something another program put on the clipboard.
pub struct Copied {
    pub content: Content,
    /// The name of that program.
    pub source: Option<String>,
}

#[derive(Clone)]
struct Clip {
    id: u64,
    content: Content,
    source: Option<String>,
    /// Milliseconds since 1970; zero for pins from an earlier session.
    at: u64,
    pinned: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipView {
    id: u64,
    kind: &'static str,
    /// The beginning of a text, or one path in each line.
    text: String,
    /// Characters, files or bytes.
    size: usize,
    /// Of a picture, in pixels.
    width: u32,
    height: u32,
    source: Option<String>,
    at: u64,
    pinned: bool,
}

/// Latest first.
#[derive(Clone, Default)]
pub struct History {
    clips: Vec<Clip>,
    last_id: u64,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_millis() as u64)
}

impl History {
    pub fn with_pins(texts: Vec<String>) -> Self {
        let mut history = Self::default();
        for text in texts.into_iter().rev() {
            history.insert(Content::Text(text), None, 0, true);
        }
        history
    }

    fn insert(&mut self, content: Content, source: Option<String>, at: u64, pinned: bool) {
        self.last_id += 1;
        let clip = Clip {
            id: self.last_id,
            content,
            source,
            at,
            pinned,
        };
        self.clips.insert(0, clip);
    }

    /// Copying the same thing again only moves it to the front.
    pub fn add(&mut self, Copied { content, source }: Copied) {
        let known = self.clips.iter().position(|clip| clip.content == content);
        let pinned = known.is_some_and(|at| self.clips.remove(at).pinned);
        self.insert(content, source, now(), pinned);
        self.trim();
    }

    fn trim(&mut self) {
        let (mut count, mut bytes) = (0, 0);
        self.clips.retain(|clip| {
            if clip.pinned {
                return true;
            }
            count += 1;
            if let Content::Image(picture) = &clip.content {
                bytes += picture.png.len();
                // The latest one always stays, however large it is.
                return count == 1 || (count <= MOST && bytes <= MOST_PICTURE_BYTES);
            }
            count <= MOST
        });
    }

    pub fn find(&self, id: u64) -> Option<&Content> {
        let clip = self.clips.iter().find(|clip| clip.id == id)?;
        Some(&clip.content)
    }

    /// Moves one to the front, because it was used again.
    pub fn touch(&mut self, id: u64) {
        if let Some(at) = self.clips.iter().position(|clip| clip.id == id) {
            let mut clip = self.clips.remove(at);
            clip.at = now();
            self.clips.insert(0, clip);
        }
    }

    pub fn set_pinned(&mut self, id: u64, pinned: bool) {
        if let Some(clip) = self.clips.iter_mut().find(|clip| clip.id == id) {
            clip.pinned = pinned;
        }
        self.trim();
    }

    pub fn remove(&mut self, id: u64) {
        self.clips.retain(|clip| clip.id != id);
    }

    pub fn clear(&mut self) {
        self.clips.retain(|clip| clip.pinned);
    }

    /// Only these outlive the session.
    pub fn pinned_texts(&self) -> Vec<&str> {
        let texts = self.clips.iter().filter(|clip| clip.pinned);
        texts
            .filter_map(|clip| match &clip.content {
                Content::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    pub fn view(&self) -> Vec<ClipView> {
        self.clips.iter().map(Clip::view).collect()
    }
}

impl Clip {
    fn view(&self) -> ClipView {
        let (mut width, mut height) = (0, 0);
        let (kind, text, size) = match &self.content {
            Content::Text(text) => (
                "text",
                text.chars().take(PREVIEW).collect(),
                text.chars().count(),
            ),
            Content::Files(paths) => {
                let names: Vec<_> = paths.iter().map(|path| path.to_string_lossy()).collect();
                ("files", names.join("\n"), paths.len())
            }
            Content::Image(picture) => {
                (width, height) = (picture.width, picture.height);
                ("image", String::new(), picture.png.len())
            }
        };
        ClipView {
            id: self.id,
            kind,
            text,
            size,
            width,
            height,
            source: self.source.clone(),
            at: self.at,
            pinned: self.pinned,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Copied {
        Copied {
            content: Content::Text(text.into()),
            source: None,
        }
    }

    fn image(byte: u8, size: usize) -> Copied {
        Copied {
            content: Content::Image(Picture {
                png: vec![byte; size].into(),
                width: 1,
                height: 1,
            }),
            source: None,
        }
    }

    fn texts(history: &History) -> Vec<String> {
        history.view().into_iter().map(|clip| clip.text).collect()
    }

    #[test]
    fn the_same_thing_is_listed_once_and_keeps_its_pin() {
        let mut history = History::default();
        history.add(text("a"));
        let id = history.view()[0].id;
        history.set_pinned(id, true);
        history.add(text("b"));
        history.add(text("a"));
        assert_eq!(texts(&history), ["a", "b"]);
        assert!(history.view()[0].pinned);
        history.touch(history.view()[1].id);
        assert_eq!(texts(&history), ["b", "a"]);
    }

    #[test]
    fn old_ones_go_but_pins_stay() {
        let mut history = History::default();
        history.add(text("keep"));
        history.set_pinned(history.view()[0].id, true);
        for number in 0..MOST + 5 {
            history.add(text(&number.to_string()));
        }
        assert_eq!(history.view().len(), MOST + 1);
        assert_eq!(texts(&history).last().unwrap(), "keep");
        assert_eq!(history.pinned_texts(), ["keep"]);
        history.clear();
        assert_eq!(texts(&history), ["keep"]);
        history.remove(history.view()[0].id);
        assert!(history.view().is_empty());
    }

    #[test]
    fn pictures_share_a_limit() {
        let mut history = History::default();
        history.add(text("a"));
        for byte in 0..4 {
            history.add(image(byte, MOST_PICTURE_BYTES / 3));
        }
        let kinds: Vec<_> = history.view().iter().map(|clip| clip.kind).collect();
        assert_eq!(kinds, ["image", "image", "image", "text"]);
        history.add(image(9, MOST_PICTURE_BYTES + 1));
        let kinds: Vec<_> = history.view().iter().map(|clip| clip.kind).collect();
        assert_eq!(kinds, ["image", "text"]);
    }

    #[test]
    fn pins_return_in_their_order() {
        let history = History::with_pins(vec!["a".into(), "b".into()]);
        assert_eq!(history.pinned_texts(), ["a", "b"]);
    }

    #[test]
    fn long_texts_are_cut_in_the_list_only() {
        let long = "é".repeat(PREVIEW + 10);
        let mut history = History::default();
        history.add(text(&long));
        let view = &history.view()[0];
        assert_eq!(
            (view.text.chars().count(), view.size),
            (PREVIEW, PREVIEW + 10)
        );
        assert_eq!(history.find(view.id), Some(&Content::Text(long)));
    }
}
