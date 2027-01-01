//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! The words of a song with their times, from LRCLIB. It is sent the title and
//! the artist; how long the song lasts is only compared here.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{
    platform::http,
    utils::{address::encode, Error, Result},
};

const HOST: &str = "lrclib.net";
/// Many times the size of a real answer, which lists up to twenty recordings.
const LONGEST_ANSWER: usize = 2 * 1024 * 1024;
/// A recording must be this close in length to be the same one.
const SLACK: f64 = 3.0;
const LONGEST_TERM: usize = 200;
const MOST_LINES: usize = 2000;
const LONGEST_LINE: usize = 300;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Line {
    /// Milliseconds from the beginning.
    pub at: u32,
    /// Empty while nobody sings.
    pub text: String,
}

/// One recording of a song.
#[derive(Clone, Debug, PartialEq)]
pub struct Recording {
    /// Seconds.
    duration: f64,
    lines: Vec<Line>,
}

/// Parses "[mm:ss]" / "[mm:ss.xx]" / "[mm:ss.xxx]" stamps (several per line
/// allowed). Lines without a valid stamp, like "[ar:...]", are ignored.
fn parse(s: &str) -> Vec<Line> {
    let mut out = Vec::new();
    let mut offset = 0i32;
    for raw in s.strip_prefix('\u{feff}').unwrap_or(s).lines() {
        if let Some(value) = raw
            .trim()
            .strip_prefix("[offset:")
            .and_then(|s| s.strip_suffix(']'))
        {
            if let Ok(ms) = value.trim().parse() {
                offset = ms;
            }
            continue;
        }
        let mut rest = raw;
        let mut stamps = Vec::new();
        while let Some(after) = rest.trim_start().strip_prefix('[') {
            let Some(end) = after.find(']') else { break };
            match parse_stamp(&after[..end]) {
                Some(ms) => stamps.push(ms),
                None => break,
            }
            rest = &after[end + 1..];
        }
        let text = rest.trim();
        out.extend(stamps.into_iter().map(|at| Line {
            at,
            text: text.chars().take(LONGEST_LINE).collect(),
        }));
        if out.len() > MOST_LINES {
            break;
        }
    }
    out.sort_by_key(|l| l.at);
    // Positive LRC offsets bring the text forward. Sort before clamping at zero.
    if offset != 0 {
        for line in &mut out {
            line.at = (i64::from(line.at) - i64::from(offset)).clamp(0, i64::from(u32::MAX)) as u32;
        }
    }
    out
}

fn parse_stamp(t: &str) -> Option<u32> {
    let (mm, rest) = t.split_once(':')?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(mm.trim()) || rest.ends_with('.') {
        return None;
    }
    let mm: u32 = mm.trim().parse().ok()?;
    let (ss, frac) = rest.split_once('.').unwrap_or((rest, ""));
    if !digits(ss) {
        return None;
    }
    let ss: u32 = ss.parse().ok()?;
    if ss >= 60 || !frac.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let frac_ms = match frac.len() {
        0 => 0,
        1 => frac.parse::<u32>().ok()? * 100,
        2 => frac.parse::<u32>().ok()? * 10,
        _ => frac[..3].parse::<u32>().ok()?,
    };
    let ms = u64::from(mm) * 60_000 + u64::from(ss) * 1000 + u64::from(frac_ms);
    u32::try_from(ms).ok()
}

/// Words that mark a bracketed part of a video title as noise, as in
/// "(Official Video)" or "[Lyrics]".
const TITLE_NOISE: [&str; 6] = ["official", "video", "audio", "lyric", "visuali", "remaster"];

