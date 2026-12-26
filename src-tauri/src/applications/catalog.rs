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

/// Where everything stands, so that icons keep their place as focus moves
/// between them and as the user drags them.
#[derive(Clone, Debug, Default)]
pub struct Lineup {
    /// Windows, or groups of them, in the order they appeared.
    seen: Vec<String>,
    /// The icons from left to right, pinned and running ones mixed.
    icons: Vec<String>,
}

impl Lineup {
    /// Keeps known icons where they are and finds a place for new ones. Each
    /// comes with the window or group it stands for.
    fn arrange(&mut self, icons: &mut [(String, DockApp)]) {
        let current: Vec<_> = icons.iter().map(|(_, icon)| icon.id.clone()).collect();
        for (key, icon) in icons.iter() {
            if self.icons.contains(&icon.id) {
                continue;
            }
            // Pinning and grouping change an icon's name, not its place.
            let application = application_id(&icon.id);
            let renamed = self
                .icons
                .iter()
                .position(|old| !current.contains(old) && (old == key || old == application));
            if let Some(place) = renamed {
                self.icons[place].clone_from(&icon.id);
                continue;
            }
            // Beside its own kind: another window of the same application, or
            // the last pin. Everything else goes to the end.
            let beside = |other: &String| {
                application_id(other) == application
                    || icon.pinned && icons.iter().any(|(_, i)| i.pinned && i.id == *other)
            };
            let place = match self.icons.iter().rposition(beside) {
                Some(last) => last + 1,
                None if icon.pinned => 0,
                None => self.icons.len(),
            };
            self.icons.insert(place, icon.id.clone());
        }
        self.icons.retain(|id| current.contains(id));
        icons.sort_by_key(|(_, icon)| self.place(&icon.id));
    }

    /// Puts the icons in `ids` in that order, in the places they already take
    /// up together. Those not mentioned do not move, and unknown ones are
    /// ignored.
    pub fn reorder(&mut self, ids: &[String]) {
        let mut known: Vec<&String> = Vec::new();
        for id in ids {
            if self.icons.contains(id) && !known.contains(&id) {
                known.push(id);
            }
        }
        let places = (0..self.icons.len()).filter(|&i| known.contains(&&self.icons[i]));
        let places: Vec<_> = places.collect();
        for (place, id) in places.into_iter().zip(known) {
            self.icons[place].clone_from(id);
        }
    }

    /// Puts the pins in the order in which their icons stand.
    pub fn sort_pins(&self, pins: &mut [AppIdentity]) {
        pins.sort_by_key(|pin| self.place(&pin.id));
    }

    /// Where an icon stands, or any window of the application it would be.
    fn place(&self, id: &str) -> usize {
        let exact = self.icons.iter().position(|icon| icon == id);
        exact
            .or_else(|| {
                self.icons
                    .iter()
                    .position(|icon| application_id(icon) == id)
            })
            .unwrap_or(usize::MAX)
    }
}

