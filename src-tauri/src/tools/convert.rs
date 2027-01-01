//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Converts files the user chose. A new file goes beside the original, which is
//! only ever read.

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use super::{
    documents, failed,
    files::{self, Unfinished},
    formats::{Kind, To},
    pdf::{self, Page},
    Halt, Job, Step,
};
use crate::platform::{
    picture::{self, Format, Source},
    transcode,
};

const UNREADABLE: &str = "Windows cannot read that picture";
const NO_ROOM: &str = "That folder cannot be written to";
/// Larger than any camera's pictures; those that are not are kept as they are.
const LONGEST_SIDE: u32 = 30_000;
/// What fits into memory as one PDF.
const MOST_PAGES: usize = 200;

/// How it went.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    pub made: Vec<PathBuf>,
    /// Those that could not be converted.
    pub failed: Vec<PathBuf>,
    /// Why the first one could not.
    pub why: Option<String>,
    pub stopped: bool,
}

/// One after another, or several pictures into one PDF. One that cannot be
/// converted does not keep the others from it. `work` is a folder to work in.
pub fn convert(files: &[PathBuf], kind: Kind, to: To, work: &Path, job: Job) -> Outcome {
    let together = kind == Kind::Picture && to == To::Pdf;
    let lots: Vec<_> = files
        .chunks(if together { files.len().max(1) } else { 1 })
        .collect();
    let mut outcome = Outcome::default();
    let share = 1.0 / lots.len().max(1) as f32;
    for (index, lot) in lots.iter().enumerate() {
        let part = job.part(index as f32 * share, share);
        let made = part.check().and_then(|()| make(lot, kind, to, work, part));
        match made {
            Ok(file) => outcome.made.push(file),
            Err(Halt::Stopped) => {
                outcome.stopped = true;
                break;
            }
            Err(Halt::Failed(why)) => {
                outcome.why.get_or_insert(why);
                outcome.failed.push(lot[0].clone());
            }
        }
        part.tell(1.0);
    }
    outcome
}

fn make(lot: &[PathBuf], kind: Kind, to: To, work: &Path, job: Job) -> Step<PathBuf> {
    let no_room = |error| failed(NO_ROOM, error);
    let first = &lot[0];
    let (Some(folder), Some(stem)) = (first.parent(), first.file_stem()) else {
        return Err(Halt::Failed("That file has no name".into()));
    };
    let (stem, ending) = (stem.to_string_lossy(), to.ending());
    if kind.is_document() {
        return documents::make(first, kind, to, work, job, |made| {
            files::place(made, folder, &stem, ending, job).map_err(|error| match error.kind() {
                ErrorKind::Interrupted => Halt::Stopped,
                _ => no_room(error),
            })
        });
    }
    let part = Unfinished::begin(folder, &format!("{stem}.{ending}")).map_err(no_room)?;
    if kind == Kind::Picture {
        fs::write(part.path(), picture_file(lot, to, job)?).map_err(no_room)?;
    } else {
        transcode::convert(first, part.path(), to, job)?;
    }
    job.check()?;
    part.finish(folder, &stem, ending).map_err(no_room)
}

fn picture_file(lot: &[PathBuf], to: To, job: Job) -> Step<Vec<u8>> {
    let format = match to {
        To::Jpg | To::Pdf => Format::Jpeg,
        To::Bmp => Format::Bmp,
        To::Tiff => Format::Tiff,
        _ => Format::Png,
    };
    let encode = |file: &PathBuf| {
        let read = picture::read(Source::File(file), LONGEST_SIDE);
        let pixels = read.map_err(|error| failed(UNREADABLE, error))?;
        let bytes = picture::encode(&pixels, format)
            .map_err(|error| failed("That picture could not be written", error))?;
        Ok(Page {
            jpeg: bytes,
            size: (pixels.width, pixels.height),
        })
    };
    if to != To::Pdf {
        return encode(&lot[0]).map(|page| page.jpeg);
    }
    if lot.len() > MOST_PAGES {
        let text = format!("One PDF can have {MOST_PAGES} pictures at most");
        return Err(Halt::Failed(text));
    }
    let mut pages = Vec::new();
    for (index, file) in lot.iter().enumerate() {
        job.check()?;
        // Which one it is matters among many.
        pages.push(encode(file).map_err(|halt| match halt {
            Halt::Failed(why) if lot.len() > 1 => {
                let name = file.file_name().unwrap_or_default().to_string_lossy();
                Halt::Failed(format!("{why}: {name}"))
            }
            halt => halt,
        })?);
        job.tell((index + 1) as f32 / lot.len() as f32);
    }
    Ok(pdf::write(&pages))
}