fn strip_noise(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find(['(', '[']) {
        let close = if rest.as_bytes()[i] == b'(' { ')' } else { ']' };
        let Some(j) = rest[i..].find(close) else {
            break;
        };
        let inner = rest[i + 1..i + j].to_lowercase();
        out.push_str(&rest[..i]);
        let short = inner
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| matches!(w, "hd" | "4k" | "mv"));
        if !short && !TITLE_NOISE.iter().any(|w| inner.contains(w)) {
            out.push_str(&rest[i..=i + j]);
        }
        rest = &rest[i + j + 1..];
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Song and artist from a video-style title: "Artist - Song (Official
/// Video)" by channel "ArtistVEVO" becomes ("Song", "Artist"). Used for a
/// second search when the plain title and artist find nothing.
fn clean_terms(title: &str, artist: &str) -> (String, String) {
    let mut t = strip_noise(title);
    if let Some((left, _)) = t.split_once(" | ") {
        t = left.trim().to_string();
    }
    // Apple Music writes the album behind the artist.
    let artist = artist
        .split_once(" \u{2014} ")
        .map_or(artist, |(artist, _)| artist);
    let mut a = artist.trim().trim_end_matches(" - Topic").to_string();
    if a.len() > 4 && a.to_ascii_lowercase().ends_with("vevo") {
        a.truncate(a.len() - 4);
        a = a.trim().to_string();
    }
    if let Some((left, right)) = [" - ", " – ", " — "]
        .iter()
        .filter_map(|sep| t.split_once(sep))
        .min_by_key(|(left, _)| left.len())
    {
        a = left.trim().to_string();
        t = right.trim().to_string();
    }
    (t, a)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Found {
    duration: Option<f64>,
    synced_lyrics: Option<String>,
}

fn read(body: &[u8]) -> Result<Vec<Recording>> {
    let found: Vec<Found> = serde_json::from_slice(body).map_err(|error| {
        // Only what kind: the text could name the song.
        log::warn!("The lyrics could not be read: {:?} error", error.classify());
        Error::BadAnswer
    })?;
    let recording = |found: Found| {
        let lines = parse(&found.synced_lyrics?);
        (!lines.is_empty()).then(|| Recording {
            duration: found.duration.unwrap_or(0.0),
            lines,
        })
    };
    Ok(found.into_iter().filter_map(recording).collect())
}

fn search(title: &str, artist: &str) -> Result<Vec<Recording>> {
    let term = |text: &str| encode(&text.chars().take(LONGEST_TERM).collect::<String>());
    let path = format!(
        "/api/search?track_name={}&artist_name={}",
        term(title),
        term(artist)
    );
    read(&http::get(HOST, &path, LONGEST_ANSWER)?)
}

/// The recording that lasts as long as what is playing, or the first one if
/// that is not known.
pub fn pick(recordings: &[Recording], duration: Option<Duration>) -> &[Line] {
    let fits = |recording: &&Recording| {
        duration.is_none_or(|time| (recording.duration - time.as_secs_f64()).abs() <= SLACK)
    };
    let found = recordings.iter().find(fits);
    found.map_or(&[], |recording| &recording.lines)
}

/// Asks LRCLIB, a second time with the title tidied up if the first finds
/// nothing of that length. Blocks.
pub fn look_up(title: &str, artist: &str, duration: Option<Duration>) -> Result<Vec<Recording>> {
    let mut found = search(title, artist)?;
    let (tidy_title, tidy_artist) = clean_terms(title, artist);
    let same = tidy_title == title.trim() && tidy_artist == artist.trim();
    if pick(&found, duration).is_empty() && !same && !tidy_title.is_empty() {
        found.extend(search(&tidy_title, &tidy_artist)?);
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_titles_are_cleaned_into_song_and_artist() {
        let c = |t: &str, a: &str| clean_terms(t, a);
        assert_eq!(
            c(
                "Ariana Grande - 7 rings (Official Video)",
                "ArianaGrandeVevo"
            ),
            ("7 rings".into(), "Ariana Grande".into())
        );
        assert_eq!(
            c("Blinding Lights [Official Audio]", "The Weeknd - Topic"),
            ("Blinding Lights".into(), "The Weeknd".into())
        );
        assert_eq!(
            c("Dark Romance | Playlist", "Beautii"),
            ("Dark Romance".into(), "Beautii".into())
        );
        assert_eq!(
            c("Yesterday", "The Beatles"),
            ("Yesterday".into(), "The Beatles".into())
        );
    }

    fn l(at: u32, text: &str) -> Line {
        Line {
            at,
            text: text.into(),
        }
    }

    #[test]
    fn parses_multiple_stamps_per_line() {
        let v = parse("[00:12.50][01:02]Chorus\n[00:05.1] Verse one ");
        assert_eq!(
            v,
            [
                l(5_100, "Verse one"),
                l(12_500, "Chorus"),
                l(62_000, "Chorus")
            ]
        );
    }

    #[test]
    fn ignores_metadata_tags() {
        let v = parse("[ar:Someone]\n[ti:Song]\n[length: 03:20]\n[00:01.00]Hi\nno stamp here");
        assert_eq!(v, [l(1_000, "Hi")]);
    }

    #[test]
    fn stamps_outside_the_timeline_do_not_wrap_to_the_start() {
        let v = parse("[71582:47.295]last\n[71582:47.296]overflow\n[00:01]first");
        assert_eq!(v, [l(1_000, "first"), l(u32::MAX, "last")]);
        assert_eq!(parse_stamp("4294967295:59"), None);
    }

    #[test]
    fn three_digit_fractions_are_milliseconds() {
        assert_eq!(parse("[00:01.250]x"), [l(1_250, "x")]);
    }

    #[test]
    fn a_bom_does_not_hide_the_first_line() {
        let lines = parse("\u{feff}[00:01]one\r\n[00:02]two");
        assert_eq!(lines, [l(1000, "one"), l(2000, "two")]);
    }

    #[test]
    fn repeated_stamps_with_spaces_share_the_same_text() {
        let lines = parse("[00:07] \t[00:03] Chorus\n[00:09] [Outro]");
        assert_eq!(
            lines,
            [l(3000, "Chorus"), l(7000, "Chorus"), l(9000, "[Outro]")]
        );
    }

    #[test]
    fn only_digits_make_up_a_timestamp() {
        for bad in ["+1:02", "01:+2", "1:02.", "1:2.3x", "01:60", "01:12.３"] {
            assert_eq!(parse_stamp(bad), None, "{bad}");
        }
        assert_eq!(parse_stamp("1:02.3456"), Some(62_345));
    }

    #[test]
    fn an_offset_applies_to_the_whole_track_even_after_the_first_verse() {
        assert_eq!(
            parse("[00:01]one\n[offset:+250]\n[00:02]two"),
            [l(750, "one"), l(1750, "two")]
        );
        assert_eq!(parse("[offset:-500]\n[00:01]one"), [l(1500, "one")]);
        assert_eq!(parse("[offset:bad]\n[00:01]one"), [l(1000, "one")]);
        assert_eq!(parse("[offset:1500]\n[00:01]one"), [l(0, "one")]);
    }

    #[test]
    fn an_offset_keeps_the_order_and_never_wraps() {
        let lines = parse("[offset:2000]\n[00:02]b\n[00:01]a\n[00:03]c");
        assert_eq!(lines[1].text, "b");
        assert_eq!(parse("[offset:-1]\n[71582:47.295]x"), [l(u32::MAX, "x")]);
    }

    #[test]
    fn short_video_markers_only_match_whole_words() {
        assert_eq!(
            strip_noise("Song (Birthday Mix) [HD]"),
            "Song (Birthday Mix)"
        );
        assert_eq!(
            strip_noise("Song (Nightdrive) [4K MV]"),
            "Song (Nightdrive)"
        );
        assert_eq!(strip_noise("Song [Official Visualizer]"), "Song");
    }

    #[test]
    fn a_later_hyphen_in_a_track_name_does_not_replace_the_artist() {
        let (song, artist) = clean_terms("Ada — June - Live (Official Audio)", "channel");
        assert_eq!(artist, "Ada");
        assert_eq!(song, "June - Live");
    }

    #[test]
    fn a_suffix_without_an_artist_does_not_make_the_query_empty() {
        assert_eq!(
            clean_terms("Song [HD]", "VEVO"),
            ("Song".into(), "VEVO".into())
        );
        assert_eq!(
            clean_terms("Song", "AdaVeVo"),
            ("Song".into(), "Ada".into())
        );
        assert_eq!(
            clean_terms("Song", "Ada - Topic"),
            ("Song".into(), "Ada".into())
        );
    }

    fn recording(duration: f64, text: &str) -> Recording {
        Recording {
            duration,
            lines: vec![l(0, text)],
        }
    }

    #[test]
    fn the_recording_of_the_same_length_is_picked() {
        let found = [recording(354.0, "album"), recording(200.0, "single")];
        let pick = |seconds| pick(&found, seconds).first().map(|line| line.text.as_str());
        assert_eq!(pick(Some(Duration::from_secs(202))), Some("single"));
        assert_eq!(pick(Some(Duration::from_secs(300))), None);
        assert_eq!(pick(None), Some("album"));
    }

    #[test]
    fn answers_without_times_are_left_out() {
        let body = br#"[{"duration":10,"syncedLyrics":null,"plainLyrics":"x"},
            {"duration":20.5,"syncedLyrics":"[00:01]Hi"}, {"syncedLyrics":"no times"}]"#;
        assert_eq!(
            read(body).unwrap(),
            [Recording {
                duration: 20.5,
                lines: vec![l(1000, "Hi")]
            }]
        );
        assert!(read(b"<html>").is_err());
        assert_eq!(read(b"[]").unwrap(), []);
    }

    #[test]
    fn the_album_is_not_part_of_the_artist() {
        assert_eq!(
            clean_terms("Song", "Ada \u{2014} First Album"),
            ("Song".into(), "Ada".into())
        );
    }

    #[test]
    #[ignore = "asks LRCLIB for the words of a well-known song"]
    fn finds_a_well_known_song() {
        let length = Some(Duration::from_secs(354));
        let found = look_up("Bohemian Rhapsody", "Queen", length).unwrap();
        assert!(pick(&found, length).len() > 20);
    }
}
