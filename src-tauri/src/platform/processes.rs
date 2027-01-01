//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//! The running processes: what each of them uses, and how to end one.
//!
//! The whole list comes from Windows in one go, so that no process has to be
//! opened to watch it. Nothing here reads the memory of another program.

use std::{
    collections::HashSet,
    mem::{offset_of, size_of},
    path::PathBuf,
};

use windows::{
    core::BOOL,
    Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation},
    Win32::{
        Foundation::{
            CloseHandle, FILETIME, HANDLE, HWND, LPARAM, STATUS_INFO_LENGTH_MISMATCH,
            UNICODE_STRING, WAIT_TIMEOUT, WPARAM,
        },
        Security::TOKEN_QUERY,
        System::Threading::{
            GetProcessTimes, IsProcessCritical, OpenProcess, OpenProcessToken, TerminateProcess,
            WaitForSingleObject, PROCESS_ACCESS_RIGHTS, PROCESS_QUERY_LIMITED_INFORMATION,
            PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
        },
        UI::WindowsAndMessaging::{
            EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE,
        },
    },
};

use super::{
    com::ComGuard,
    identity::{process_details, Resolver},
};
use crate::{applications::AppIdentity, utils::Result};

/// Windows uses a number again once its process has ended; the time it started
/// tells them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ProcessId {
    pub number: u32,
    pub started: u64,
}

#[derive(Clone, Debug)]
pub struct Process {
    pub id: ProcessId,
    /// The number of the process that started it, which may be long gone.
    pub parent: u32,
    /// The name of its file, such as `chrome.exe`.
    pub image: String,
    /// Processor time since it started, in steps of 100 ns.
    pub cpu: u64,
    /// Bytes of memory nobody else uses, as in Task Manager.
    pub memory: u64,
    /// Bytes it has read and written.
    pub transferred: u64,
}

/// `SYSTEM_PROCESS_INFORMATION`. The bindings keep a part of it under
/// `Reserved`, where Task Manager and every other monitor find it.
#[repr(C)]
struct Entry {
    next: u32,
    threads: u32,
    private_working_set: i64,
    hard_faults: u32,
    most_threads: u32,
    cycles: u64,
    started: i64,
    user: i64,
    kernel: i64,
    image: UNICODE_STRING,
    priority: i32,
    number: usize,
    parent: usize,
    handles: u32,
    session: u32,
    key: usize,
    sizes: [usize; 12],
    operations: [i64; 3],
    read: i64,
    written: i64,
    other: i64,
}

const _: () = assert!(offset_of!(Entry, image) == 56);
const _: () = assert!(offset_of!(Entry, number) == 80);
const _: () = assert!(offset_of!(Entry, operations) == 208);

/// Keeps its memory, because the list is large and read again and again.
#[derive(Default)]
pub struct Processes {
    /// Eight bytes each, so that the entries in it are aligned.
    buffer: Vec<u64>,
}

impl Processes {
    /// All but the one that stands for idle time.
    pub fn list(&mut self) -> Vec<Process> {
        if self.buffer.is_empty() {
            self.buffer = vec![0; 64 * 1024];
        }
        loop {
            let size = self.buffer.len() * 8;
            let mut needed = 0;
            let status = unsafe {
                NtQuerySystemInformation(
                    SystemProcessInformation,
                    self.buffer.as_mut_ptr().cast(),
                    size as u32,
                    &mut needed,
                )
            };
            if status == STATUS_INFO_LENGTH_MISMATCH {
                // More may start before the next try.
                self.buffer = vec![0; (needed as usize + 64 * 1024) / 8];
                continue;
            }
            if status.is_err() {
                log::warn!("Could not list the processes: {status:?}");
                return Vec::new();
            }
            // SAFETY: Windows has just filled the buffer with a chain of entries.
            return unsafe { entries(self.buffer.as_ptr().cast(), size) };
        }
    }
}

unsafe fn entries(start: *const u8, size: usize) -> Vec<Process> {
    let mut found = Vec::with_capacity(400);
    let mut offset = 0;
    while offset + size_of::<Entry>() <= size {
        let entry = unsafe { &*start.add(offset).cast::<Entry>() };
        if entry.number != 0 {
            let image = if entry.image.Buffer.is_null() {
                "System".into()
            } else {
                let length = usize::from(entry.image.Length) / 2;
                String::from_utf16_lossy(unsafe {
                    std::slice::from_raw_parts(entry.image.Buffer.0, length)
                })
            };
            found.push(Process {
                id: ProcessId {
                    number: entry.number as u32,
                    started: entry.started as u64,
                },
                parent: entry.parent as u32,
                image,
                cpu: (entry.kernel + entry.user).max(0) as u64,
                memory: entry.private_working_set.max(0) as u64,
                transferred: (entry.read + entry.written).max(0) as u64,
            });
        }
        if entry.next == 0 {
            break;
        }
        offset += entry.next as usize;
    }
    found
}

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Opens a process only if it is still the one that was listed.
fn open(id: ProcessId, access: PROCESS_ACCESS_RIGHTS) -> Result<Option<Handle>> {
    let access = access | PROCESS_QUERY_LIMITED_INFORMATION;
    let process = Handle(unsafe { OpenProcess(access, false, id.number) }?);
    let [mut started, mut ended, mut kernel, mut user] = [FILETIME::default(); 4];
    unsafe { GetProcessTimes(process.0, &mut started, &mut ended, &mut kernel, &mut user) }?;
    let started = u64::from(started.dwHighDateTime) << 32 | u64::from(started.dwLowDateTime);
    Ok((started == id.started).then_some(process))
}

