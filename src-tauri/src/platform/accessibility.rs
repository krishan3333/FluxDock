//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! What makes Windows easier to see, hear and use.

use std::{
    collections::HashSet,
    mem::size_of,
    path::{Path, PathBuf},
};

use windows::{
    core::BOOL,
    Win32::{
        Foundation::{ERROR_ACCESS_DENIED, HWND, LPARAM, WPARAM},
        UI::{
            Accessibility::{SKF_STICKYKEYSON, STICKYKEYS, STICKYKEYS_FLAGS},
            Input::KeyboardAndMouse::{
                SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
                KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_C, VK_CONTROL, VK_ESCAPE, VK_LWIN, VK_RETURN,
            },
            WindowsAndMessaging::{
                EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW,
                SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_GETSTICKYKEYS,
                SPI_SETSTICKYKEYS, WM_CLOSE,
            },
        },
    },
};

use super::{
    actions::{self, SystemPage},
    registry, tray_apps,
};
use crate::{
    controls::{Aid, Aids},
    utils::{Error, Result},
};

const COLOR_FILTERS: &str = "Software\\Microsoft\\ColorFiltering";
const AUDIO: &str = "Software\\Microsoft\\Multimedia\\Audio";
const MONO: &str = "AccessibilityMonoMixState";

const MAGNIFIER: &str = "Magnify.exe";
const NARRATOR: &str = "Narrator.exe";
const LIVE_CAPTIONS: &str = "LiveCaptions.exe";
const VOICE_ACCESS: &str = "VoiceAccess.exe";

const IN_ITS_WINDOW: Error = Error::Control("It has to be closed in its own window");
const IN_A_GAME: Error = Error::Control(
    "This needs a key press, which a game may take for cheating. Leave the full screen first",
);

pub fn current() -> Aids {
    let flag = |key, name| registry::number(key, name) == Some(1);
    Aids {
        magnifier: program(MAGNIFIER),
        narrator: program(NARRATOR),
        live_captions: program(LIVE_CAPTIONS),
        voice_access: program(VOICE_ACCESS),
        color_filters: Some(flag(COLOR_FILTERS, "Active")),
        mono_audio: Some(flag(AUDIO, MONO)),
        sticky_keys: sticky_keys()
            .ok()
            .map(|keys| keys.dwFlags.contains(SKF_STICKYKEYSON)),
    }
}

/// Some are only reached by pressing keys, which `may_press` allows.
pub fn set(aid: Aid, on: bool, may_press: bool) -> Result<()> {
    let press = |keys: &[VIRTUAL_KEY]| {
        if may_press {
            press(keys)
        } else {
            Err(IN_A_GAME)
        }
    };
    match aid {
        Aid::Magnifier => run(MAGNIFIER, on, || press(&[VK_LWIN, VK_ESCAPE])),
        Aid::Narrator => run(NARRATOR, on, || press(&[VK_LWIN, VK_CONTROL, VK_RETURN])),
        Aid::LiveCaptions => run(LIVE_CAPTIONS, on, || Err(IN_ITS_WINDOW)),
        Aid::VoiceAccess => run(VOICE_ACCESS, on, || Err(IN_ITS_WINDOW)),
        Aid::ColorFilters => {
            // Windows offers programs nothing else, and the user may not have
            // allowed the shortcut.
            if registry::number(COLOR_FILTERS, "HotkeyEnabled") != Some(1) {
                actions::open_page(SystemPage::ColorFilters)?;
                return Err(Error::Control(
                    "Turn on the keyboard shortcut for colour filters in the Windows settings first",
                ));
            }
            press(&[VK_LWIN, VK_CONTROL, VK_C])
        }
        Aid::MonoAudio => registry::set_number(AUDIO, MONO, on.into()),
        Aid::StickyKeys => {
            let mut keys = sticky_keys()?;
            keys.dwFlags = sticky(keys.dwFlags, on);
            unsafe {
                SystemParametersInfoW(
                    SPI_SETSTICKYKEYS,
                    keys.cbSize,
                    Some((&raw mut keys).cast()),
                    SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
                )?;
            }
            Ok(())
        }
    }
}

/// Always this one, whatever else has the same name.
fn in_system_folder(name: &str) -> PathBuf {
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    Path::new(&windows).join("System32").join(name)
}

