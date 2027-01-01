//! What the hub's Music page needs beyond the island: the programs to choose
//! between, and the words of the song.
//!
//! Nothing is sent until the user turns the lyrics on. Then the title and the
//! artist of what plays go to LRCLIB, once for each song while the words can be
//! seen. What it answers is kept in memory only.

mod lyrics;

use std::{
    collections::VecDeque,
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
};

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::{
    applications::{AppIdentity, LaunchTarget},
    commands,
    dock::DockState,
    island::Island,
    platform::{apps_folder, watcher::Watcher},
    utils::{Error, Result},
};
use lyrics::{Line, Recording};

/// Songs whose words are remembered.
const MOST_SONGS: usize = 40;

#[derive(Debug, Serialize)]
pub struct SourceView {
    key: u32,
    name: String,
    /// The application whose icon to show, if it is known.
    app: Option<String>,
    playing: bool,
    current: bool,
}

/// A program by what Windows calls its media session: an id from the Start
/// menu, the name of its file, or, for some browsers, only a name.
fn identify(state: &DockState, app: &str) -> Option<AppIdentity> {
    let name = app.to_lowercase();
    if name.ends_with(".exe") {
        let open = state.app_with_file(&name);
        return open.or_else(|| apps_folder::find(app));
    }
    apps_folder::find(app).or_else(|| state.app_with_file(&format!("{name}.exe")))
}

/// `Spotify.exe` and `SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify` are both
/// Spotify, should Windows not know the program.
fn plain_name(app: &str) -> String {
    let name = app.rsplit(['\\', '!']).next().unwrap_or(app);
    let stem = Path::new(name).file_stem().unwrap_or_default();
    let name = match name.to_lowercase().ends_with(".exe") {
        true => stem.to_string_lossy().into_owned(),
        false => name.to_owned(),
    };
    let mut letters = name.chars();
    let first = letters.next().map(|first| first.to_uppercase());
    first
        .map(|first| first.chain(letters).collect())
        .unwrap_or_else(|| "A program".into())
}

/// Every program that plays something, or could go on to.
#[tauri::command(async)]
pub fn media_sources(state: State<DockState>, island: State<Island>) -> Vec<SourceView> {
    let view = |source: crate::island::Source| {
        let identity = identify(&state, &source.app);
        SourceView {
            key: source.key,
            name: identity
                .as_ref()
                .map_or_else(|| plain_name(&source.app), |app| app.name.clone()),
            app: identity.map(|app| app.id),
            playing: source.playing,
            current: source.current,
        }
    };
    island.sources().into_iter().map(view).collect()
}

#[tauri::command]
pub fn choose_media_source(island: State<Island>, key: u32) {
    island.media.choose(key);
}

/// Brings the program that plays to the front.
#[tauri::command(async)]
pub fn show_media_source(
    state: State<DockState>,
    watcher: State<Watcher>,
    island: State<Island>,
    key: u32,
) -> Result<()> {
    let sources = island.sources();
    let source = sources.iter().find(|source| source.key == key);
    let app = &source.ok_or(Error::UnknownApp)?.app;
    let AppIdentity { id, target, .. } = identify(&state, app).ok_or(Error::UnknownApp)?;
    match target {
        // It plays already, so without a window it must not be started again.
        LaunchTarget::Executable(_) if state.window_of(&id).is_none() => Err(Error::WindowGone),
        target => commands::show_app(&state, &watcher, &id, target),
    }
}

/// The words of what is playing.
#[derive(Debug, Serialize)]
pub struct LyricsView {
    /// What they belong to, as it may have changed meanwhile.
    title: String,
    artist: String,
    /// Empty when there are none with times.
    lines: Vec<Line>,
}

struct Song {
    title: String,
    artist: String,
    recordings: Vec<Recording>,
}

#[derive(Default)]
pub struct Lyrics {
    songs: Mutex<VecDeque<Song>>,
    /// Held while asking, so that happens once at a time.
    asking: Mutex<()>,
}

impl Lyrics {
    fn songs(&self) -> MutexGuard<'_, VecDeque<Song>> {
        self.songs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn known(&self, title: &str, artist: &str) -> Option<Vec<Recording>> {
        let songs = self.songs();
        let song = songs
            .iter()
            .find(|song| song.title == title && song.artist == artist);
        song.map(|song| song.recordings.clone())
    }

    fn remember(&self, song: Song) {
        let mut songs = self.songs();
        songs.push_front(song);
        songs.truncate(MOST_SONGS);
    }

    /// The user turned them off.
    pub fn forget(&self) {
        self.songs().clear();
    }
}

/// Asks for the words of what is playing, unless they are known. Refused while
/// the user does not want them.
#[tauri::command(async)]
pub fn lyrics(
    app: AppHandle,
    island: State<Island>,
    lyrics: State<Lyrics>,
) -> Result<Option<LyricsView>> {
    let wanted = || app.state::<DockState>().preferences().lyrics;
    if !wanted() {
        return Err(Error::told("Turn on the lyrics first"));
    }
    let _asking = lyrics.asking.lock().unwrap_or_else(PoisonError::into_inner);
    // Only now, as the song may have changed while another was looked up.
    let Some((track, duration)) = island.track() else {
        return Ok(None);
    };
    let (title, artist) = (track.title, track.artist);
    if title.trim().is_empty() || artist.trim().is_empty() {
        return Ok(Some(LyricsView {
            title,
            artist,
            lines: Vec::new(),
        }));
    }
    let recordings = match lyrics.known(&title, &artist) {
        Some(recordings) => recordings,
        None => {
            let recordings = lyrics::look_up(&title, &artist, duration)?;
            if wanted() {
                lyrics.remember(Song {
                    title: title.clone(),
                    artist: artist.clone(),
                    recordings: recordings.clone(),
                });
            }
            recordings
        }
    };
    Ok(Some(LyricsView {
        lines: lyrics::pick(&recordings, duration).to_vec(),
        title,
        artist,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_programs_still_have_a_name() {
        assert_eq!(plain_name("Spotify.exe"), "Spotify");
        assert_eq!(plain_name("vlc.EXE"), "Vlc");
        assert_eq!(
            plain_name("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"),
            "Spotify"
        );
        assert_eq!(plain_name("c:\\music\\player.exe"), "Player");
        assert_eq!(plain_name("308046B0AF4A39CB"), "308046B0AF4A39CB");
        assert_eq!(plain_name(""), "A program");
    }

    #[test]
    fn only_the_latest_songs_are_remembered() {
        let lyrics = Lyrics::default();
        for number in 0..=MOST_SONGS {
            lyrics.remember(Song {
                title: number.to_string(),
                artist: "a".into(),
                recordings: Vec::new(),
            });
        }
        assert!(lyrics.known("0", "a").is_none());
        assert!(lyrics.known("1", "a").is_some());
        assert!(lyrics.known("1", "b").is_none());
        lyrics.forget();
        assert!(lyrics.known("1", "a").is_none());
    }
}
