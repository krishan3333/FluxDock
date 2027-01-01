//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Turns PDF, Word, Excel and PowerPoint files into other formats. The work is
//! done on a copy in a folder of our own, by an office program or by Windows.

use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::mpsc::{channel, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

use super::{
    failed,
    formats::{ending_of, Engine, Kind, To},
    Halt, Job, Made, Step, LOCKED, LOOK,
};
use crate::platform::{
    libre_office,
    office::{self, Control},
    pdf_pages,
};

/// An office program that takes longer is stuck.
const LIMIT: Duration = Duration::from_secs(10 * 60);
/// One that was ended is gone by then.
const GOING: Duration = Duration::from_secs(2);
/// It does not say how far it is, so the bar gets slower and waits here.
const NEARLY: f32 = 0.95;
const USUAL_SECONDS: f32 = 10.0;

const UTF8_MARK: &[u8] = &[0xef, 0xbb, 0xbf];

/// The one to use for this kind, if there is any.
pub fn engine(kind: Kind) -> Option<Engine> {
    if office::can(kind) {
        Some(Engine::Office)
    } else {
        libre_office::can(kind).then_some(Engine::Libre)
    }
}

/// A folder to work in. It goes when the work is done.
struct WorkFolder(PathBuf);

impl WorkFolder {
    /// There is one job at a time, so what is there was left by one that was cut
    /// short.
    fn new(path: &Path) -> io::Result<Self> {
        let _ = fs::remove_dir_all(path);
        let folder = Self(path.to_owned());
        for name in ["in", "out", "pages"] {
            fs::create_dir_all(folder.at(name))?;
        }
        Ok(folder)
    }

    fn at(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for WorkFolder {
    fn drop(&mut self) {
        // A closed Office can hold its files for a moment.
        for _ in 0..10 {
            if fs::remove_dir_all(&self.0).is_ok() {
                return;
            }
            thread::sleep(LOOK);
        }
        log::warn!("The folder for converting is still in use");
    }
}

/// Office takes plain text for an old encoding unless it is marked, and anything
/// that is not English comes out garbled.
fn needs_mark(text: &[u8]) -> bool {
    !text.starts_with(UTF8_MARK) && !text.is_ascii() && std::str::from_utf8(text).is_ok()
}

/// Like the original, because it may be printed on the pages, unless Office would
/// trip over that.
fn copy_name(file: &Path) -> String {
    const LONGEST: usize = 80;
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    if name.chars().count() <= LONGEST && !name.contains(['[', ']', '%', '#']) {
        name.into_owned()
    } else {
        format!("document.{}", ending_of(file))
    }
}

/// The original is only ever read.
fn copy(file: &Path, folder: &Path) -> io::Result<PathBuf> {
    let to = folder.join(copy_name(file));
    // Not `fs::copy`, which would copy "read only" as well.
    io::copy(&mut fs::File::open(file)?, &mut fs::File::create(&to)?)?;
    if matches!(ending_of(&to).as_str(), "csv" | "txt") {
        let text = fs::read(&to)?;
        if needs_mark(&text) {
            fs::write(&to, [UTF8_MARK, &text].concat())?;
        }
    }
    Ok(to)
}

/// An Office file with a password is not the usual package, but an old kind of
/// container with the package locked inside.
fn is_locked(file: &Path) -> bool {
    const CONTAINER: [u8; 4] = [0xd0, 0xcf, 0x11, 0xe0];
    const PACKAGES: [&str; 9] = [
        "docx", "docm", "dotx", "xlsx", "xlsm", "xlsb", "pptx", "pptm", "ppsx",
    ];
    if !PACKAGES.contains(&ending_of(file).as_str()) {
        return false;
    }
    let mut start = [0; 4];
    let read = fs::File::open(file).and_then(|mut file| file.read_exact(&mut start));
    read.is_ok() && start == CONTAINER
}

fn so_far(time: Duration) -> f32 {
    NEARLY * (1.0 - (-time.as_secs_f32() / USUAL_SECONDS).exp())
}

/// Lets Microsoft Office do it, and ends it when it should stop.
fn by_office(kind: Kind, file: &Path, to: To, folder: &Path, job: Job) -> Step<Vec<Made>> {
    let control = Control::default();
    let (sender, answer) = channel();
    let (file, folder, at_work) = (file.to_owned(), folder.to_owned(), control.clone());
    thread::spawn(move || {
        let made = office::make(kind, &file, to, &folder, &at_work);
        let _ = sender.send(made.map_err(|error| error.to_string()));
    });
    let started = Instant::now();
    loop {
        let stopped = job.is_stopped();
        if stopped || started.elapsed() > LIMIT {
            control.stop();
            let _ = answer.recv_timeout(GOING);
            return Err(if stopped {
                Halt::Stopped
            } else {
                Halt::Failed("Office took too long".into())
            });
        }
        match answer.recv_timeout(LOOK) {
            Ok(made) => {
                return made.map_err(|error| {
                    failed(
                        "Office could not convert that file. If it is open there, close it first",
                        error,
                    )
                })
            }
            Err(RecvTimeoutError::Timeout) => job.tell(so_far(started.elapsed())),
            Err(error) => return Err(failed("Office could not be started", error)),
        }
    }
}

/// Makes `to` out of `file` and hands the results to `keep`, after which they go.
/// `folder` is for working in.
pub fn make<T>(
    file: &Path,
    kind: Kind,
    to: To,
    folder: &Path,
    job: Job,
    keep: impl FnOnce(&[Made]) -> Step<T>,
) -> Step<T> {
    let work = WorkFolder::new(folder)
        .map_err(|error| failed("There is no room for converting it", error))?;
    let own =
        copy(file, &work.at("in")).map_err(|error| failed("That file cannot be read", error))?;
    if is_locked(&own) {
        return Err(Halt::Failed(LOCKED.into()));
    }
    let made = convert(&own, kind, to, &work, job)?;
    job.check()?;
    let empty = |made: &Made| made.file.metadata().map_or(true, |file| file.len() == 0);
    if made.is_empty() || made.iter().any(empty) {
        return Err(Halt::Failed("Nothing came out of that file".into()));
    }
    keep(&made)
}

fn convert(own: &Path, kind: Kind, to: To, work: &WorkFolder, job: Job) -> Step<Vec<Made>> {
    let drawn = |pdf: &Path, job: Job| {
        let pages = pdf_pages::draw(pdf, to, &work.at("pages"), job)?;
        let made = |file| Made {
            file,
            name: String::new(),
        };
        Ok(pages.into_iter().map(made).collect())
    };
    let pictures = matches!(to, To::Jpg | To::Png);
    if kind == Kind::Pdf {
        if pictures {
            return drawn(own, job);
        }
        pdf_pages::check(own)?;
    }
    // Pictures of other files are made from a PDF.
    let (first, share) = if pictures { (To::Pdf, 0.7) } else { (to, 1.0) };
    let (part, out) = (job.part(0.0, share), work.at("out"));
    let made = match engine(kind) {
        Some(Engine::Office) => by_office(kind, own, first, &out, part)?,
        Some(Engine::Libre) => {
            let waited = |time| part.tell(so_far(time));
            let settings = work.at("settings");
            libre_office::make((kind, own, first), &out, &settings, LIMIT, part, &waited)?
        }
        None => {
            return Err(Halt::Failed(
                "This needs Microsoft Office or LibreOffice".into(),
            ))
        }
    };
    match made.first() {
        Some(pdf) if pictures => drawn(&pdf.file, job.part(share, 1.0 - share)),
        _ => Ok(made),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_text_that_would_be_garbled_gets_the_mark() {
        assert!(needs_mark("th\u{e9},10".as_bytes()));
        assert!(!needs_mark(b"tea,10"));
        assert!(!needs_mark(&[UTF8_MARK, "\u{e9}".as_bytes()].concat()));
        // Not UTF-8, so Office knows better.
        assert!(!needs_mark(&[b'a', 0xe9, b',']));
    }

    #[test]
    fn the_original_stays_as_it_is_and_the_folder_goes() {
        let name = format!("fluxdock-document-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("a.csv");
        fs::write(&file, "th\u{e9},10").unwrap();
        let work = WorkFolder::new(&folder.join("work")).unwrap();
        let own = copy(&file, &work.at("in")).unwrap();
        assert!(fs::read(own).unwrap().starts_with(UTF8_MARK));
        assert_eq!(fs::read(&file).unwrap(), "th\u{e9},10".as_bytes());
        drop(work);
        assert!(!folder.join("work").exists());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn names_office_would_trip_over_are_not_used() {
        assert_eq!(copy_name(Path::new("D:\\Plan 2026.xlsx")), "Plan 2026.xlsx");
        assert_eq!(copy_name(Path::new("D:\\a[1].xlsx")), "document.xlsx");
    }

    #[test]
    fn the_bar_goes_on_but_never_arrives_by_itself() {
        let at = |seconds| so_far(Duration::from_secs(seconds));
        assert!(at(0) < 0.01 && at(5) > 0.3 && at(5) < at(20) && at(600) <= NEARLY);
    }
}
