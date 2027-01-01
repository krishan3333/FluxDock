//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Which picture each display shows behind its windows, and setting another.

use std::{
    env,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use windows::{
    core::{w, HSTRING, PCWSTR, PWSTR},
    Win32::{
        System::{
            Com::{CoCreateInstance, CLSCTX_ALL},
            Registry::{
                RegCloseKey, RegEnumKeyW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER,
                KEY_READ, RRF_RT_REG_SZ,
            },
        },
        UI::{
            Shell::{
                DesktopWallpaper, IDesktopWallpaper, DESKTOP_WALLPAPER_POSITION, DSS_SLIDESHOW,
                DWPOS_FILL, DWPOS_SPAN,
            },
            WindowsAndMessaging::{
                SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER,
            },
        },
    },
};

use super::{
    com::{take_string, ComGuard},
    drop_target::same_path,
};
use crate::utils::{Error, Result};

/// A display, as Windows names it, and its picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub display: String,
    /// `None` for a plain colour.
    pub picture: Option<PathBuf>,
}

/// Windows answers at once, but goes on showing the old picture for a while.
/// Deleting that before the change would leave the desktop black.
const PATIENCE: Duration = Duration::from_secs(10);
const STEP: Duration = Duration::from_millis(50);

fn desktop() -> windows::core::Result<IDesktopWallpaper> {
    unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }
}

/// What every connected display shows now.
pub fn shown() -> Result<Vec<Shown>> {
    let _com = ComGuard::new();
    // A name, or it would only be let go after COM.
    let desktop = desktop()?;
    Ok(read(&desktop)?)
}

fn read(desktop: &IDesktopWallpaper) -> windows::core::Result<Vec<Shown>> {
    let mut all = Vec::new();
    unsafe {
        for index in 0..desktop.GetMonitorDevicePathCount()? {
            let Some(display) = take_string(desktop.GetMonitorDevicePathAt(index)?) else {
                continue;
            };
            let name = HSTRING::from(&display);
            // Those that were unplugged are listed too, without a place.
            let connected = desktop
                .GetMonitorRECT(&name)
                .is_ok_and(|area| area.right > area.left);
            if connected {
                let picture = take_string(desktop.GetWallpaper(&name)?).map(PathBuf::from);
                all.push(Shown { display, picture });
            }
        }
    }
    Ok(all)
}

/// Windows changes the picture by itself every now and then.
pub fn is_slideshow() -> bool {
    let _com = ComGuard::new();
    let status = desktop().and_then(|desktop| unsafe { desktop.GetStatus() });
    status.is_ok_and(|status| status.contains(DSS_SLIDESHOW))
}

/// One picture lies across all displays together.
pub fn is_spanned() -> bool {
    let _com = ComGuard::new();
    let position = desktop().and_then(|desktop| unsafe { desktop.GetPosition() });
    position.is_ok_and(|position| position == DWPOS_SPAN)
}

/// Puts up these pictures and waits until they can be seen. Displays that are
/// not mentioned keep theirs. `span` lays one picture across all of them;
/// without it, each picture fills its own display.
pub fn show(wanted: &[Shown], span: bool) -> Result<()> {
    let _com = ComGuard::new();
    let desktop = desktop()?;
    let now = read(&desktop)?;
    let plain = wanted.iter().all(|shown| shown.picture.is_none());
    if plain && wanted.len() == now.len() {
        // No picture, only the colour of the desktop.
        unsafe {
            let update = SPIF_UPDATEINIFILE | SPIF_SENDCHANGE;
            SystemParametersInfoW(
                SPI_SETDESKWALLPAPER,
                0,
                Some(w!("").as_ptr().cast_mut().cast()),
                update,
            )?;
        }
        return Ok(());
    }
    unsafe {
        let position = desktop.GetPosition()?;
        let suits: DESKTOP_WALLPAPER_POSITION = if span { DWPOS_SPAN } else { position };
        if !span && position == DWPOS_SPAN {
            desktop.SetPosition(DWPOS_FILL)?;
        } else if suits != position {
            desktop.SetPosition(suits)?;
        }
        let first = wanted.first().and_then(|shown| shown.picture.as_ref());
        let same = wanted.iter().all(|shown| shown.picture.as_ref() == first);
        match first {
            // This also reaches displays that come back later.
            Some(picture) if same && wanted.len() == now.len() => {
                desktop.SetWallpaper(PCWSTR::null(), &HSTRING::from(picture.as_path()))?;
            }
            _ => {
                let mut result = Ok(());
                for shown in wanted {
                    let Some(picture) = &shown.picture else {
                        continue;
                    };
                    let (display, picture) = (
                        HSTRING::from(&shown.display),
                        HSTRING::from(picture.as_path()),
                    );
                    // One that was unplugged must not keep the others from theirs.
                    result = result.and(desktop.SetWallpaper(&display, &picture));
                }
                result?;
            }
        }
    }
    let look = || read(&desktop).unwrap_or_default();
    if settled(|| all_show(&look(), wanted), PATIENCE) {
        Ok(())
    } else {
        Err(Error::told("Windows did not take the picture"))
    }
}

