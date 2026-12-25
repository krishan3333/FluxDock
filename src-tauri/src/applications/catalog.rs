use super::{AppIdentity, DockApp, DockSnapshot, RunningWindow};

/// Groups windows by application.
///
/// `windows` must be in z-order, topmost first. `seen` remembers the order in
/// which unpinned applications appeared, so icons do not jump around as focus
/// moves between them.
pub fn build_snapshot(
    pins: &[AppIdentity],
    windows: &[RunningWindow],
    seen: &mut Vec<String>,
) -> DockSnapshot {
    seen.retain(|id| windows.iter().any(|w| w.app.id == *id));
    // EnumWindows lists the newest window first; add in reverse so that
    // applications already open at startup appear oldest first.
    for running in windows.iter().rev() {
        if !seen.contains(&running.app.id) {
            seen.push(running.app.id.clone());
        }
    }

    let group = |id: &str, name: &str, pinned: bool| {
        let windows: Vec<_> = windows
            .iter()
            .filter(|w| w.app.id == id)
            .map(|w| w.window.clone())
            .collect();
        DockApp {
            id: id.to_owned(),
            name: name.to_owned(),
            pinned,
            active: windows.iter().any(|w| w.active),
            windows,
        }
    };

    let mut apps: Vec<_> = pins.iter().map(|p| group(&p.id, &p.name, true)).collect();
    for id in seen.iter() {
        if pins.iter().any(|p| p.id == *id) {
            continue;
        }
        if let Some(running) = windows.iter().find(|w| w.app.id == *id) {
            apps.push(group(id, &running.app.name, false));
        }
    }
    DockSnapshot { apps }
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
        let snapshot = build_snapshot(&[app("a"), app("b")], &windows, &mut vec![]);
        assert_eq!(ids(&snapshot), ["a", "b", "c"]);
        assert!(snapshot.apps[0].windows.is_empty());
        assert_eq!(snapshot.apps[1].windows.len(), 2);
        assert!(snapshot.apps[1].active && !snapshot.apps[2].active);
        assert!(snapshot.apps[1].pinned && !snapshot.apps[2].pinned);
    }

    #[test]
    fn running_order_is_stable_when_focus_changes() {
        let mut seen = vec![];
        build_snapshot(&[], &[window("a", 1, true)], &mut seen);
        let both = [window("b", 2, true), window("a", 1, false)];
        assert_eq!(ids(&build_snapshot(&[], &both, &mut seen)), ["a", "b"]);
        let swapped = [window("a", 1, true), window("b", 2, false)];
        assert_eq!(ids(&build_snapshot(&[], &swapped, &mut seen)), ["a", "b"]);
    }

    #[test]
    fn closed_applications_lose_their_place() {
        let mut seen = vec!["gone".to_owned()];
        build_snapshot(&[], &[window("a", 1, true)], &mut seen);
        assert_eq!(seen, ["a"]);
    }

    #[test]
    fn clicking_launches_activates_minimizes_or_cycles() {
        let act = |windows: &[RunningWindow]| {
            primary_action(&build_snapshot(&[app("a")], windows, &mut vec![]).apps[0])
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
