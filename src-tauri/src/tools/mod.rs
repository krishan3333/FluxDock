//! Small jobs that start from the hub: converting files, screenshots, picking a
//! colour and reading the text in a picture. All of it stays on this computer.
//!
//! The UI never names a path. It asks for Windows' dialog or the shelf, and gets
//! names to show.

mod convert;
mod documents;
pub mod files;
mod formats;
mod pdf;
mod shots;

use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard, PoisonError,
    },
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use tauri::{ipc::Response, AppHandle, Manager, State};

pub use formats::{Kind, To};

use crate::{
    clipboard::Content,
    events,
    platform::{
        actions, clipboard as board, color_picker,
        file_dialog::{self, Question},
        ocr,
        picture::{self, Source},
    },
    shelf::Shelf,
    utils::{blocking, Error, Result},
};
use convert::Outcome;
use shots::Shot;

/// How often a job looks whether it should stop.
pub const LOOK: Duration = Duration::from_millis(150);
pub const LOCKED: &str = "That file is protected with a password";
/// More at once is a mistake.
const MOST_FILES: usize = 500;
/// The end of the program waits this long for an unfinished file to go.
const ENDING: Duration = Duration::from_secs(3);
/// The hub has faded away by then, and is not in the picture.
const HIDING: Duration = Duration::from_millis(450);

/// A file that came out of another.
pub struct Made {
    pub file: PathBuf,
    /// Such as that of a sheet; empty when a number will do.
    pub name: String,
}

/// Why a job ended early.
#[derive(Debug, PartialEq)]
pub enum Halt {
    /// The user asked for it.
    Stopped,
    /// In words for the user.
    Failed(String),
}

pub type Step<T> = std::result::Result<T, Halt>;

/// The details are for the log; the user gets `text`.
pub fn failed(text: &str, details: impl std::fmt::Display) -> Halt {
    log::warn!("{text}: {details}");
    Halt::Failed(text.into())
}

/// How far a piece of work is, and whether it should go on.
#[derive(Clone, Copy)]
pub struct Job<'a> {
    stop: &'a AtomicBool,
    tell: &'a dyn Fn(f32),
    /// Where its share of the whole begins, and how large that is.
    from: f32,
    share: f32,
}

impl<'a> Job<'a> {
    pub fn new(stop: &'a AtomicBool, tell: &'a dyn Fn(f32)) -> Self {
        Self {
            stop,
            tell,
            from: 0.0,
            share: 1.0,
        }
    }

    pub fn part(self, from: f32, share: f32) -> Self {
        Self {
            from: self.from + from * self.share,
            share: share * self.share,
            ..self
        }
    }

    /// From 0 to 1.
    pub fn tell(&self, part: f32) {
        (self.tell)(self.from + part.clamp(0.0, 1.0) * self.share);
    }

    pub fn is_stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    pub fn check(&self) -> Step<()> {
        if self.is_stopped() {
            Err(Halt::Stopped)
        } else {
            Ok(())
        }
    }
}

struct Chosen {
    kind: Kind,
    files: Vec<PathBuf>,
    offers: Vec<To>,
    /// Others that were chosen with them, and cannot be converted together.
    left_out: usize,
}

struct Running {
    stop: Arc<AtomicBool>,
    to: To,
    /// Percent.
    progress: u8,
}

#[derive(Default)]
struct Convert {
    chosen: Option<Chosen>,
    running: Option<Running>,
    outcome: Option<Outcome>,
}