#[cfg(test)]
mod tests {
    use std::{
        env,
        sync::{
            atomic::{AtomicBool, AtomicU32, Ordering},
            Mutex,
        },
        thread,
        time::Duration,
    };

    use super::*;
    use crate::platform::{office, picture::Pixels};

    /// A folder that goes again.
    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("fluxdock-convert-{}-{number}", std::process::id());
            let folder = env::temp_dir().join(name);
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
            let path = self.0.join(name);
            fs::write(&path, bytes).unwrap();
            path
        }

        fn names(&self) -> Vec<String> {
            let mut names: Vec<_> = fs::read_dir(&self.0)
                .unwrap()
                .flatten()
                .map(|entry| entry.file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }

        fn run(&self, files: &[PathBuf], kind: Kind, to: To) -> Outcome {
            let stop = AtomicBool::new(false);
            let work = self.0.join("work");
            convert(files, kind, to, &work, Job::new(&stop, &|_| {}))
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            files::patiently(|| fs::remove_dir_all(&self.0));
        }
    }

    fn png() -> Vec<u8> {
        let pixels = Pixels {
            width: 40,
            height: 20,
            bgra: [[200, 120, 40, 255]; 800].concat(),
        };
        picture::encode(&pixels, Format::Png).unwrap()
    }

    /// A second of a tone.
    fn wav() -> Vec<u8> {
        let samples: Vec<u8> = (0..44_100)
            .flat_map(|i| {
                let value = ((i as f32 * 0.0627).sin() * 9000.0) as i16;
                [value.to_le_bytes(), value.to_le_bytes()].concat()
            })
            .collect();
        let size = samples.len() as u32;
        let mut file = b"RIFF".to_vec();
        file.extend((36 + size).to_le_bytes());
        file.extend(b"WAVEfmt ");
        file.extend(16u32.to_le_bytes());
        file.extend([1, 0, 2, 0]);
        file.extend(44_100u32.to_le_bytes());
        file.extend(176_400u32.to_le_bytes());
        file.extend([4, 0, 16, 0]);
        file.extend(b"data");
        file.extend(size.to_le_bytes());
        file.extend(samples);
        file
    }

    #[test]
    fn pictures_are_converted_beside_the_originals() {
        let folder = Folder::new();
        let files = [folder.file("a.png", &png()), folder.file("b.png", &png())];
        for (to, start) in [
            (To::Jpg, &b"\xff\xd8"[..]),
            (To::Bmp, b"BM"),
            (To::Tiff, b"II"),
        ] {
            let outcome = folder.run(&files, Kind::Picture, to);
            assert_eq!(outcome.made.len(), 2, "{outcome:?}");
            assert!(fs::read(&outcome.made[0]).unwrap().starts_with(start));
        }
        // The same again takes another name.
        let again = folder.run(&files[..1], Kind::Picture, To::Jpg);
        assert_eq!(again.made, [folder.0.join("a (2).jpg")]);
        assert_eq!(fs::read(&files[0]).unwrap(), png());
    }

    #[test]
    fn a_bad_one_does_not_keep_the_others_from_it() {
        let folder = Folder::new();
        let files = [
            folder.file("a.png", &png()),
            folder.file("bad.png", b"not a picture"),
            folder.file("c.png", &png()),
        ];
        let outcome = folder.run(&files, Kind::Picture, To::Bmp);
        assert_eq!((outcome.made.len(), &outcome.failed[..]), (2, &files[1..2]));
        assert_eq!(outcome.why.as_deref(), Some(UNREADABLE));
        let one = folder.run(&files, Kind::Picture, To::Pdf);
        assert!(one.made.is_empty() && one.why.unwrap().ends_with("bad.png"));

        let stop = AtomicBool::new(true);
        let job = Job::new(&stop, &|_| {});
        let stopped = convert(&files, Kind::Picture, To::Jpg, &folder.0.join("work"), job);
        assert!(stopped.stopped && stopped.made.is_empty());
        assert_eq!(
            folder.names(),
            ["a.bmp", "a.png", "bad.png", "c.bmp", "c.png"]
        );
    }

    #[test]
    fn pictures_become_a_pdf_and_its_pages_pictures_again() {
        let folder = Folder::new();
        let files = [folder.file("a.png", &png()), folder.file("b.png", &png())];
        let one = folder.run(&files, Kind::Picture, To::Pdf).made;
        assert_eq!(one, [folder.0.join("a.pdf")]);
        let pages = folder.run(&one, Kind::Pdf, To::Png);
        assert_eq!(pages.made, [folder.0.join("a")], "{pages:?}");
        let page = pages.made[0].join("a 2.png");
        let drawn = picture::read(Source::File(&page), 5000).unwrap();
        assert!(drawn.width.abs_diff(drawn.height * 2) <= 1);
        // In the colour of the picture, nearly.
        let middle = drawn.bgra.len() / 2 + drawn.width as usize * 2;
        let pixel = &drawn.bgra[middle / 4 * 4..][..3];
        let close = |a: u8, b: u8| a.abs_diff(b) < 12;
        assert!(close(pixel[0], 200) && close(pixel[1], 120) && close(pixel[2], 40));
        assert!(!folder.0.join("work").exists());

        let bad = folder.file("bad.pdf", b"not a PDF");
        let outcome = folder.run(&[bad], Kind::Pdf, To::Jpg);
        assert_eq!(outcome.why.as_deref(), Some("That PDF cannot be read"));
    }

    #[test]
    fn sound_is_converted_and_can_be_read_again() {
        let folder = Folder::new();
        let sound = folder.file("tone.wav", &wav());
        for to in [To::Mp3, To::M4a, To::Flac] {
            let outcome = folder.run(std::slice::from_ref(&sound), Kind::Sound, to);
            assert_eq!(outcome.made.len(), 1, "{to:?}: {outcome:?}");
            let back = folder.run(&outcome.made, Kind::Sound, To::Wav);
            let bytes = fs::read(&back.made[0]).unwrap();
            assert!(bytes.starts_with(b"RIFF") && bytes.len() > 100_000);
        }
        assert_eq!(fs::read(&sound).unwrap(), wav());
        let bad = folder.file("bad.mp3", &[0; 4000]);
        let outcome = folder.run(&[bad], Kind::Sound, To::Wav);
        assert!(outcome.made.is_empty() && outcome.why.is_some());
        assert!(folder.names().iter().all(|name| !name.ends_with(".part")));
    }

    /// Two seconds of colours without any compression.
    fn avi(width: u32, height: u32) -> Vec<u8> {
        fn chunk(name: &[u8; 4], data: &[u8]) -> Vec<u8> {
            [name, &(data.len() as u32).to_le_bytes()[..], data].concat()
        }
        let numbers =
            |all: &[u32]| -> Vec<u8> { all.iter().flat_map(|n| n.to_le_bytes()).collect() };
        let (frames, rate, size) = (50, 25, width * height * 3);
        let about = numbers(&[
            1_000_000 / rate,
            size * rate,
            0,
            0x10,
            frames,
            0,
            1,
            size,
            width,
            height,
            0,
            0,
            0,
            0,
        ]);
        let mut stream = b"vidsDIB ".to_vec();
        stream.extend(numbers(&[0, 0, 0, 1, rate, 0, frames, size, 0, 0]));
        stream.extend(numbers(&[0, width | height << 16]));
        let format = numbers(&[40, width, height, 1 | 24 << 16, 0, size, 0, 0, 0, 0]);
        let stream = [
            &b"strl"[..],
            &chunk(b"strh", &stream),
            &chunk(b"strf", &format),
        ]
        .concat();
        let header = [
            &b"hdrl"[..],
            &chunk(b"avih", &about),
            &chunk(b"LIST", &stream),
        ]
        .concat();
        let (mut movie, mut index) = (b"movi".to_vec(), Vec::new());
        for frame in 0..frames {
            index.extend(b"00db");
            index.extend(numbers(&[0x10, movie.len() as u32, size]));
            let picture = [(frame * 5) as u8, 90, 200].repeat((width * height) as usize);
            movie.extend(chunk(b"00db", &picture));
        }
        let all = [
            &b"AVI "[..],
            &chunk(b"LIST", &header),
            &chunk(b"LIST", &movie),
            &chunk(b"idx1", &index),
        ]
        .concat();
        chunk(b"RIFF", &all)
    }

    #[test]
    fn video_is_converted_and_made_smaller() {
        let folder = Folder::new();
        let film = folder.file("film.avi", &avi(1280, 960));
        let whole = folder.run(&[film], Kind::Video, To::Mp4);
        assert_eq!(whole.made.len(), 1, "{whole:?}");
        let small = folder.run(&whole.made, Kind::Video, To::Mp4Small);
        assert_eq!(small.made, [folder.0.join("film (2).mp4")], "{small:?}");
        let again = folder.run(&whole.made, Kind::Video, To::Mp4);
        for made in [&small.made, &again.made] {
            let bytes = fs::read(&made[0]).unwrap();
            assert_eq!(&bytes[4..8], b"ftyp");
        }
        let sound = folder.run(&whole.made, Kind::Video, To::Mp3);
        assert_eq!(
            sound.why.as_deref(),
            Some("There is no sound in that video")
        );
    }

    /// Starts an Office of its own, unseen, and ends it again. One that is open
    /// is left alone.
    #[test]
    #[ignore = "needs Microsoft Office and takes a while"]
    fn office_converts_documents() {
        let folder = Folder::new();
        assert!(office::can(Kind::Document));
        let text = folder.file("n.txt", "th\u{e9} and coffee\r\n".as_bytes());
        let sheet = folder.file("n.csv", "th\u{e9},10\r\ncoffee,20\r\n".as_bytes());
        let run = |file: &PathBuf, to| {
            let outcome = folder.run(std::slice::from_ref(file), Kind::of(file).unwrap(), to);
            println!("{to:?}: {outcome:?}");
            assert_eq!(outcome.made.len(), 1, "{to:?}");
            outcome.made[0].clone()
        };
        let document = run(&text, To::Docx);
        let pdf = run(&document, To::Pdf);
        run(&document, To::Rtf);
        run(&document, To::Png);
        let back = fs::read_to_string(run(&document, To::Txt)).unwrap();
        assert!(back.contains("th\u{e9} and coffee"), "{back}");
        run(&pdf, To::Jpg);
        let book = run(&sheet, To::Xlsx);
        run(&book, To::Pdf);
        let back = fs::read_to_string(run(&book, To::Csv)).unwrap();
        assert!(back.contains("th\u{e9},10"), "{back}");
        assert_eq!(
            fs::read(&text).unwrap(),
            "th\u{e9} and coffee\r\n".as_bytes()
        );
    }

    #[test]
    fn work_can_be_stopped_while_it_goes_on() {
        let folder = Folder::new();
        let files: Vec<_> = (0..40)
            .map(|index| folder.file(&format!("{index}.png"), &png()))
            .collect();
        let (stop, parts) = (AtomicBool::new(false), Mutex::new(Vec::new()));
        let tell = |part: f32| {
            parts.lock().unwrap().push(part);
            if part > 0.2 {
                stop.store(true, Ordering::Relaxed);
                thread::sleep(Duration::from_millis(1));
            }
        };
        let job = Job::new(&stop, &tell);
        let outcome = convert(&files, Kind::Picture, To::Jpg, &folder.0.join("work"), job);
        assert!(outcome.stopped && !outcome.made.is_empty() && outcome.made.len() < 20);
        assert!(parts.lock().unwrap().is_sorted());
    }
}
