//! Global shortcuts the user may set, and that take no keys until then.

use std::sync::atomic::Ordering;

use tauri::{AppHandle, Manager};

use crate::{
    dock::DockState,
    platform::watcher::{Hotkey, Watcher},
    settings::DockPreferences,
    utils::Result,
};

pub fn optional(preferences: &DockPreferences) -> [(Hotkey, &str); 3] {
    [
        (Hotkey::Hub, &preferences.hub_shortcut),
        (Hotkey::Switcher, &preferences.switcher_shortcut),
        (Hotkey::Preview, &preferences.preview_shortcut),
    ]
}

/// The ones that are different now, and those that were set again because they
/// could not be had before.
fn changed<'a>(
    old: &DockPreferences,
    new: &'a DockPreferences,
    again: &[Hotkey],
) -> Vec<(Hotkey, &'a str)> {
    let after = optional(new).into_iter().zip(optional(old));
    after
        .filter(|((hotkey, text), (_, before))| {
            text != before || (!text.is_empty() && again.contains(hotkey))
        })
        .map(|(now, _)| now)
        .collect()
}

/// Saves while holding the new keys, so that a taken one changes nothing.
pub fn save_with(
    app: &AppHandle,
    old: &DockPreferences,
    new: &DockPreferences,
    again: &[Hotkey],
    save: &dyn Fn() -> Result<()>,
) -> Result<()> {
    let watcher = *app.state::<Watcher>();
    let changed = changed(old, new, again);
    let (gone, wanted): (Vec<_>, Vec<_>) = changed.iter().partition(|(_, text)| text.is_empty());
    hold(watcher, &wanted, save)?;
    for (hotkey, _) in gone {
        watcher.release_shortcut(hotkey);
    }
    let state = app.state::<DockState>();
    for (hotkey, _) in changed {
        state.is_ready(hotkey).store(true, Ordering::Relaxed);
    }
    Ok(())
}

fn hold(watcher: Watcher, wanted: &[(Hotkey, &str)], save: &dyn Fn() -> Result<()>) -> Result<()> {
    match wanted {
        [] => save(),
        [(hotkey, text), rest @ ..] => {
            watcher.with_shortcut(*hotkey, text.parse()?, || hold(watcher, rest, save))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn none_is_set_until_the_user_does() {
        let fresh = DockPreferences::default();
        assert!(optional(&fresh).iter().all(|(_, text)| text.is_empty()));
        let set = DockPreferences {
            switcher_shortcut: "Alt+Q".into(),
            ..Default::default()
        };
        let wanted = [(Hotkey::Switcher, "Alt+Q")];
        assert_eq!(changed(&fresh, &set, &[]), wanted);
        assert_eq!(changed(&set, &fresh, &[]), [(Hotkey::Switcher, "")]);
        // The same keys again, which another program had at the start.
        assert_eq!(changed(&set, &set, &[]), []);
        assert_eq!(changed(&set, &set, &[Hotkey::Switcher]), wanted);
        assert_eq!(changed(&fresh, &fresh, &[Hotkey::Switcher]), []);
    }
}