/// Decides which icons there are and which windows belong to each.
///
/// `windows` must be in z-order, topmost first.
pub fn build_snapshot(
    pins: &[AppIdentity],
    windows: &[RunningWindow],
    arrangement: Arrangement,
    lineup: &mut Lineup,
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

    let seen = &mut lineup.seen;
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
            attention: windows.iter().any(|w| w.attention),
            windows,
        }
    };

    // A pin stands for its application's windows, or for the oldest one of them.
    let mut taken = Vec::new();
    let mut icons = Vec::new();
    for pin in pins {
        let own = seen.iter().find(|key| application_id(key) == pin.id);
        let key = own.unwrap_or(&pin.id);
        icons.push((key.clone(), icon(key, &pin.id, &pin.name, true)));
        taken.push(key);
    }
    for key in seen.iter().filter(|key| !taken.contains(key)) {
        if let Some((_, window)) = windows.iter().find(|(other, _)| other == key) {
            if running || is_pinned(&window.app.id) {
                icons.push((key.clone(), icon(key, key, &window.app.name, false)));
            }
        }
    }
    lineup.arrange(&mut icons);
    let hidden = excluded.iter().map(|app| LauncherApp {
        id: app.id.clone(),
        name: app.name.clone(),
    });
    DockSnapshot {
        apps: icons.into_iter().map(|(_, icon)| icon).collect(),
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
                attention: false,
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
        let snapshot = build_snapshot(
            &[app("a"), app("b")],
            &windows,
            EVERYTHING,
            &mut Lineup::default(),
        );
        assert_eq!(ids(&snapshot), ["a", "b", "c"]);
        assert!(snapshot.apps[0].windows.is_empty());
        assert_eq!(snapshot.apps[1].windows.len(), 2);
        assert!(snapshot.apps[1].active && !snapshot.apps[2].active);
        assert!(snapshot.apps[1].pinned && !snapshot.apps[2].pinned);
    }

    #[test]
    fn running_order_is_stable_when_focus_changes() {
        let mut lineup = Lineup::default();
        build_snapshot(&[], &[window("a", 1, true)], EVERYTHING, &mut lineup);
        let both = [window("b", 2, true), window("a", 1, false)];
        assert_eq!(
            ids(&build_snapshot(&[], &both, EVERYTHING, &mut lineup)),
            ["a", "b"]
        );
        let swapped = [window("a", 1, true), window("b", 2, false)];
        assert_eq!(
            ids(&build_snapshot(&[], &swapped, EVERYTHING, &mut lineup)),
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
        let snapshot = build_snapshot(&[app("b")], &windows, arrangement, &mut Lineup::default());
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
        let mut lineup = Lineup::default();
        let windows = [
            window("a", 3, true),
            window("b", 2, false),
            window("a", 1, false),
        ];
        let snapshot = build_snapshot(&[app("a")], &windows, apart, &mut lineup);
        assert_eq!(ids(&snapshot), ["a", "a|3", "b|2"]);
        assert_eq!(snapshot.apps[0].windows[0].handle, 1);
        assert_eq!(application_id("a|3"), "a");

        let focused = [
            window("a", 1, true),
            window("a", 3, false),
            window("b", 2, false),
        ];
        let again = build_snapshot(&[app("a")], &focused, apart, &mut lineup);
        assert_eq!(ids(&again), ["a", "a|3", "b|2"]);
        assert_eq!(again.apps[0].windows[0].handle, 1);
    }

    #[test]
    fn without_running_applications_only_pins_remain() {
        let pins_only = Arrangement {
            running: false,
            ..EVERYTHING
        };
        let windows = [window("a", 1, true), window("b", 2, false)];
        let snapshot = build_snapshot(&[app("b")], &windows, pins_only, &mut Lineup::default());
        assert_eq!(ids(&snapshot), ["b"]);
    }

    #[test]
    fn closed_applications_lose_their_place() {
        let mut lineup = Lineup::default();
        let mut show = |windows: &[RunningWindow]| {
            let snapshot = build_snapshot(&[], windows, EVERYTHING, &mut lineup);
            ids(&snapshot).join(" ")
        };
        let (a, b) = (window("a", 1, true), window("b", 2, false));
        assert_eq!(show(&[b.clone(), a.clone()]), "a b");
        assert_eq!(show(std::slice::from_ref(&b)), "b");
        assert_eq!(show(&[a, b]), "b a");
    }

    #[test]
    fn clicking_launches_activates_minimizes_or_cycles() {
        let act = |windows: &[RunningWindow]| {
            primary_action(
                &build_snapshot(&[app("a")], windows, EVERYTHING, &mut Lineup::default()).apps[0],
            )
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

    /// A dock with two pins and two other applications.
    struct Row {
        pins: Vec<AppIdentity>,
        windows: Vec<RunningWindow>,
        lineup: Lineup,
        grouped: bool,
    }

    impl Row {
        fn new() -> Self {
            Self {
                pins: vec![app("p"), app("q")],
                windows: vec![window("y", 2, true), window("x", 1, false)],
                lineup: Lineup::default(),
                grouped: true,
            }
        }

        fn show(&mut self) -> String {
            let arrangement = Arrangement {
                grouped: self.grouped,
                ..EVERYTHING
            };
            let snapshot = build_snapshot(&self.pins, &self.windows, arrangement, &mut self.lineup);
            ids(&snapshot).join(" ")
        }

        fn drag(&mut self, order: &str) -> String {
            let ids: Vec<_> = order.split(' ').map(str::to_owned).collect();
            self.lineup.reorder(&ids);
            self.lineup.sort_pins(&mut self.pins);
            self.show()
        }

        fn pins(&self) -> String {
            let ids: Vec<_> = self.pins.iter().map(|pin| pin.id.as_str()).collect();
            ids.join(" ")
        }
    }

    #[test]
    fn running_applications_can_stand_anywhere() {
        let mut row = Row::new();
        assert_eq!(row.show(), "p q x y");
        assert_eq!(row.drag("p q y x"), "p q y x");
        assert_eq!(row.drag("y q x p"), "y q x p");
        assert_eq!(row.pins(), "q p");
        // Focus moves, and something new opens.
        row.windows.reverse();
        row.windows.insert(0, window("z", 3, true));
        assert_eq!(row.show(), "y q x p z");
        // A pinned application keeps its place when it opens and closes.
        row.windows.insert(0, window("q", 4, true));
        assert_eq!(row.show(), "y q x p z");
        row.windows.clear();
        assert_eq!(row.show(), "q p");
    }

    #[test]
    fn pinning_and_unpinning_keep_an_open_application_in_place() {
        for grouped in [true, false] {
            let mut row = Row::new();
            row.grouped = grouped;
            let (x, y) = if grouped { ("x", "y") } else { ("x|1", "y|2") };
            row.show();
            row.drag(&format!("p {x} q {y}"));
            row.pins.push(app("x"));
            row.lineup.sort_pins(&mut row.pins);
            assert_eq!(row.pins(), "p x q");
            assert_eq!(row.show(), format!("p x q {y}"));
            row.pins.remove(1);
            assert_eq!(row.show(), format!("p {x} q {y}"));
        }
    }

    #[test]
    fn a_new_pin_follows_the_last_one() {
        let mut row = Row::new();
        row.show();
        row.pins.push(app("r"));
        row.lineup.sort_pins(&mut row.pins);
        assert_eq!(row.show(), "p q r x y");
    }

    #[test]
    fn changing_the_grouping_keeps_places() {
        let mut row = Row::new();
        row.windows.push(window("x", 5, false));
        row.show();
        row.drag("x p y q");
        row.grouped = false;
        assert_eq!(row.show(), "x|5 x|1 p y|2 q");
        row.grouped = true;
        assert_eq!(row.show(), "x p y q");
    }

    #[test]
    fn reordering_some_leaves_the_others_and_tolerates_nonsense() {
        let mut row = Row::new();
        row.show();
        row.drag("p x q y");
        // The settings only know about the pins.
        assert_eq!(row.drag("q p"), "q x p y");
        assert_eq!(row.drag("y nope q y"), "y x p q");
    }
}
