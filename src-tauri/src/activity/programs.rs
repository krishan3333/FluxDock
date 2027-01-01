//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//! Turns the list of processes into programs, and says which may be ended.

use std::{collections::HashMap, time::Duration};

use crate::platform::processes::{Process, ProcessId};

/// What a process had used when it was last looked at.
#[derive(Clone, Copy, Debug, Default)]
pub struct Before {
    pub cpu: u64,
    pub transferred: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    /// The name of its file in small letters, by which processes are grouped.
    pub key: String,
    pub image: String,
    pub processes: Vec<ProcessId>,
    /// Percent of the whole computer.
    pub cpu: f32,
    pub memory: u64,
    /// Bytes each second.
    pub transferred: u64,
}

/// The browser that Windows lends to other programs, this one among them.
const WEB_VIEW: &str = "msedgewebview2.exe";

/// Without these, Windows stops, signs the user out or shows no desktop. Most
/// could not be ended anyway, but nobody should have to find out.
const CRITICAL: [&str; 32] = [
    "system",
    "registry",
    "secure system",
    "memory compression",
    "memcompression",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "lsaiso.exe",
    "dwm.exe",
    "fontdrvhost.exe",
    "svchost.exe",
    "sihost.exe",
    "taskhostw.exe",
    "explorer.exe",
    "ctfmon.exe",
    "audiodg.exe",
    "conhost.exe",
    "dllhost.exe",
    "runtimebroker.exe",
    "applicationframehost.exe",
    "shellhost.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "searchhost.exe",
    "textinputhost.exe",
    "lockapp.exe",
    "logonui.exe",
    "useroobebroker.exe",
];

pub fn is_critical(key: &str) -> bool {
    CRITICAL.contains(&key)
}

/// Processes that are new since `before` count from the next time on.
pub fn group(
    list: &[Process],
    before: &HashMap<ProcessId, Before>,
    passed: Duration,
    processors: usize,
    ours: u32,
) -> Vec<Program> {
    let by_number: HashMap<u32, &Process> = list.iter().map(|p| (p.id.number, p)).collect();
    let our_key = by_number.get(&ours).map(|us| us.image.to_lowercase());
    let seconds = passed.as_secs_f64().max(0.001);
    let mut programs: HashMap<String, Program> = HashMap::new();
    for process in list {
        let mut key = process.image.to_lowercase();
        if let Some(our_key) = &our_key {
            if key == WEB_VIEW && is_our_view(process, &by_number, ours) {
                key.clone_from(our_key);
            }
        }
        let was = before.get(&process.id);
        let cpu = was.map_or(0, |was| process.cpu.saturating_sub(was.cpu));
        let transferred = was.map_or(0, |was| process.transferred.saturating_sub(was.transferred));
        let program = programs.entry(key).or_insert_with_key(|key| Program {
            key: key.clone(),
            image: process.image.clone(),
            processes: Vec::new(),
            cpu: 0.0,
            memory: 0,
            transferred: 0,
        });
        program.processes.push(process.id);
        // In steps of 100 ns on each of the processors.
        let share = cpu as f64 / (seconds * 1e7 * processors.max(1) as f64) * 100.0;
        program.cpu = (program.cpu + share as f32).min(100.0);
        program.memory += process.memory;
        program.transferred += (transferred as f64 / seconds) as u64;
    }
    programs.into_values().collect()
}

/// Ending the window this page is drawn in would be a surprise, so what it runs
/// counts as part of FluxDock.
fn is_our_view(process: &Process, all: &HashMap<u32, &Process>, ours: u32) -> bool {
    let mut child = process;
    // Its processes are at most a few levels deep.
    for _ in 0..4 {
        if child.parent == ours {
            return true;
        }
        match all.get(&child.parent) {
            // A number may have been given to a younger process since.
            Some(parent)
                if parent.id.started <= child.id.started
                    && parent.image.eq_ignore_ascii_case(WEB_VIEW) =>
            {
                child = parent;
            }
            _ => return false,
        }
    }
    false
}

/// The name of a file without its ending, until something better is known.
pub fn plain_name(image: &str) -> &str {
    let end = image.len().saturating_sub(4);
    match image.get(end..) {
        Some(ending) if ending.eq_ignore_ascii_case(".exe") => &image[..end],
        _ => image,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(number: u32, parent: u32, image: &str) -> Process {
        Process {
            id: ProcessId {
                number,
                started: number.into(),
            },
            parent,
            image: image.into(),
            cpu: 5_000_000,
            memory: 10,
            transferred: 300,
        }
    }

    fn of<'a>(programs: &'a [Program], key: &str) -> &'a Program {
        programs.iter().find(|program| program.key == key).unwrap()
    }

    #[test]
    fn processes_of_a_program_add_up() {
        let list = [
            process(1, 0, "chrome.exe"),
            process(2, 1, "Chrome.exe"),
            process(3, 0, "other.exe"),
        ];
        let before = list.iter().take(2).map(|process| {
            let before = Before {
                cpu: 0,
                transferred: 100,
            };
            (process.id, before)
        });
        let second = Duration::from_secs(1);
        let programs = group(&list, &before.collect(), second, 4, 99);
        let chrome = of(&programs, "chrome.exe");
        assert_eq!((programs.len(), chrome.processes.len()), (2, 2));
        assert_eq!((chrome.cpu, chrome.memory), (25.0, 20));
        assert_eq!(chrome.transferred, 400);
        // It was not there before.
        assert_eq!(of(&programs, "other.exe").cpu, 0.0);
    }

    #[test]
    fn a_number_that_is_used_again_starts_from_nothing() {
        let old = process(7, 0, "a.exe");
        let mut new = process(7, 0, "a.exe");
        new.id.started = 8;
        let before = HashMap::from([(old.id, Before::default())]);
        let programs = group(&[new], &before, Duration::from_secs(1), 1, 99);
        assert_eq!(programs[0].cpu, 0.0);
    }

    #[test]
    fn our_own_view_is_a_part_of_us_and_others_are_not() {
        let list = [
            process(10, 1, "FluxDock.exe"),
            process(11, 10, "msedgewebview2.exe"),
            process(12, 11, "msedgewebview2.exe"),
            process(20, 10, "mail.exe"),
            process(21, 20, "msedgewebview2.exe"),
        ];
        let programs = group(&list, &HashMap::new(), Duration::from_secs(1), 1, 10);
        assert_eq!(of(&programs, "fluxdock.exe").processes.len(), 3);
        assert_eq!(of(&programs, "msedgewebview2.exe").processes.len(), 1);
        assert_eq!(of(&programs, "mail.exe").processes.len(), 1);
    }

    #[test]
    fn names_lose_their_ending() {
        assert_eq!(plain_name("Chrome.EXE"), "Chrome");
        assert_eq!(plain_name("System"), "System");
        assert_eq!(plain_name("é.e"), "é.e");
        assert!(is_critical("csrss.exe") && !is_critical("chrome.exe"));
    }
}
