//! Reads icons in a separate process. The shell loads other companies' plug-ins
//! and large image caches to do so: here a faulty plug-in cannot take the dock
//! down, and the memory is given back once no icon has been needed for a while.

use std::{
    collections::HashMap,
    io::{self, BufRead, BufReader, Read, Write},
    path::Path,
    process::{ChildStdin, Command, Stdio},
    sync::{mpsc, Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};

use super::icons;
use crate::{
    applications::LaunchTarget,
    utils::{Error, Result},
};

const FLAG: &str = "--fluxdock-icons";
const THREADS: usize = 4;
/// The shell may need a few seconds for an icon it has never read.
const PATIENCE: Duration = Duration::from_secs(15);
const IDLE: Duration = Duration::from_secs(10);
/// No icon is anywhere near this large, so the stream must be damaged.
const MAX_BYTES: u32 = 16 * 1024 * 1024;

#[derive(Clone, Copy, Deserialize, Serialize)]
enum Want {
    Icon,
    /// What is in the file, as File Explorer shows it.
    Picture,
}

type Answer = std::result::Result<Vec<u8>, String>;
type Waiting = Arc<Mutex<HashMap<u64, mpsc::Sender<Answer>>>>;

struct Worker {
    /// The process ends when this closes, however the dock itself ends.
    input: ChildStdin,
    waiting: Waiting,
    last_used: Instant,
}

#[derive(Default)]
struct Slot {
    worker: Option<Worker>,
    /// Requests are numbered across workers, so an answer is never mistaken.
    next: u64,
}

static SLOT: Mutex<Slot> = Mutex::new(Slot {
    worker: None,
    next: 0,
});

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The icon as a PNG. Blocks until it is there.
pub fn icon_png(target: &LaunchTarget) -> Result<Vec<u8>> {
    // Once more with a new process if this one fails.
    ask(target, Want::Icon)
        .or_else(|_| ask(target, Want::Icon))?
        .map_err(Error::Icon)
}

/// A large picture of what is in a file, for the kinds Windows can draw.
pub fn picture_png(path: &Path) -> Result<Vec<u8>> {
    ask(&LaunchTarget::Executable(path.into()), Want::Picture)?.map_err(Error::Icon)
}

/// Fails only when the worker does; an icon that cannot be read is an answer.
fn ask(target: &LaunchTarget, want: Want) -> Result<Answer> {
    let (sender, answer) = mpsc::channel();
    let (id, waiting) = {
        let mut slot = lock(&SLOT);
        slot.next += 1;
        let id = slot.next;
        // Fails for names that are not proper Unicode.
        let mut line = serde_json::to_vec(&(id, target, want))?;
        line.push(b'\n');
        if slot.worker.is_none() {
            slot.worker = Some(start()?);
        }
        let worker = slot.worker.as_mut().expect("just started");
        worker.last_used = Instant::now();
        lock(&worker.waiting).insert(id, sender);
        let waiting = worker.waiting.clone();
        if let Err(error) = worker.input.write_all(&line) {
            slot.worker = None;
            return Err(error.into());
        }
        (id, waiting)
    };
    answer.recv_timeout(PATIENCE).map_err(|error| {
        lock(&waiting).remove(&id);
        log::warn!("Reading an icon failed: {error}");
        let mut slot = lock(&SLOT);
        if slot
            .worker
            .as_ref()
            .is_some_and(|worker| Arc::ptr_eq(&worker.waiting, &waiting))
        {
            slot.worker = None;
        }
        Error::Icon("the process reading icons stopped".into())
    })
}

fn start() -> io::Result<Worker> {
    let mut child = Command::new(std::env::current_exe()?)
        .arg(FLAG)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let input = child.stdin.take().expect("piped");
    let mut output = BufReader::new(child.stdout.take().expect("piped"));
    let waiting = Waiting::default();
    let answers = waiting.clone();
    thread::Builder::new()
        .name("icon-answers".into())
        .spawn(move || {
            while let Ok((id, answer)) = read_answer(&mut output) {
                if let Some(sender) = lock(&answers).remove(&id) {
                    let _ = sender.send(answer);
                }
            }
            // Whoever is still waiting learns that nothing will come.
            lock(&answers).clear();
            let _ = child.wait();
        })?;
    let mine = waiting.clone();
    thread::Builder::new()
        .name("icon-idle".into())
        .spawn(move || while !stop_if_idle(&mine) {})?;
    Ok(Worker {
        input,
        waiting,
        last_used: Instant::now(),
    })
}

/// Returns whether that worker is gone.
fn stop_if_idle(mine: &Waiting) -> bool {
    thread::sleep(IDLE / 4);
    let mut slot = lock(&SLOT);
    match &slot.worker {
        Some(worker) if Arc::ptr_eq(&worker.waiting, mine) => {
            let idle = worker.last_used.elapsed() > IDLE && lock(mine).is_empty();
            if idle {
                slot.worker = None;
            }
            idle
        }
        _ => true,
    }
}

fn read_answer(input: &mut impl Read) -> io::Result<(u64, Answer)> {
    let mut head = [0; 13];
    input.read_exact(&mut head)?;
    let id = u64::from_le_bytes(head[..8].try_into().expect("eight bytes"));
    let length = u32::from_le_bytes(head[9..].try_into().expect("four bytes"));
    if length > MAX_BYTES {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = vec![0; length as usize];
    input.read_exact(&mut bytes)?;
    let answer = if head[8] == 1 {
        Ok(bytes)
    } else {
        Err(String::from_utf8_lossy(&bytes).into_owned())
    };
    Ok((id, answer))
}

fn write_answer(output: &mut impl Write, id: u64, answer: &Answer) -> io::Result<()> {
    let bytes = match answer {
        Ok(png) => png.as_slice(),
        Err(text) => text.as_bytes(),
    };
    output.write_all(&id.to_le_bytes())?;
    output.write_all(&[answer.is_ok().into()])?;
    output.write_all(&(bytes.len() as u32).to_le_bytes())?;
    output.write_all(bytes)?;
    output.flush()
}

/// Runs the other side when this process was started for it.
pub fn run() -> bool {
    if std::env::args_os().nth(1).as_deref() != Some(std::ffi::OsStr::new(FLAG)) {
        return false;
    }
    let (sender, requests) = mpsc::channel::<(u64, LaunchTarget, Want)>();
    let requests = Arc::new(Mutex::new(requests));
    for _ in 0..THREADS {
        let requests = requests.clone();
        thread::spawn(move || loop {
            let Ok((id, target, want)) = lock(&requests).recv() else {
                return;
            };
            let answer = match want {
                Want::Icon => icons::icon_png(&target),
                Want::Picture => icons::picture_png(&target),
            };
            let answer = answer.map_err(|error| error.to_string());
            if write_answer(&mut io::stdout().lock(), id, &answer).is_err() {
                return;
            }
        });
    }
    for line in io::stdin().lock().lines() {
        let Some(request) = line.ok().and_then(|line| serde_json::from_str(&line).ok()) else {
            break;
        };
        if sender.send(request).is_err() {
            break;
        }
    }
    // Does not wait for a plug-in that hangs.
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_survive_the_pipe() {
        let mut pipe = Vec::new();
        let answers = [
            (7, Ok(vec![1, 2, 3])),
            (u64::MAX, Err("pas trouvé".to_owned())),
            (8, Ok(Vec::new())),
        ];
        for (id, answer) in &answers {
            write_answer(&mut pipe, *id, answer).unwrap();
        }
        let mut input = pipe.as_slice();
        for expected in answers {
            assert_eq!(read_answer(&mut input).unwrap(), expected);
        }
        assert!(read_answer(&mut input).is_err());
    }

    #[test]
    fn damaged_answers_are_refused() {
        assert!(read_answer(&mut [0xff; 64].as_slice()).is_err());
        assert!(read_answer(&mut [0; 5].as_slice()).is_err());
    }
}
