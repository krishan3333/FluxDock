//! Global shortcuts the user may set, and that take no keys until then.

use tauri::{AppHandle, Manager};

use crate::{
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

/// The ones that are different now.
fn changed<'a>(
    old: &DockPreferences,
    new: &'a DockPreferences,
) -> impl Iterator<Item = (Hotkey, &'a str)> {
    let before = optional(old).map(|(_, text)| text.to_owned());
    let after = optional(new).into_iter().zip(before);
    after.filter_map(|((hotkey, text), before)| (text != before).then_some((hotkey, text)))
}

/// Saves while holding the new keys, so that a taken one changes nothing.
pub fn save_with(
    app: &AppHandle,
    old: &DockPreferences,
    new: &DockPreferences,
    save: &dyn Fn() -> Result<()>,
) -> Result<()> {
    let watcher = *app.state::<Watcher>();
    let (gone, wanted): (Vec<_>, Vec<_>) = changed(old, new).partition(|(_, text)| text.is_empty());
    hold(watcher, &wanted, save)?;
    for (hotkey, _) in gone {
        watcher.release_shortcut(hotkey);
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
        let found: Vec<_> = changed(&fresh, &set).collect();
        assert_eq!(found, [(Hotkey::Switcher, "Alt+Q")]);
        assert_eq!(
            changed(&set, &fresh).collect::<Vec<_>>(),
            [(Hotkey::Switcher, "")]
        );
    }
}
