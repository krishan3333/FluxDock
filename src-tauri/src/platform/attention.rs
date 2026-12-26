//! Which windows ask for the user, as taskbar buttons that flash.

use crate::applications::RunningWindow;

/// Flashing alternates between on and off about twice a second. Only when it
/// stays off for this long has the program given up.
pub const SETTLE_MS: u32 = 1500;

struct Request {
    window: i64,
    title: String,
    /// The last thing heard was that the button goes dark.
    fading: bool,
}

#[derive(Default)]
pub struct Attention(Vec<Request>);

impl Attention {
    pub fn contains(&self, window: i64) -> bool {
        self.0.iter().any(|request| request.window == window)
    }

    /// Returns whether this is news.
    pub fn flash(&mut self, window: i64, title: String) -> bool {
        if let Some(request) = self.0.iter_mut().find(|r| r.window == window) {
            request.fading = false;
            return false;
        }
        self.0.push(Request {
            window,
            title,
            fading: false,
        });
        true
    }

    /// Returns whether the flashing may be over. A new title, such as a higher
    /// number of messages, does not mean that.
    pub fn redraw(&mut self, window: i64, title: String) -> bool {
        let Some(request) = self.0.iter_mut().find(|r| r.window == window) else {
            return false;
        };
        if request.title != title {
            request.title = title;
            return false;
        }
        request.fading = true;
        true
    }

    /// Forgets the windows that stopped. Returns whether there were any.
    pub fn settle(&mut self) -> bool {
        let before = self.0.len();
        self.0.retain(|request| !request.fading);
        self.0.len() != before
    }

    /// Marks the windows that wait. One the user turned to, or that closed, no
    /// longer does.
    pub fn mark(&mut self, windows: &mut [RunningWindow]) {
        self.0.retain(|request| {
            let window = windows.iter().find(|w| w.window.handle == request.window);
            window.is_some_and(|w| !w.window.active)
        });
        for window in windows {
            window.window.attention = self.contains(window.window.handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::applications::{AppIdentity, LaunchTarget, WindowInfo};

    fn window(handle: i64, active: bool) -> RunningWindow {
        RunningWindow {
            app: AppIdentity {
                id: "a".into(),
                name: "A".into(),
                target: LaunchTarget::AppUserModelId("a".into()),
            },
            window: WindowInfo {
                handle,
                title: "A".into(),
                minimized: false,
                active,
                attention: false,
            },
        }
    }

    fn marked(attention: &mut Attention, active: i64) -> Vec<i64> {
        let mut windows = [1, 2].map(|handle| window(handle, handle == active));
        attention.mark(&mut windows);
        let waiting = windows.iter().filter(|w| w.window.attention);
        waiting.map(|w| w.window.handle).collect()
    }

    #[test]
    fn lasts_until_the_user_turns_to_the_window() {
        let mut attention = Attention::default();
        assert!(attention.flash(1, "A".into()));
        assert!(!attention.flash(1, "A".into()));
        assert_eq!(marked(&mut attention, 2), [1]);
        assert_eq!(marked(&mut attention, 1), [0i64; 0]);
        assert_eq!(marked(&mut attention, 2), [0i64; 0]);
    }

    #[test]
    fn blinking_and_new_titles_do_not_end_it_but_stopping_does() {
        let mut attention = Attention::default();
        attention.flash(1, "A".into());
        assert!(attention.redraw(1, "A".into()));
        attention.flash(1, "A".into());
        assert!(!attention.settle());
        assert!(!attention.redraw(1, "A (2)".into()));
        assert!(!attention.settle());
        assert!(attention.redraw(1, "A (2)".into()));
        assert!(attention.settle() && !attention.contains(1));
        assert!(!attention.redraw(3, "B".into()));
    }

    #[test]
    fn closed_windows_are_forgotten() {
        let mut attention = Attention::default();
        attention.flash(9, "Gone".into());
        assert!(marked(&mut attention, 0).is_empty() && !attention.contains(9));
    }
}