fn processes(name: &str) -> Vec<u32> {
    tray_apps::processes(&HashSet::from([name.to_lowercase()])).unwrap_or_default()
}

/// Whether it runs; `None` when this version of Windows does not have it.
fn program(name: &str) -> Option<bool> {
    in_system_folder(name)
        .exists()
        .then(|| !processes(name).is_empty())
}

/// Starts one of Windows' own programs, or ends it as its close button would.
/// Some of them accept nothing from ordinary programs; those listen to
/// a shortcut that Windows itself has for them, which `otherwise` presses.
fn run(name: &str, on: bool, otherwise: impl FnOnce() -> Result<()>) -> Result<()> {
    let running = processes(name);
    if on != running.is_empty() {
        return Ok(());
    }
    if on {
        return actions::open_file(&in_system_folder(name));
    }
    if close_windows(&running) {
        Ok(())
    } else {
        otherwise()
    }
}

struct Closing<'a> {
    processes: &'a [u32],
    asked: bool,
    denied: bool,
}

/// False when there was nothing to ask, or asking was not allowed.
fn close_windows(processes: &[u32]) -> bool {
    unsafe extern "system" fn each(window: HWND, closing: LPARAM) -> BOOL {
        // SAFETY: `close_windows` passes this, and waits.
        let closing = unsafe { &mut *(closing.0 as *mut Closing) };
        let mut process = 0;
        unsafe {
            GetWindowThreadProcessId(window, Some(&mut process));
            if closing.processes.contains(&process) && IsWindowVisible(window).as_bool() {
                match PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) {
                    Ok(()) => closing.asked = true,
                    Err(error) => {
                        closing.denied |= error.code() == ERROR_ACCESS_DENIED.to_hresult();
                    }
                }
            }
        }
        true.into()
    }
    let mut closing = Closing {
        processes,
        asked: false,
        denied: false,
    };
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&raw mut closing as isize));
    }
    closing.asked && !closing.denied
}

/// Down in this order, and up the other way round.
fn strokes(keys: &[VIRTUAL_KEY]) -> Vec<(VIRTUAL_KEY, KEYBD_EVENT_FLAGS)> {
    let down = keys.iter().map(|&key| (key, KEYBD_EVENT_FLAGS::default()));
    let up = keys.iter().rev().map(|&key| (key, KEYEVENTF_KEYUP));
    down.chain(up).collect()
}

/// Only ever after a click on the switch itself, and never during a game.
fn press(keys: &[VIRTUAL_KEY]) -> Result<()> {
    let inputs: Vec<INPUT> = strokes(keys)
        .into_iter()
        .map(|(key, flags)| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: key,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        })
        .collect();
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err(Error::Refused)
    }
}

fn sticky_keys() -> Result<STICKYKEYS> {
    let mut keys = STICKYKEYS {
        cbSize: size_of::<STICKYKEYS>() as u32,
        ..Default::default()
    };
    unsafe {
        SystemParametersInfoW(
            SPI_GETSTICKYKEYS,
            keys.cbSize,
            Some((&raw mut keys).cast()),
            Default::default(),
        )?;
    }
    Ok(keys)
}

/// The user's other choices about them stay.
fn sticky(flags: STICKYKEYS_FLAGS, on: bool) -> STICKYKEYS_FLAGS {
    if on {
        flags | SKF_STICKYKEYSON
    } else {
        flags & !SKF_STICKYKEYSON
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_go_down_in_order_and_up_in_reverse() {
        let (down, up) = (KEYBD_EVENT_FLAGS::default(), KEYEVENTF_KEYUP);
        assert_eq!(
            strokes(&[VK_LWIN, VK_ESCAPE]),
            [
                (VK_LWIN, down),
                (VK_ESCAPE, down),
                (VK_ESCAPE, up),
                (VK_LWIN, up)
            ]
        );
    }

    #[test]
    fn sticky_keys_keep_their_other_options() {
        let other = STICKYKEYS_FLAGS(4);
        assert_eq!(sticky(other, true), other | SKF_STICKYKEYSON);
        assert_eq!(sticky(other | SKF_STICKYKEYSON, false), other);
    }

    #[test]
    #[ignore = "reads which aids are on"]
    fn reads_this_computer() {
        println!("{:?}", current());
        assert!(current().sticky_keys.is_some());
    }
}