/// Whether ending it could work and would not take Windows down. A process that
/// does not even let us see whose it is runs as an administrator or as Windows.
pub fn may_end(id: ProcessId) -> bool {
    let Ok(Some(process)) = open(id, PROCESS_QUERY_LIMITED_INFORMATION) else {
        return false;
    };
    let mut critical = BOOL::default();
    let mut token = HANDLE::default();
    unsafe {
        if OpenProcessToken(process.0, TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        drop(Handle(token));
        IsProcessCritical(process.0, &mut critical).is_ok() && !critical.as_bool()
    }
}

/// Asks the windows of these processes to close, which leaves them the chance to
/// save. Returns whether there were any.
pub fn ask_to_close(processes: &[ProcessId]) -> bool {
    struct Search {
        wanted: HashSet<u32>,
        found: Vec<HWND>,
    }
    unsafe extern "system" fn look(window: HWND, search: LPARAM) -> BOOL {
        // SAFETY: the pointer below outlives the call.
        let search = unsafe { &mut *(search.0 as *mut Search) };
        let mut process = 0;
        unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
        if search.wanted.contains(&process) && unsafe { IsWindowVisible(window) }.as_bool() {
            search.found.push(window);
        }
        true.into()
    }
    let mut search = Search {
        wanted: processes.iter().map(|id| id.number).collect(),
        found: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(look), LPARAM(&raw mut search as isize));
        let asked = search
            .found
            .iter()
            .filter(|window| PostMessageW(Some(**window), WM_CLOSE, WPARAM(0), LPARAM(0)).is_ok());
        asked.count() > 0
    }
}

/// Ends them without asking, as Task Manager does. Some end by themselves with
/// the first, so only what is still there afterwards counts as an error.
pub fn end(processes: &[ProcessId]) -> Result<()> {
    let mut result = Ok(());
    for &id in processes {
        let ended = open(id, PROCESS_TERMINATE).and_then(|process| match process {
            Some(process) => Ok(unsafe { TerminateProcess(process.0, 1) }?),
            None => Ok(()),
        });
        if let Err(error) = ended {
            if is_running(id) {
                result = Err(error);
            }
        }
    }
    result
}

pub fn is_running(id: ProcessId) -> bool {
    match open(id, PROCESS_SYNCHRONIZE) {
        Ok(Some(process)) => unsafe { WaitForSingleObject(process.0, 0) == WAIT_TIMEOUT },
        _ => false,
    }
}

/// Names programs, remembering answers because the shell is slow.
#[derive(Default)]
pub struct Names {
    resolver: Resolver,
}

impl Names {
    /// The application a process belongs to. One that cannot be looked at is
    /// known by the name of its file only.
    pub fn of(&mut self, id: ProcessId, image: &str) -> Option<AppIdentity> {
        let _com = ComGuard::new();
        let (path, model_id) = process_details(id.number);
        self.resolver
            .resolve(model_id, path.or_else(|| Some(PathBuf::from(image))))
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::HashMap, process::Command, time::Duration};

    use super::*;

    fn me(list: &[Process]) -> Process {
        let ours = |process: &&Process| process.id.number == std::process::id();
        list.iter().find(ours).unwrap().clone()
    }

    #[test]
    fn lists_this_program_with_what_it_uses() {
        let mut processes = Processes::default();
        let before = me(&processes.list());
        let file = std::env::current_exe().unwrap();
        assert!(file.ends_with(&before.image), "{}", before.image);
        assert!(before.memory > 100_000);

        let read = std::fs::read(&file).unwrap().len() as u64;
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_millis(60) {
            std::hint::spin_loop();
        }
        let after = me(&processes.list());
        assert_eq!(before.id, after.id);
        assert!(after.transferred - before.transferred >= read);
        // 20 ms is less than was just used, whatever else ran meanwhile.
        assert!(after.cpu - before.cpu >= 200_000);
    }

    #[test]
    fn only_ordinary_programs_may_be_ended() {
        let list = Processes::default().list();
        assert!(may_end(me(&list).id));
        let by_name: HashMap<_, _> = list.iter().map(|p| (p.image.as_str(), p.id)).collect();
        for name in ["System", "csrss.exe", "winlogon.exe", "lsass.exe"] {
            assert!(!may_end(by_name[name]), "{name}");
        }
        // The same number, but another process by now.
        let gone = ProcessId {
            started: 1,
            ..me(&list).id
        };
        assert!(!may_end(gone) && !is_running(gone));
        assert!(end(&[gone]).is_ok());
    }

    #[test]
    fn ends_a_program_without_a_window() {
        let mut child = Command::new("ping.exe")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let list = Processes::default().list();
        let found = list.iter().find(|process| process.id.number == child.id());
        let id = found.unwrap().id;
        assert!(may_end(id) && is_running(id));
        assert!(!ask_to_close(&[id]));
        end(&[id]).unwrap();
        child.wait().unwrap();
        assert!(!is_running(id));
    }
}
