//! A separate process owns the hide operation. Its input closes even if the
//! dock crashes, so no Windows preference or Explorer restart is required.
use std::{
    io::{self, Read, Write},
    process::{ChildStdin, Command, Stdio},
    sync::{mpsc, Mutex},
    thread::{self, JoinHandle},
    time::Duration,
};
use windows::{
    core::w,
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            FindWindowExW, IsWindowVisible, ShowWindowAsync, SW_HIDE, SW_SHOWNA,
        },
    },
};

static GUARD: Mutex<Option<Guard>> = Mutex::new(None);
const FLAG: &str = "--fluxdock-taskbar-guard";

struct Guard {
    input: ChildStdin,
    monitor: JoinHandle<()>,
}

impl Guard {
    fn start() -> io::Result<Self> {
        let mut child = Command::new(std::env::current_exe()?)
            .arg(FLAG)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut input = child.stdin.take().unwrap();
        let output = child.stdout.take().unwrap();
        let monitor = thread::Builder::new()
            .name("taskbar-monitor".into())
            .spawn(move || {
                let unrestored = read_hidden(output);
                let status = child.wait();
                if !unrestored.is_empty() {
                    log::error!("Taskbar guard exited before restoring the taskbar: {status:?}");
                    restore(&unrestored);
                }
            })?;
        input.write_all(b"hide")?;
        Ok(Self { input, monitor })
    }

    fn stop(self) {
        drop(self.input);
        let _ = self.monitor.join();
    }
}

pub fn set_active(active: bool) {
    let mut slot = GUARD.lock().unwrap_or_else(|e| e.into_inner());
    if active
        && slot
            .as_ref()
            .is_some_and(|guard| !guard.monitor.is_finished())
    {
        return;
    }
    if let Some(guard) = slot.take() {
        guard.stop();
    }
    if active {
        match Guard::start() {
            Ok(guard) => *slot = Some(guard),
            Err(e) => log::error!("Could not start taskbar guard: {e}"),
        }
    }
}

// Each handle is reported before hiding. Zero acknowledges a clean restore.
// EOF without that acknowledgement makes the surviving parent responsible.
fn read_hidden(mut output: impl Read) -> Vec<i64> {
    let mut hidden = Vec::new();
    let mut bytes = [0; 8];
    while output.read_exact(&mut bytes).is_ok() {
        let handle = i64::from_le_bytes(bytes);
        if handle == 0 {
            hidden.clear();
            break;
        }
        hidden.push(handle);
    }
    hidden
}

fn report(output: &mut impl Write, handle: i64) -> io::Result<()> {
    output.write_all(&handle.to_le_bytes())?;
    output.flush()
}

pub fn run_guard() -> bool {
    if std::env::args_os().nth(1).as_deref() != Some(std::ffi::OsStr::new(FLAG)) {
        return false;
    }
    let mut input = std::io::stdin();
    let mut token = [0; 4];
    if input.read_exact(&mut token).is_err() || &token != b"hide" {
        return true;
    }
    let (tx, rx) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        let _ = input.read(&mut [0]);
        drop(tx);
    });
    let mut output = std::io::stdout();
    let mut hidden = Vec::new();
    'guard: loop {
        for hwnd in taskbars() {
            unsafe {
                if IsWindowVisible(hwnd).as_bool() {
                    let handle = hwnd.0 as isize as i64;
                    if !hidden.contains(&handle) {
                        if report(&mut output, handle).is_err() {
                            break 'guard;
                        }
                        hidden.push(handle);
                    }
                    let _ = ShowWindowAsync(hwnd, SW_HIDE);
                }
            }
        }
        if rx.recv_timeout(Duration::from_millis(300)) != Err(mpsc::RecvTimeoutError::Timeout) {
            break;
        }
    }
    restore(&hidden);
    let _ = report(&mut output, 0);
    true
}

fn restore(hidden: &[i64]) {
    for hwnd in taskbars() {
        if hidden.contains(&(hwnd.0 as isize as i64)) {
            unsafe {
                let _ = ShowWindowAsync(hwnd, SW_SHOWNA);
            }
        }
    }
}

fn taskbars() -> Vec<HWND> {
    let mut bars = Vec::new();
    for class in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
        let mut after = None;
        while let Ok(hwnd) = unsafe { FindWindowExW(None, after, class, None) } {
            if hwnd.is_invalid() || bars.contains(&hwnd) {
                break;
            }
            bars.push(hwnd);
            after = Some(hwnd);
        }
    }
    bars
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_loss_recovers_only_reported_taskbars() {
        let mut pipe = Vec::new();
        report(&mut pipe, 12).unwrap();
        report(&mut pipe, 42).unwrap();
        assert_eq!(read_hidden(&pipe[..]), [12, 42]);
        assert_eq!(read_hidden(&pipe[..14]), [12]);
        report(&mut pipe, 0).unwrap();
        assert!(read_hidden(&pipe[..]).is_empty());
    }
}
