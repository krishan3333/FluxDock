//! The to-do list and its reminders. One thread sleeps until the next reminder
//! is due, so they are exact while the dock is hidden.
//!
//! The list is stored encrypted for the user's Windows account. There is no file
//! until the user writes something down.

mod list;

use std::{
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

use serde::Serialize;
use tauri::{AppHandle, Manager};

pub use list::{LocalTime, TodoAction, TodoView};

use crate::{
    events,
    platform::{audio, clock},
    utils::{
        sealed::{Opened, Sealed},
        Result,
    },
};
use list::List;

/// Waiting cannot go on for years at once, and its clock may drift a little.
const LONGEST_WAIT: Duration = Duration::from_secs(24 * 3600);

#[derive(Clone, Debug, Serialize)]
pub struct TodosView {
    items: Vec<TodoView>,
    /// Something the user should know about the list.
    problem: Option<&'static str>,
}

struct Live {
    list: List,
    problem: Option<&'static str>,
    file: Sealed,
}

impl Live {
    fn view(&self) -> TodosView {
        TodosView {
            items: self.list.view(),
            problem: self.problem,
        }
    }
}

/// Called after every change, and told whether a reminder rang.
type Tell = Box<dyn Fn(&TodosView, bool) + Send + Sync>;

struct Shared {
    live: Mutex<Live>,
    changed: Condvar,
    /// The list is locked meanwhile, so that nobody hears of changes in the
    /// wrong order.
    tell: Tell,
}

pub struct Todos(Arc<Shared>);

pub fn start(app: &AppHandle) -> Result<()> {
    let path = app.path().app_local_data_dir()?.join("todos.bin");
    let handle = app.clone();
    app.manage(Todos::open(path, move |view, rang| {
        events::todos(&handle, view);
        if rang {
            audio::chime();
        }
    })?);
    Ok(())
}

/// Whether this is a to-do list as it is stored, once decrypted.
pub fn is_list(data: &[u8]) -> bool {
    serde_json::from_slice::<List>(data).is_ok()
}

/// The computer woke up, or its clock was changed.
pub fn recheck(app: &AppHandle) {
    if let Some(todos) = app.try_state::<Todos>() {
        todos.0.changed.notify_one();
    }
}

impl Todos {
    fn open(
        path: PathBuf,
        tell: impl Fn(&TodosView, bool) + Send + Sync + 'static,
    ) -> Result<Self> {
        let shared = Arc::new(Shared {
            live: Mutex::new(load(path)),
            changed: Condvar::new(),
            tell: Box::new(tell),
        });
        let worker = shared.clone();
        thread::Builder::new()
            .name("reminders".into())
            .spawn(move || worker.run())?;
        Ok(Self(shared))
    }

    pub fn view(&self) -> TodosView {
        self.0.live().view()
    }

    /// Applies a change only once it is safely on disk.
    pub fn apply(&self, action: TodoAction) -> Result<()> {
        let mut live = self.0.live();
        let mut next = live.list.clone();
        next.apply(action, clock::now(), clock::from_local)?;
        save(&mut live.file, &next)?;
        live.list = next;
        live.problem = None;
        self.0.changed.notify_one();
        (self.0.tell)(&live.view(), false);
        Ok(())
    }
}

impl Shared {
    fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn run(&self) {
        let mut live = self.live();
        loop {
            let now = clock::now();
            if live.list.ring(now, clock::from_local) {
                // It rings all the same; at worst it does so again next time.
                let Live { list, file, .. } = &mut *live;
                if let Err(error) = save(file, list) {
                    log::error!("Could not save the to-do list: {error}");
                }
                (self.tell)(&live.view(), true);
                continue; // That took a while, so look at the clock again.
            }
            live = if let Some(at) = live.list.next(clock::from_local) {
                let wait = Duration::from_millis(at.saturating_sub(now)).min(LONGEST_WAIT);
                let woken = self.changed.wait_timeout(live, wait);
                woken.unwrap_or_else(PoisonError::into_inner).0
            } else {
                let woken = self.changed.wait(live);
                woken.unwrap_or_else(PoisonError::into_inner)
            };
        }
    }
}

fn save(file: &mut Sealed, list: &List) -> Result<()> {
    file.save((!list.is_empty()).then_some(list))
}

/// An unreadable list is set aside, and the user is told.
fn load(path: PathBuf) -> Live {
    let (file, opened) = Sealed::open(path, "to-do list");
    let problem = matches!(opened, Opened::Unreadable)
        .then_some("Your earlier to-do list could not be read, so this is a new one");
    let list = match opened {
        Opened::Read(list) => list,
        _ => List::default(),
    };
    Live {
        list,
        problem,
        file,
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        sync::mpsc::{self, Receiver, RecvTimeoutError},
    };

    use list::When;

    use super::*;
    use crate::platform::secret;

    const SOON: Duration = Duration::from_secs(5);
    const QUIET: Duration = Duration::from_millis(200);

    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("fluxdock-test-{}-todos-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    fn open(folder: &std::path::Path) -> (Todos, Receiver<usize>) {
        let (sender, rings) = mpsc::channel();
        let on_ring = move |view: &TodosView, rang: bool| {
            if rang {
                let ringing = view.items.iter().filter(|todo| todo.ringing());
                let _ = sender.send(ringing.count());
            }
        };
        (
            Todos::open(folder.join("todos.bin"), on_ring).unwrap(),
            rings,
        )
    }

    fn add(text: &str, seconds: u64) -> TodoAction {
        TodoAction::Add {
            text: text.into(),
            when: Some(When::After { seconds }),
        }
    }

    #[test]
    fn rings_in_time_and_the_earliest_first() {
        let folder = folder("rings");
        let (todos, rings) = open(&folder);
        todos.apply(add("later", 3600)).unwrap();
        // The thread already sleeps for an hour and has to be woken.
        todos.apply(add("sooner", 1)).unwrap();
        assert_eq!(rings.recv_timeout(QUIET), Err(RecvTimeoutError::Timeout));
        assert_eq!(rings.recv_timeout(SOON), Ok(1));
        assert_eq!(rings.recv_timeout(QUIET), Err(RecvTimeoutError::Timeout));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn missed_ones_ring_together_at_the_next_start_and_only_then() {
        let folder = folder("missed");
        fs::create_dir_all(&folder).unwrap();
        // As a computer that was off would find it.
        let missed = br#"[{"id":1,"text":"a","due":{"kind":"moment","at":1000},"done":false},
            {"id":2,"text":"b","due":{"kind":"time","year":2020,"month":1,"day":1,"hour":9,"minute":0},"done":false},
            {"id":3,"text":"c","due":{"kind":"moment","at":1000},"done":true}]"#;
        fs::write(folder.join("todos.bin"), secret::protect(missed).unwrap()).unwrap();
        let (_first, rings) = open(&folder);
        assert_eq!(rings.recv_timeout(SOON), Ok(2));
        assert_eq!(rings.recv_timeout(QUIET), Err(RecvTimeoutError::Timeout));
        // Unanswered ones are still shown after a restart, without a sound.
        let (second, rings) = open(&folder);
        assert_eq!(rings.recv_timeout(QUIET), Err(RecvTimeoutError::Timeout));
        let ringing = |todos: &Todos| todos.view().items.iter().filter(|t| t.ringing()).count();
        assert_eq!(ringing(&second), 2);
        for id in [1, 2] {
            second
                .apply(TodoAction::SetDone { id, done: true })
                .unwrap();
        }
        assert_eq!(ringing(&open(&folder).0), 0);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn is_stored_encrypted_and_only_while_there_is_something() {
        let folder = folder("stored");
        let (todos, _rings) = open(&folder);
        assert!(!folder.exists());
        todos.apply(add("very private", 3600)).unwrap();
        let data = fs::read(folder.join("todos.bin")).unwrap();
        assert!(!data.windows(7).any(|part| part == b"private"));
        assert_eq!(open(&folder).0.view().items, todos.view().items);
        todos.apply(TodoAction::Remove { id: 1 }).unwrap();
        assert!(!folder.join("todos.bin").exists());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_damaged_list_is_kept_aside_and_told_about() {
        let folder = folder("damaged");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("todos.bin"), "nonsense").unwrap();
        let (todos, _rings) = open(&folder);
        assert!(todos.view().problem.is_some());
        assert!(folder.join("todos.damaged.bin").exists());
        todos.apply(add("a", 60)).unwrap();
        assert!(todos.view().problem.is_none());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn earlier_damaged_lists_are_all_kept() {
        let folder = folder("damaged-twice");
        fs::create_dir_all(&folder).unwrap();
        for text in ["first", "second", "third"] {
            fs::write(folder.join("todos.bin"), text).unwrap();
            open(&folder);
        }
        for (name, text) in [("", "first"), ("-2", "second"), ("-3", "third")] {
            let kept = fs::read(folder.join(format!("todos.damaged{name}.bin")));
            assert_eq!(kept.unwrap(), text.as_bytes());
        }
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_list_that_someone_else_holds_is_never_written_over() {
        use std::os::windows::fs::OpenOptionsExt;

        let folder = folder("held");
        open(&folder).0.apply(add("important", 3600)).unwrap();
        let path = folder.join("todos.bin");
        let saved = fs::read(&path).unwrap();
        let hold = || {
            let mut options = fs::OpenOptions::new();
            options.read(true).share_mode(0).open(&path).unwrap()
        };

        // Only for a moment.
        let held = hold();
        let release = thread::spawn(move || {
            thread::sleep(Duration::from_millis(80));
            drop(held);
        });
        let (todos, _rings) = open(&folder);
        assert_eq!(todos.view().items.len(), 1);
        assert!(todos.view().problem.is_none());
        release.join().unwrap();

        let held = hold();
        let (todos, _rings) = open(&folder);
        assert!(todos.view().problem.is_some());
        assert!(todos.apply(add("new", 3600)).is_err());
        drop(held);
        todos.apply(add("new", 3600)).unwrap();
        assert_eq!(fs::read(folder.join("todos.damaged.bin")).unwrap(), saved);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_change_that_cannot_be_saved_is_not_made() {
        let folder = folder("unsaved");
        // There can be no folder where a file is.
        fs::write(&folder, "in the way").unwrap();
        let (todos, _rings) = open(&folder);
        assert!(todos.apply(add("a", 60)).is_err());
        assert!(todos.view().items.is_empty());
        fs::remove_file(folder).unwrap();
    }
}
