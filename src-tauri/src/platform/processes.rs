//! Ends programs that no longer answer.

use std::path::PathBuf;

use windows::{
    core::w,
    Win32::{
        Foundation::CloseHandle,
        System::Threading::{OpenProcess, PROCESS_TERMINATE},
        UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId},
    },
};

use super::{actions::end_process, hwnd, identity::process_details};
use crate::utils::{Error, Result};

/// Ending these takes the desktop or other programs along.
const SHARED: [&str; 2] = ["explorer.exe", "applicationframehost.exe"];

fn name_of(process: u32) -> Option<String> {
    let path = process_details(process).0?;
    Some(path.file_name()?.to_string_lossy().to_lowercase())
}

/// The program behind a window. Store applications live in a frame that belongs
/// to another process, for all of them together.
fn process_of(window: i64) -> Option<u32> {
    let owner = |window| {
        let mut process = 0;
        unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
        (process != 0).then_some(process)
    };
    let window = hwnd(window);
    let process = owner(window)?;
    if name_of(process)? != SHARED[1] {
        return Some(process);
    }
    let content = w!("Windows.UI.Core.CoreWindow");
    owner(unsafe { FindWindowExW(Some(window), None, content, None) }.ok()?)
}

/// The processes of these windows, if all of them can be ended from here. Those
/// of an administrator cannot.
fn endable(windows: &[i64]) -> Option<Vec<u32>> {
    let mut found = Vec::new();
    for &window in windows {
        let process = process_of(window)?;
        if found.contains(&process) {
            continue;
        }
        let shared = name_of(process).is_none_or(|name| SHARED.contains(&name.as_str()));
        if shared || process == std::process::id() || !may_end(process) {
            return None;
        }
        found.push(process);
    }
    (!found.is_empty()).then_some(found)
}

fn may_end(process: u32) -> bool {
    unsafe { OpenProcess(PROCESS_TERMINATE, false, process) }
        .map(|process| unsafe { CloseHandle(process) })
        .is_ok()
}

pub fn can_end(windows: &[i64]) -> bool {
    endable(windows).is_some()
}

/// Ends the programs behind these windows without asking them, as Task Manager
/// does. Whatever was not saved is lost.
pub fn end(windows: &[i64]) -> Result<()> {
    endable(windows)
        .ok_or(Error::Refused)?
        .into_iter()
        .try_for_each(end_process)
}

/// The program a window belongs to.
pub fn program_of(window: i64) -> Option<PathBuf> {
    process_details(process_of(window)?).0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_else_is_taken_along() {
        assert!(!can_end(&[]));
        assert!(!can_end(&[0]) && end(&[0]).is_err());
        // The desktop belongs to Explorer.
        let desktop = unsafe { windows::Win32::UI::WindowsAndMessaging::GetShellWindow() };
        if !desktop.is_invalid() {
            assert!(!can_end(&[super::super::handle(desktop)]));
        }
        assert!(may_end(std::process::id()));
    }
}