#[derive(Default)]
pub struct Tools(Mutex<Convert>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChosenView {
    kind: Kind,
    names: Vec<String>,
    /// Empty when a document needs an office program that is not there.
    offers: Vec<To>,
    left_out: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningView {
    to: To,
    progress: u8,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutcomeView {
    made: Vec<String>,
    /// The folder they are in.
    folder: String,
    failed: Vec<String>,
    why: Option<String>,
    stopped: bool,
}

#[derive(Serialize)]
pub struct ConvertView {
    chosen: Option<ChosenView>,
    running: Option<RunningView>,
    outcome: Option<OutcomeView>,
}

fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn names(paths: &[PathBuf]) -> Vec<String> {
    paths.iter().map(|path| name(path)).collect()
}

impl Convert {
    fn view(&self) -> ConvertView {
        ConvertView {
            chosen: self.chosen.as_ref().map(|chosen| ChosenView {
                kind: chosen.kind,
                names: names(&chosen.files),
                offers: chosen.offers.clone(),
                left_out: chosen.left_out,
            }),
            running: self.running.as_ref().map(|running| RunningView {
                to: running.to,
                progress: running.progress,
            }),
            outcome: self.outcome.as_ref().map(|outcome| OutcomeView {
                folder: outcome
                    .made
                    .first()
                    .and_then(|file| file.parent())
                    .map(name)
                    .unwrap_or_default(),
                made: names(&outcome.made),
                failed: names(&outcome.failed),
                why: outcome.why.clone(),
                stopped: outcome.stopped,
            }),
        }
    }
}

impl Tools {
    fn lock(&self) -> MutexGuard<'_, Convert> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sent while nobody else can change it, so that the last news is the latest.
    fn change<T>(&self, app: &AppHandle, edit: impl FnOnce(&mut Convert) -> T) -> T {
        let mut convert = self.lock();
        let result = edit(&mut convert);
        events::converting(app, &convert.view());
        result
    }

    fn choose(&self, app: &AppHandle, files: Vec<PathBuf>) -> Result<()> {
        let count = files.len();
        let (kind, mut files) = formats::together(files)
            .ok_or_else(|| Error::told("FluxDock cannot convert files of that kind"))?;
        files.truncate(MOST_FILES);
        let engine = kind
            .is_document()
            .then(|| documents::engine(kind))
            .flatten();
        let offers = formats::offers(kind, &files, engine);
        self.change(app, |convert| {
            if convert.running.is_some() {
                return Err(busy());
            }
            convert.outcome = None;
            convert.chosen = Some(Chosen {
                kind,
                left_out: count - files.len(),
                files,
                offers,
            });
            Ok(())
        })
    }

    fn start(&self, app: &AppHandle, to: To) -> Result<()> {
        let work = app.path().app_local_data_dir()?.join("converting");
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let (kind, files) = self.change(app, |convert| {
            if convert.running.is_some() {
                return Err(busy());
            }
            let chosen = convert
                .chosen
                .as_ref()
                .filter(|chosen| chosen.offers.contains(&to))
                .ok_or_else(|| Error::told("Choose the files again"))?;
            convert.outcome = None;
            convert.running = Some(Running {
                stop,
                to,
                progress: 0,
            });
            Ok((chosen.kind, chosen.files.clone()))
        })?;
        let app = app.clone();
        thread::spawn(move || {
            let tools = app.state::<Tools>();
            let tell = |part: f32| {
                let percent = (part * 100.0) as u8;
                let news = tools
                    .lock()
                    .running
                    .as_ref()
                    .is_some_and(|running| running.progress < percent);
                if news {
                    tools.change(&app, |convert| {
                        if let Some(running) = &mut convert.running {
                            running.progress = percent;
                        }
                    });
                }
            };
            let outcome = convert::convert(&files, kind, to, &work, Job::new(&flag, &tell));
            tools.change(&app, |convert| {
                convert.running = None;
                convert.outcome = Some(outcome);
            });
        });
        Ok(())
    }

    fn stop(&self) {
        if let Some(running) = &self.lock().running {
            running.stop.store(true, Ordering::Relaxed);
        }
    }
}

fn busy() -> Error {
    Error::told("Something is being converted already")
}

/// Before FluxDock ends, so that no half file stays behind.
pub fn end(app: &AppHandle) {
    let Some(tools) = app.try_state::<Tools>() else {
        return;
    };
    tools.stop();
    let started = Instant::now();
    while tools.lock().running.is_some() && started.elapsed() < ENDING {
        thread::sleep(Duration::from_millis(20));
    }
}

#[tauri::command]
pub fn converting(tools: State<Tools>) -> ConvertView {
    tools.lock().view()
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum From {
    /// Windows' own dialog.
    Dialog,
    Shelf,
}

/// Returns whether anything was chosen.
#[tauri::command]
pub async fn choose_files(app: AppHandle, from: From) -> Result<bool> {
    blocking(move || {
        let files = match from {
            From::Dialog => file_dialog::choose(&Question {
                title: "Choose files to convert",
                kind: "Pictures, sound, video and documents",
                endings: &formats::endings(),
                several: true,
            })?,
            From::Shelf => app.state::<Shelf>().files(&app, None).unwrap_or_default(),
        };
        if files.is_empty() {
            return match from {
                From::Dialog => Ok(false),
                From::Shelf => Err(Error::told("There are no files on the shelf")),
            };
        }
        app.state::<Tools>().choose(&app, files).map(|()| true)
    })
    .await
}

#[tauri::command(async)]
pub fn convert_files(app: AppHandle, tools: State<Tools>, to: To) -> Result<()> {
    tools.start(&app, to)
}

#[tauri::command]
pub fn stop_converting(tools: State<Tools>) {
    tools.stop();
}

/// Forgets the files that were chosen, and what came out of them.
#[tauri::command(async)]
pub fn clear_converting(app: AppHandle, tools: State<Tools>) {
    tools.change(&app, |convert| {
        if convert.running.is_none() {
            *convert = Convert::default();
        }
    });
}

#[tauri::command(async)]
pub fn show_converted(tools: State<Tools>) -> Result<()> {
    let made = tools
        .lock()
        .outcome
        .as_ref()
        .and_then(|outcome| outcome.made.first().cloned());
    actions::show_in_folder(&made.filter(|file| file.exists()).ok_or(Error::FileGone)?)
}

#[tauri::command(async)]
pub fn screenshots() -> Vec<Shot> {
    shots::latest()
}

/// Returns the bytes of a small picture rather than JSON.
#[tauri::command]
pub async fn screenshot_picture(name: String) -> Result<Response> {
    blocking(move || Ok(Response::new(shots::small(&name)?))).await
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShotAction {
    Open,
    Copy,
    ShowInFolder,
    PutOnShelf,
}

#[tauri::command]
pub async fn use_screenshot(app: AppHandle, name: String, action: ShotAction) -> Result<()> {
    blocking(move || {
        match action {
            ShotAction::Open => actions::open_item(&shots::find(&name)?)?,
            ShotAction::Copy => shots::copy(&name)?,
            ShotAction::ShowInFolder => actions::show_in_folder(&shots::find(&name)?)?,
            ShotAction::PutOnShelf => app.state::<Shelf>().add(&app, vec![shots::find(&name)?]),
        }
        Ok(())
    })
    .await
}

/// Takes a picture of all displays once the hub is gone. Returns its name.
#[tauri::command]
pub async fn capture_screen() -> Result<String> {
    blocking(|| {
        thread::sleep(HIDING);
        shots::take()
    })
    .await
}

/// Lets the user pick a colour on the screen. Returns it written like `#a78bfa`.
#[tauri::command]
pub async fn pick_color() -> Result<Option<String>> {
    blocking(|| {
        static PICKING: Mutex<()> = Mutex::new(());
        // A second one would lie over the first.
        let Ok(_only) = PICKING.try_lock() else {
            return Ok(None);
        };
        thread::sleep(HIDING);
        let picked = color_picker::pick()?;
        Ok(picked.map(|[red, green, blue]| format!("#{red:02x}{green:02x}{blue:02x}")))
    })
    .await
}

fn no_picture() -> Error {
    Error::told("There is no picture on the clipboard")
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextFrom {
    Dialog,
    Clipboard,
    /// The latest one, which the user just took.
    Screenshot,
}

/// Reads the text in a picture. `None` when the user chose none.
#[tauri::command]
pub async fn read_text(from: TextFrom) -> Result<Option<String>> {
    blocking(move || {
        let lines = match from {
            TextFrom::Dialog => {
                let question = Question {
                    title: "Choose a picture to read",
                    kind: "Pictures",
                    endings: &picture::ENDINGS,
                    several: false,
                };
                let files = file_dialog::choose(&question)?;
                let Some(file) = files.first() else {
                    return Ok(None);
                };
                ocr::read(Source::File(file))
            }
            TextFrom::Clipboard => match board::picture()? {
                Some(Content::Image(picture)) => ocr::read(Source::Bytes(&picture.png)),
                Some(Content::Files(files)) => {
                    let (kind, files) = formats::together(files).ok_or_else(no_picture)?;
                    if kind != Kind::Picture {
                        return Err(no_picture());
                    }
                    ocr::read(Source::File(&files[0]))
                }
                _ => return Err(no_picture()),
            },
            TextFrom::Screenshot => {
                let latest = shots::latest().into_iter().next();
                let shot = latest.ok_or_else(|| Error::told("There are no screenshots yet"))?;
                ocr::read(Source::File(&shots::find(shot.name())?))
            }
        }
        .map_err(|error| match error {
            Error::Told(_) => error,
            error => {
                log::warn!("Could not read a picture: {error}");
                Error::told("Windows cannot read that picture")
            }
        })?;
        Ok(Some(lines.join("\n")))
    })
    .await
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn parts_of_a_job_add_up() {
        let (stop, told) = (AtomicBool::new(false), Cell::new(0.0));
        let tell = |part| told.set(part);
        let second = Job::new(&stop, &tell).part(0.5, 0.5);
        second.tell(0.5);
        assert_eq!(told.get(), 0.75);
        second.part(0.5, 0.5).tell(7.0);
        assert_eq!(told.get(), 1.0);
        assert_eq!(second.check(), Ok(()));
        stop.store(true, Ordering::Relaxed);
        assert_eq!(second.check(), Err(Halt::Stopped));
    }

    #[test]
    fn the_ui_gets_names_and_no_paths() {
        let convert = Convert {
            chosen: Some(Chosen {
                kind: Kind::Picture,
                files: vec!["D:\\private\\a.png".into()],
                offers: vec![To::Mp4Small],
                left_out: 1,
            }),
            running: None,
            outcome: Some(Outcome {
                made: vec!["D:\\private\\a.jpg".into()],
                ..Default::default()
            }),
        };
        let view = serde_json::to_value(convert.view()).unwrap();
        assert_eq!(view["chosen"]["names"][0], "a.png");
        assert_eq!(view["chosen"]["offers"][0], "mp4Small");
        assert_eq!(view["outcome"]["folder"], "private");
        assert!(!view.to_string().contains("D:"));
    }
}