fn settled(mut done: impl FnMut() -> bool, patience: Duration) -> bool {
    let started = Instant::now();
    while !done() {
        if started.elapsed() > patience {
            return false;
        }
        thread::sleep(STEP);
    }
    true
}

fn all_show(now: &[Shown], wanted: &[Shown]) -> bool {
    wanted.iter().all(|wanted| {
        let Some(picture) = &wanted.picture else {
            return true;
        };
        now.iter().any(|now| {
            now.display == wanted.display
                && now
                    .picture
                    .as_ref()
                    .is_some_and(|shown| same_path(shown, picture))
        })
    })
}

/// The copy Windows keeps of the picture it put up last, which outlives the
/// original file.
pub fn windows_copy() -> Option<PathBuf> {
    let copy =
        Path::new(&env::var_os("APPDATA")?).join("Microsoft\\Windows\\Themes\\TranscodedWallpaper");
    copy.is_file().then_some(copy)
}

/// The pictures of Windows' virtual desktops. Each has its own, and `shown`
/// only tells about the one in use.
pub fn on_virtual_desktops() -> Vec<PathBuf> {
    const DESKTOPS: PCWSTR =
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops\\Desktops");
    let mut pictures = Vec::new();
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, DESKTOPS, None, KEY_READ, &mut key).is_err() {
            return pictures;
        }
        let mut name = [0u16; 256];
        let mut index = 0;
        while RegEnumKeyW(key, index, Some(&mut name)).is_ok() {
            let mut path = [0u16; 1024];
            let mut size = size_of_val(&path) as u32;
            let read = RegGetValueW(
                key,
                PCWSTR(name.as_ptr()),
                w!("Wallpaper"),
                RRF_RT_REG_SZ,
                None,
                Some(path.as_mut_ptr().cast()),
                Some(&mut size),
            );
            if read.is_ok() {
                if let Ok(path) = PWSTR(path.as_mut_ptr()).to_string() {
                    pictures.push(PathBuf::from(path));
                }
            }
            index += 1;
        }
        let _ = RegCloseKey(key);
    }
    pictures.retain(|path| !path.as_os_str().is_empty());
    pictures
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(display: &str, picture: &str) -> Shown {
        Shown {
            display: display.into(),
            picture: (!picture.is_empty()).then(|| picture.into()),
        }
    }

    #[test]
    fn a_change_counts_only_once_windows_shows_it() {
        let wanted = [on("A", "D:\\new.jpg"), on("B", "")];
        let mut asked = 0;
        assert!(settled(
            || {
                asked += 1;
                let now = if asked < 4 {
                    "D:\\old.jpg"
                } else {
                    "D:\\NEW.jpg"
                };
                all_show(&[on("A", now), on("B", "D:\\old.jpg")], &wanted)
            },
            Duration::from_secs(5)
        ));
        assert_eq!(asked, 4);
        let never = || all_show(&[on("B", "D:\\new.jpg")], &wanted);
        assert!(!settled(never, Duration::from_millis(60)));
    }

    #[test]
    fn tells_what_this_desktop_shows() {
        let shown = shown().unwrap();
        assert!(shown.iter().all(|shown| !shown.display.is_empty()));
        // Only asks.
        let _ = (is_slideshow(), is_spanned(), on_virtual_desktops());
    }
}
