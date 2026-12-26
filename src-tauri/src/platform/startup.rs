//! Starting with Windows, through the same per-user list that Task Manager and
//! Settings > Apps > Startup show.

use std::env;

use super::registry;
use crate::utils::Result;

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
/// Where Task Manager records which entries the user switched off.
const APPROVED: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";

struct Entry<'a> {
    name: &'a str,
    command: String,
}

impl Entry<'_> {
    /// An entry that starts some other copy, or that was switched off in Task
    /// Manager, does not count.
    fn is_enabled(&self) -> bool {
        self.matches(
            registry::text(RUN, self.name).as_deref(),
            registry::binary(APPROVED, self.name).as_deref(),
        )
    }

    fn matches(&self, command: Option<&str>, approval: Option<&[u8]>) -> bool {
        let ours = command.is_some_and(|value| value.eq_ignore_ascii_case(&self.command));
        let blocked = approval
            .and_then(|state| state.first())
            .is_some_and(|state| state % 2 == 1);
        ours && !blocked
    }

    fn set(&self, enabled: bool) -> Result<()> {
        registry::delete(APPROVED, self.name)?;
        if enabled {
            registry::set_text(RUN, self.name, &self.command)
        } else {
            registry::delete(RUN, self.name)
        }
    }
}

fn entry() -> Result<Entry<'static>> {
    Ok(Entry {
        name: "FluxDock",
        command: format!("\"{}\"", env::current_exe()?.display()),
    })
}

pub fn is_enabled() -> bool {
    entry().is_ok_and(|entry| entry.is_enabled())
}

pub fn set_enabled(enabled: bool) -> Result<()> {
    entry()?.set(enabled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_requires_our_command_and_no_disabled_flag() {
        let entry = Entry {
            name: "test",
            command: "Dock.exe".into(),
        };
        assert!(entry.matches(Some("DOCK.EXE"), None));
        assert!(entry.matches(Some("Dock.exe"), Some(&[2, 0])));
        assert!(!entry.matches(Some("Dock.exe"), Some(&[3, 0])));
        assert!(!entry.matches(Some("Other.exe"), None));
        assert!(!entry.matches(None, None));
    }

    #[test]
    #[ignore = "Windows integration: writes temporary HKCU startup registry values"]
    fn can_be_switched_on_and_off() {
        // Its own name, and a command that does nothing if it is ever run.
        let name = format!("FluxDock test {}", std::process::id());
        let entry = Entry {
            name: &name,
            command: "\"C:\\Windows\\System32\\whoami.exe\"".into(),
        };
        assert!(!entry.is_enabled());
        entry.set(true).unwrap();
        let on = entry.is_enabled();
        entry.set(false).unwrap();
        entry.set(false).unwrap();
        assert!(on && !entry.is_enabled());
        assert_eq!(registry::text(RUN, &name), None);
    }
}
