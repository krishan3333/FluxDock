//! Settings > Personalisation > Colours > Choose your mode.

use windows::{
    core::w,
    Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::WindowsAndMessaging::{
            SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
        },
    },
};

use super::{
    registry,
    theme::{self, PERSONALIZE},
};
use crate::utils::Result;

/// How long each window may take to answer.
const ANSWER_MS: u32 = 200;

/// Windows lets the user choose for its own parts and for programs separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DarkMode {
    pub apps: bool,
    pub taskbar: bool,
}

pub fn current() -> DarkMode {
    DarkMode {
        apps: registry::number(PERSONALIZE, "AppsUseLightTheme") == Some(0),
        taskbar: !theme::is_light(),
    }
}

/// Both at once.
pub fn set(dark: bool) -> Result<()> {
    for name in ["AppsUseLightTheme", "SystemUsesLightTheme"] {
        registry::set_number(PERSONALIZE, name, (!dark).into())?;
    }
    // Programs, the taskbar and the dock look again when they hear this.
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(w!("ImmersiveColorSet").as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            ANSWER_MS,
            None,
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "reads the theme"]
    fn reads_this_computer() {
        println!("{:?}", super::current());
    }
}
