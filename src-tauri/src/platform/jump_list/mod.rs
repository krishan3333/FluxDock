//! Jump lists: the recent files and tasks Windows keeps for an application.
//!
//! Reading one runs the shell on files that any program may have written, so it
//! happens in a process of its own, which is given a moment and then stopped. A
//! broken list can neither take the dock down nor keep it waiting.

mod format;
mod reader;

use std::{
    io::{self, Read, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use serde::{de::DeserializeOwned, Deserialize, Serialize};

#[cfg(test)]
pub use format::Item;
pub use format::{Action, Icon, Section};

use super::{actions::allow_foreground, bin::extract_icon, com::ComGuard, icon_worker};
use crate::{
    applications::LaunchTarget,
    utils::{Error, Result},
};

const FLAG: &str = "--fluxdock-jump-list";
const PATIENCE: Duration = Duration::from_secs(3);
/// An administrator prompt may be open meanwhile.
const LONG_PATIENCE: Duration = Duration::from_secs(300);
/// Pictures of tasks are a few kilobytes.
const LARGEST_PICTURE: u64 = 1024 * 1024;
const ICON_SIZE: u32 = 32;

#[derive(Serialize, Deserialize)]
enum Request {
    Read {
        target: LaunchTarget,
        /// One of its windows, which may know a better name for it.
        window: Option<i64>,
    },
    Open(Action),
}

/// What an application offers, in the order Windows shows it. Blocks.
pub fn read(target: LaunchTarget, window: Option<i64>) -> Result<Vec<Section>> {
    ask(&Request::Read { target, window }, PATIENCE)
}

/// Does what an entry says, as if it was chosen in the Windows taskbar. Blocks.
pub fn open(action: Action) -> Result<()> {
    let opened: bool = ask(&Request::Open(action), LONG_PATIENCE)?;
    opened.then_some(()).ok_or(Error::JumpItem)
}

/// The picture of an entry as a PNG, or whatever kind of picture it came with.
pub fn icon(icon: &Icon) -> Result<Vec<u8>> {
    match icon {
        Icon::Numbered(file, index) => extract_icon(file, *index, ICON_SIZE),
        Icon::Picture(file) => {
            let size = std::fs::metadata(file)?.len();
            if size > LARGEST_PICTURE {
                return Err(Error::Icon("it is too large".into()));
            }
            Ok(std::fs::read(file)?)
        }
        Icon::Of(file) => icon_worker::icon_png(&LaunchTarget::Executable(file.clone())),
    }
}

/// Ends the process with the request, however that turns out.
struct Helper(Child);

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.0.kill(); // Fails when it has ended by itself.
        let _ = self.0.wait();
    }
}

fn ask<T: DeserializeOwned>(request: &Request, patience: Duration) -> Result<T> {
    let text = serde_json::to_vec(request)?;
    let mut helper = Helper(
        Command::new(std::env::current_exe()?)
            .arg(FLAG)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?,
    );
    if matches!(request, Request::Open(_)) {
        // What it opens comes to the front only if it may bring it there.
        allow_foreground(helper.0.id());
    }
    let (Some(mut input), Some(mut output)) = (helper.0.stdin.take(), helper.0.stdout.take())
    else {
        return Err(Error::JumpList);
    };
    let (sender, answer) = mpsc::channel();
    thread::Builder::new()
        .name("jump-list".into())
        .spawn(move || {
            let mut text = Vec::new();
            let read = output.read_to_end(&mut text);
            let _ = sender.send(read.map(|_| text));
        })?;
    input.write_all(&text)?;
    drop(input);
    let text = answer
        .recv_timeout(patience)
        .map_err(|_| Error::JumpList)??;
    serde_json::from_slice(&text).map_err(|_| Error::JumpList)
}

/// Runs the other side when this process was started for it.
pub fn run() -> bool {
    if std::env::args_os().nth(1).as_deref() != Some(std::ffi::OsStr::new(FLAG)) {
        return false;
    }
    if let Err(error) = answer() {
        eprintln!("{error}");
    }
    true
}

