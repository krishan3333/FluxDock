use super::{AppIdentity, DockApp, DockSnapshot, LauncherApp, RunningWindow};

/// What the user wants to see besides the pins.
#[derive(Clone, Copy, Debug)]
pub struct Arrangement<'a> {
    /// Applications that never get an icon.
    pub excluded: &'a [AppIdentity],
    /// Show applications that are open but not pinned.
    pub running: bool,
    /// One icon per application rather than one per window.
    pub grouped: bool,
}

/// Separates an application from its window. No path or AppUserModelID can
/// contain it.
const WINDOW_MARK: char = '|';

/// The application an icon belongs to, also when it stands for one window.
pub fn application_id(id: &str) -> &str {
    id.split(WINDOW_MARK).next().unwrap_or(id)
}

/// Decides which icons there are and which windows belong to each.
///
/// `windows` must be in z-order, topmost first. `seen` remembers the order in
/// which icons appeared, so they do not jump around as focus moves between them.
pub fn build_snapshot(
    pins: &[AppIdentity],
    windows: &[RunningWindow],
    arrangement: Arrangement,
    seen: &mut Vec<String>,
) -> DockSnapshot {
    let Arrangement {
        excluded,
        running,
        grouped,
    } = arrangement;
    let is_pinned = |id: &str| pins.iter().any(|pin| pin.id == id);
    let key = |window: &RunningWindow| {
        if grouped {
            window.app.id.clone()
        } else {
            format!("{}{WINDOW_MARK}{}", window.app.id, window.window.handle)
        }
    };
    let windows: Vec<_> = windows
        .iter()
        .filter(|w| is_pinned(&w.app.id) || !excluded.iter().any(|app| app.id == w.app.id))
        .map(|window| (key(window), window))
        .collect();

    seen.retain(|key| windows.iter().any(|(other, _)| other == key));
    // EnumWindows lists the newest window first; add in reverse so that
    // applications already open at startup appear oldest first.
    for (key, _) in windows.iter().rev() {
        if !seen.contains(key) {
            seen.push(key.clone());
        }
    }

    let icon = |key: &str, id: &str, name: &str, pinned: bool| {
        let windows: Vec<_> = windows
            .iter()
            .filter(|(other, _)| other == key)
            .map(|(_, w)| w.window.clone())
            .collect();
        DockApp {
            id: id.to_owned(),
            name: name.to_owned(),
            pinned,
            active: windows.iter().any(|w| w.active),
            windows,
        }
    };

    // A pin stands for its application's windows, or for the oldest one of them.
    let mut taken = Vec::new();
    let mut apps = Vec::new();
    for pin in pins {
        let own = seen.iter().find(|key| application_id(key) == pin.id);
        let key = own.unwrap_or(&pin.id);
        apps.push(icon(key, &pin.id, &pin.name, true));
        taken.push(key);
    }
    for key in seen.iter().filter(|key| !taken.contains(key)) {
        if let Some((_, window)) = windows.iter().find(|(other, _)| other == key) {
            if running || is_pinned(&window.app.id) {
                apps.push(icon(key, key, &window.app.name, false));
            }
        }
    }
    let hidden = excluded.iter().map(|app| LauncherApp {
        id: app.id.clone(),
        name: app.name.clone(),
    });
    DockSnapshot {
        apps,
        hidden: hidden.collect(),
    }
}

/// What clicking an application's icon does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrimaryAction {
    Launch,
    Activate(i64),
    Minimize(i64),
}

pub fn primary_action(app: &DockApp) -> PrimaryAction {
    match app.windows.as_slice() {
        [] => PrimaryAction::Launch,
        [only] if only.active => PrimaryAction::Minimize(only.handle),
        // Raising the least recently used window each time visits all of them.
        [.., last] if app.active => PrimaryAction::Activate(last.handle),
        [first, ..] => PrimaryAction::Activate(first.handle),
    }
}

