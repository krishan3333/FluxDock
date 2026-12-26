//! The installed applications the launcher offers.

use std::time::{Duration, Instant};

use serde::Serialize;

use super::AppIdentity;

/// How long a list is trusted before opening the launcher refreshes it.
const FRESH_FOR: Duration = Duration::from_secs(60);
pub const RECENT_LIMIT: usize = 12;

/// Documents and links that installers leave in the Start Menu.
const DOCUMENTS: [&str; 9] = [
    ".html", ".htm", ".chm", ".url", ".txt", ".rtf", ".pdf", ".md", ".hlp",
];
const LINKS: [&str; 3] = ["http://", "https://", "file:"];

/// Whether a Start Menu entry is an application rather than its paperwork.
pub fn is_worth_listing(name: &str, target: Option<&str>) -> bool {
    let name = name.to_lowercase();
    if name.starts_with("uninstall ") || name == "uninstall" {
        return false;
    }
    let Some(target) = target.map(str::to_lowercase) else {
        return true;
    };
    !LINKS.iter().any(|scheme| target.starts_with(scheme))
        && !DOCUMENTS.iter().any(|ending| target.ends_with(ending))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LauncherApp {
    pub id: String,
    pub name: String,
}

#[derive(Default)]
pub struct Library {
    apps: Vec<AppIdentity>,
    scanned: Option<Instant>,
}

impl Library {
    pub fn needs_scan(&self) -> bool {
        self.scanned.is_none_or(|at| at.elapsed() > FRESH_FOR)
    }

    /// Stores a new scan. Returns whether anything the user sees changed.
    pub fn replace(&mut self, mut apps: Vec<AppIdentity>) -> bool {
        apps.sort_by_cached_key(|app| (app.name.to_lowercase(), app.id.clone()));
        let mut seen = std::collections::HashSet::new();
        apps.retain(|app| seen.insert(app.id.clone()));
        self.scanned = Some(Instant::now());
        let changed = self.apps != apps;
        self.apps = apps;
        changed
    }

    pub fn find(&self, id: &str) -> Option<&AppIdentity> {
        self.apps.iter().find(|app| app.id == id)
    }

    pub fn view(&self) -> Vec<LauncherApp> {
        self.apps
            .iter()
            .map(|app| LauncherApp {
                id: app.id.clone(),
                name: app.name.clone(),
            })
            .collect()
    }
}

/// Moves an application to the front of the recently launched ones.
pub fn remember(recent: &mut Vec<String>, id: &str) {
    recent.retain(|other| other != id);
    recent.insert(0, id.to_owned());
    recent.truncate(RECENT_LIMIT);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::applications::LaunchTarget;

    fn app(id: &str, name: &str) -> AppIdentity {
        AppIdentity {
            id: id.into(),
            name: name.into(),
            target: LaunchTarget::AppUserModelId(id.into()),
        }
    }

    #[test]
    fn lists_programs_but_not_their_paperwork() {
        assert!(is_worth_listing("Calculator", None));
        assert!(is_worth_listing(
            "Event Viewer",
            Some("C:\\x\\eventvwr.msc")
        ));
        assert!(is_worth_listing("Rust", Some("steam://rungameid/252490")));
        assert!(is_worth_listing("Uninstaller Pro", Some("C:\\x\\pro.exe")));
        assert!(!is_worth_listing(
            "Uninstall Node.js",
            Some("C:\\msiexec.exe")
        ));
        assert!(!is_worth_listing("Help", Some("C:\\x\\Help.CHM")));
        assert!(!is_worth_listing("Website", Some("https://example.com/")));
    }

    #[test]
    fn scans_are_sorted_deduplicated_and_compared() {
        let mut library = Library::default();
        assert!(library.needs_scan());
        let scan = || vec![app("b", "beta"), app("a", "Alpha"), app("b", "beta")];
        assert!(library.replace(scan()));
        assert!(!library.replace(scan()));
        assert!(!library.needs_scan());
        let names: Vec<_> = library.view().into_iter().map(|app| app.name).collect();
        assert_eq!(names, ["Alpha", "beta"]);
        assert!(library.find("a").is_some() && library.find("c").is_none());
    }

    #[test]
    fn recent_applications_are_unique_and_limited() {
        let mut recent: Vec<String> = Vec::new();
        for id in 0..20 {
            remember(&mut recent, &id.to_string());
        }
        remember(&mut recent, "15");
        assert_eq!(recent.len(), RECENT_LIMIT);
        assert_eq!(recent[..3], ["15", "19", "18"]);
        assert_eq!(recent.iter().filter(|id| *id == "15").count(), 1);
    }
}