fn answer() -> Result<()> {
    let mut request = Vec::new();
    io::stdin().lock().read_to_end(&mut request)?;
    let _com = ComGuard::new();
    let answer = match serde_json::from_slice(&request)? {
        Request::Read { target, window } => serde_json::to_vec(&reader::read(&target, window))?,
        Request::Open(action) => serde_json::to_vec(&reader::open(&action))?,
    };
    let mut output = io::stdout().lock();
    output.write_all(&answer)?;
    Ok(output.flush()?)
}

/// Whether a file is on one of this computer's own drives. One on the network can
/// take long to answer, just for a picture.
fn is_near(path: &std::path::Path) -> bool {
    use std::path::{Component, Prefix};
    use windows::{core::HSTRING, Win32::Storage::FileSystem::GetDriveTypeW};
    const REMOTE: u32 = 4;
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return false;
    };
    match prefix.kind() {
        Prefix::Disk(letter) => {
            let root = HSTRING::from(format!("{}:\\", letter as char));
            unsafe { GetDriveTypeW(&root) != REMOTE }
        }
        _ => false,
    }
}

impl Icon {
    /// From what a link says about its picture and where it leads.
    fn choose(location: Option<(PathBuf, i32)>, leads_to: Option<PathBuf>) -> Option<Self> {
        if let Some((file, index)) = location.filter(|(file, _)| is_near(file)) {
            let kind = file.extension().and_then(|kind| kind.to_str());
            let kind = kind.unwrap_or_default().to_ascii_lowercase();
            return Some(
                if ["png", "jpg", "jpeg", "webp", "bmp"].contains(&kind.as_str()) {
                    Self::Picture(file)
                } else {
                    Self::Numbered(file, index)
                },
            );
        }
        leads_to.filter(|file| is_near(file)).map(Self::Of)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_come_from_this_computer_only() {
        let at = |path: &str| Some((PathBuf::from(path), 3));
        let app = || Some(PathBuf::from("C:\\app.exe"));
        assert_eq!(
            Icon::choose(at("C:\\a.dll"), app()),
            Some(Icon::Numbered("C:\\a.dll".into(), 3))
        );
        assert_eq!(
            Icon::choose(at("C:\\a.PNG"), app()),
            Some(Icon::Picture("C:\\a.PNG".into()))
        );
        assert_eq!(
            Icon::choose(at("\\\\server\\a.ico"), app()),
            Some(Icon::Of("C:\\app.exe".into()))
        );
        assert_eq!(Icon::choose(at("shell32.dll"), None), None);
        assert_eq!(Icon::choose(None, Some("\\\\server\\a.txt".into())), None);
    }

    #[test]
    fn requests_survive_the_way_to_the_other_process() {
        let request = Request::Open(Action::Link(vec![0, 7, 255]));
        let text = serde_json::to_vec(&request).unwrap();
        let back: Request = serde_json::from_slice(&text).unwrap();
        assert!(matches!(back, Request::Open(Action::Link(bytes)) if bytes == [0, 7, 255]));
    }

    /// The program of the tests does not know what is asked of it, and gives up.
    #[test]
    fn a_helper_that_fails_is_only_an_error() {
        let target = LaunchTarget::AppUserModelId("FluxDock.Test".into());
        assert!(read(target, None).is_err());
    }

    /// Prints only numbers, because the names are private.
    #[test]
    #[ignore = "reads the real jump list of File Explorer"]
    fn file_explorer_has_one() {
        let _com = ComGuard::new();
        let explorer = LaunchTarget::AppUserModelId("Microsoft.Windows.Explorer".into());
        let started = std::time::Instant::now();
        let list = reader::read(&explorer, None);
        let took = started.elapsed();
        let counts: Vec<_> = list.iter().map(|section| section.items.len()).collect();
        let pictures = list
            .iter()
            .flat_map(|section| &section.items)
            .filter(|item| {
                item.icon
                    .as_ref()
                    .is_some_and(|icon| super::icon(icon).is_ok())
            });
        println!("{counts:?} in {took:?}, {} pictures", pictures.count());
        assert!(!list.is_empty());
    }

    #[test]
    #[ignore = "reads every real jump list, and prints only how many entries there are"]
    fn all_of_them_can_be_read() {
        let _com = ComGuard::new();
        let (lists, items, odd) = reader::audit();
        println!("{lists} lists, {items} entries, {odd} with odd names");
        assert_eq!(odd, 0);
    }
}