/// Puts `pins` in the order given by `ids`. Unknown ids are ignored and pins
/// that are not mentioned keep their relative order at the end.
pub fn reorder(pins: &mut [AppIdentity], ids: &[String]) {
    pins.sort_by_key(|pin| {
        ids.iter()
            .position(|id| *id == pin.id)
            .unwrap_or(usize::MAX)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::applications::{LaunchTarget, WindowInfo};

    fn app(id: &str) -> AppIdentity {
        AppIdentity {
            id: id.into(),
            name: id.to_uppercase(),
            target: LaunchTarget::AppUserModelId(id.into()),
        }
    }

    fn window(id: &str, handle: i64, active: bool) -> RunningWindow {
        RunningWindow {
            app: app(id),
            window: WindowInfo {
                handle,
                title: format!("{id} {handle}"),
                minimized: false,
                active,
            },
        }
    }

    const EVERYTHING: Arrangement = Arrangement {
        excluded: &[],
        running: true,
        grouped: true,
    };

    fn ids(snapshot: &DockSnapshot) -> Vec<&str> {
        snapshot.apps.iter().map(|a| a.id.as_str()).collect()
    }

    #[test]
    fn pins_come_first_and_windows_are_grouped() {
        let windows = [
            window("b", 1, true),
            window("c", 2, false),
            window("b", 3, false),
        ];
        let snapshot = build_snapshot(&[app("a"), app("b")], &windows, EVERYTHING, &mut vec![]);
        assert_eq!(ids(&snapshot), ["a", "b", "c"]);
        assert!(snapshot.apps[0].windows.is_empty());
        assert_eq!(snapshot.apps[1].windows.len(), 2);
        assert!(snapshot.apps[1].active && !snapshot.apps[2].active);
        assert!(snapshot.apps[1].pinned && !snapshot.apps[2].pinned);
    }

    #[test]
    fn running_order_is_stable_when_focus_changes() {
        let mut seen = vec![];
        build_snapshot(&[], &[window("a", 1, true)], EVERYTHING, &mut seen);
        let both = [window("b", 2, true), window("a", 1, false)];
        assert_eq!(
            ids(&build_snapshot(&[], &both, EVERYTHING, &mut seen)),
            ["a", "b"]
        );
        let swapped = [window("a", 1, true), window("b", 2, false)];
        assert_eq!(
            ids(&build_snapshot(&[], &swapped, EVERYTHING, &mut seen)),
            ["a", "b"]
        );
    }

    #[test]
    fn hidden_applications_have_no_icon_unless_pinned() {
        let windows = [window("a", 1, true), window("b", 2, false)];
        let excluded = [app("a"), app("b")];
        let arrangement = Arrangement {
            excluded: &excluded,
            ..EVERYTHING
        };
        let snapshot = build_snapshot(&[app("b")], &windows, arrangement, &mut vec![]);
        assert_eq!(ids(&snapshot), ["b"]);
        assert_eq!(snapshot.apps[0].windows.len(), 1);
        assert_eq!(snapshot.hidden.len(), 2);
    }

    #[test]
    fn ungrouped_windows_get_icons_in_a_stable_order() {
        let apart = Arrangement {
            grouped: false,
            ..EVERYTHING
        };
        let mut seen = vec![];
        let windows = [
            window("a", 3, true),
            window("b", 2, false),
            window("a", 1, false),
        ];
        let snapshot = build_snapshot(&[app("a")], &windows, apart, &mut seen);
        assert_eq!(ids(&snapshot), ["a", "b|2", "a|3"]);
        assert_eq!(snapshot.apps[0].windows[0].handle, 1);
        assert_eq!(application_id("a|3"), "a");

        let focused = [
            window("a", 1, true),
            window("a", 3, false),
            window("b", 2, false),
        ];
        let again = build_snapshot(&[app("a")], &focused, apart, &mut seen);
        assert_eq!(ids(&again), ["a", "b|2", "a|3"]);
        assert_eq!(again.apps[0].windows[0].handle, 1);
    }

    #[test]
    fn without_running_applications_only_pins_remain() {
        let pins_only = Arrangement {
            running: false,
            ..EVERYTHING
        };
        let windows = [window("a", 1, true), window("b", 2, false)];
        let snapshot = build_snapshot(&[app("b")], &windows, pins_only, &mut vec![]);
        assert_eq!(ids(&snapshot), ["b"]);
    }

    #[test]
    fn closed_applications_lose_their_place() {
        let mut seen = vec!["gone".to_owned()];
        build_snapshot(&[], &[window("a", 1, true)], EVERYTHING, &mut seen);
        assert_eq!(seen, ["a"]);
    }

    #[test]
    fn clicking_launches_activates_minimizes_or_cycles() {
        let act = |windows: &[RunningWindow]| {
            primary_action(&build_snapshot(&[app("a")], windows, EVERYTHING, &mut vec![]).apps[0])
        };
        assert_eq!(act(&[]), PrimaryAction::Launch);
        assert_eq!(act(&[window("a", 1, false)]), PrimaryAction::Activate(1));
        assert_eq!(act(&[window("a", 1, true)]), PrimaryAction::Minimize(1));
        let several = [
            window("a", 1, true),
            window("a", 2, false),
            window("a", 3, false),
        ];
        assert_eq!(act(&several), PrimaryAction::Activate(3));
        let inactive = [window("a", 1, false), window("a", 2, false)];
        assert_eq!(act(&inactive), PrimaryAction::Activate(1));
    }

    #[test]
    fn reorder_tolerates_unknown_and_missing_ids() {
        let mut pins = vec![app("a"), app("b"), app("c"), app("d")];
        reorder(&mut pins, &["c".into(), "nope".into(), "a".into()]);
        let order: Vec<_> = pins.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(order, ["c", "a", "b", "d"]);
    }
}
