//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//! The drives of this computer and how full they are.

use std::{
    sync::{mpsc, Mutex, PoisonError},
    thread,
    time::{Duration, Instant},
};

use windows::{
    core::HSTRING,
    Win32::Storage::FileSystem::{
        GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    },
};

use crate::activity::{Drive, DriveKind};

/// What `GetDriveTypeW` answers; the bindings have no names for it.
const REMOVABLE: u32 = 2;
const FIXED: u32 = 3;
const REMOTE: u32 = 4;
const RAM_DISK: u32 = 6;

/// Any drive that is awake answers at once. One in a network may take a minute
/// to say that it is gone, and nobody waits for that.
const PATIENCE: Duration = Duration::from_millis(1500);

/// The letters that still owe an answer, one bit each. They are not asked again
/// before that, so that a silent drive cannot keep more than one thread.
static ASKED: Mutex<u32> = Mutex::new(0);

fn asked() -> std::sync::MutexGuard<'static, u32> {
    ASKED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Which letters there are, one bit each. Costs nothing and wakes nobody.
pub fn letters() -> u32 {
    unsafe { GetLogicalDrives() }
}

pub fn root(letter: char) -> String {
    format!("{letter}:\\")
}

/// In the order of their letters. Empty card readers and disc drives are left out.
pub fn all() -> Vec<Drive> {
    let present = letters();
    let mut drives: Vec<Drive> = ('A'..='Z')
        .enumerate()
        .filter(|(bit, _)| present & 1 << bit != 0)
        .filter_map(|(_, letter)| {
            let kind = match unsafe { GetDriveTypeW(&HSTRING::from(root(letter))) } {
                FIXED | RAM_DISK => DriveKind::Fixed,
                REMOVABLE => DriveKind::Removable,
                REMOTE => DriveKind::Network,
                _ => return None,
            };
            Some(Drive::new(letter, kind))
        })
        .collect();
    ask(&mut drives, look, PATIENCE);
    drives.retain(|drive| drive.space.is_some() || drive.kind != DriveKind::Removable);
    drives
}

struct Answer {
    name: String,
    /// Free and total bytes.
    space: Option<(u64, u64)>,
}

/// Asks all at once and fills in what arrives in time.
fn ask(drives: &mut [Drive], look: fn(char) -> Answer, patience: Duration) {
    let (sender, answers) = mpsc::channel();
    for drive in drives.iter() {
        let letter = drive.letter;
        let bit = 1 << (letter as u32 - 'A' as u32);
        {
            let mut asked = asked();
            if *asked & bit != 0 {
                continue;
            }
            *asked |= bit;
        }
        let sender = sender.clone();
        let spawned = thread::Builder::new().spawn(move || {
            let answer = look(letter);
            *asked() &= !bit;
            let _ = sender.send((letter, answer));
        });
        if spawned.is_err() {
            *asked() &= !bit;
        }
    }
    drop(sender);
    let until = Instant::now() + patience;
    while let Ok((letter, answer)) =
        answers.recv_timeout(until.saturating_duration_since(Instant::now()))
    {
        if let Some(drive) = drives.iter_mut().find(|drive| drive.letter == letter) {
            if !answer.name.is_empty() {
                drive.name = answer.name;
            }
            drive.space = answer.space;
        }
    }
}

fn look(letter: char) -> Answer {
    let root = HSTRING::from(root(letter));
    let (mut free, mut total) = (0, 0);
    let mut name = [0u16; 261];
    let (space, named) = unsafe {
        (
            GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None),
            GetVolumeInformationW(&root, Some(&mut name), None, None, None, None),
        )
    };
    let end = name.iter().position(|unit| *unit == 0).unwrap_or(0);
    Answer {
        name: match named {
            Ok(()) => String::from_utf16_lossy(&name[..end]).trim().to_owned(),
            Err(_) => String::new(),
        },
        space: (space.is_ok() && total > 0).then_some((free, total)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_the_drive_windows_is_on() {
        let drives = all();
        let letter = std::env::var("SystemDrive").unwrap().chars().next();
        let drive = drives.iter().find(|drive| Some(drive.letter) == letter);
        let (free, total) = drive.unwrap().space.unwrap();
        assert!(free < total);
        assert!(drives.is_sorted_by_key(|drive| drive.letter));
        assert!(letters() != 0);
    }

    #[test]
    fn nobody_waits_for_a_silent_drive() {
        fn sometimes(letter: char) -> Answer {
            if letter == 'Y' {
                thread::sleep(Duration::from_millis(700));
            }
            Answer {
                name: "Films".into(),
                space: Some((1, 2)),
            }
        }
        // Letters no other test asks about.
        let list = || ['X', 'Y'].map(|letter| Drive::new(letter, DriveKind::Network));
        let patience = Duration::from_millis(200);
        let started = Instant::now();
        let mut drives = list();
        ask(&mut drives, sometimes, patience);
        assert!(started.elapsed() < Duration::from_millis(600));
        assert_eq!(drives[0].space, Some((1, 2)));
        assert_eq!(
            (drives[1].space, drives[1].name.as_str()),
            (None, "Network drive")
        );
        // Still busy, so it is not even asked.
        let again = Instant::now();
        ask(&mut list(), sometimes, patience);
        assert!(again.elapsed() < Duration::from_millis(150));
        thread::sleep(Duration::from_millis(700));
        let mut drives = list();
        ask(&mut drives[..1], sometimes, patience);
        assert_eq!(drives[0].name, "Films");
    }
}
