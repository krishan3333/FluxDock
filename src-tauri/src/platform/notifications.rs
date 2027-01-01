//! Reads the notifications of other programs through Windows' own listener.
//!
//! Programs without a package, like this one, may read them unless the user
//! forbids it, but are not told about new ones: asking for that fails with
//! "Element not found". So whoever wants to know has to look now and then.

use std::sync::mpsc;

use windows::{
    core::{Error as NativeError, HSTRING},
    Win32::{
        Foundation::ERROR_TIMEOUT,
        UI::Shell::{SHQueryUserNotificationState, QUNS_ACCEPTS_NOTIFICATIONS, QUNS_APP},
    },
    UI::Notifications::{
        KnownNotificationBindings,
        Management::{UserNotificationListener, UserNotificationListenerAccessStatus as Status},
        NotificationKinds, NotificationSetting, ToastNotificationManager, ToastNotificationMode,
        UserNotification,
    },
};

use super::{
    apps_folder,
    com::ComGuard,
    media::{age_of, wait, PATIENCE},
    quiet,
};
use crate::{
    notifications::{Access, Key, Notice},
    utils::Result,
};

/// Any name will do: only what applies to all programs is of interest.
const OURS: &str = "FluxDock";

/// Whether there is anything to read, and if not, why.
pub fn access() -> Result<Access> {
    let _com = ComGuard::multithreaded();
    let listener = UserNotificationListener::Current()?;
    let status = listener.GetAccessStatus()?;
    if status == Status::Unspecified {
        return Ok(Access::Undecided);
    }
    if status != Status::Allowed {
        return Ok(Access::Denied);
    }
    let sending = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(OURS))
        .and_then(|notifier| notifier.Setting());
    if matches!(
        sending,
        Ok(NotificationSetting::DisabledForUser | NotificationSetting::DisabledByGroupPolicy)
    ) {
        return Ok(Access::Off);
    }
    // So that a listener that does not work is noticed by whoever turns it on.
    wait(listener.GetNotificationsAsync(NotificationKinds::Toast)?)?;
    Ok(Access::Allowed)
}

/// Lets Windows ask the user, who may take their time. Main thread only, and it
/// does not wait there: the answer is found with `access` afterwards.
pub fn ask(done: mpsc::Sender<()>) -> Result<()> {
    UserNotificationListener::Current()?
        .RequestAccessAsync()?
        .when(move |_| {
            let _ = done.send(());
        })?;
    Ok(())
}

/// Belongs to the thread that made it.
pub struct Reader {
    listener: UserNotificationListener,
    _com: ComGuard,
}

pub struct Found {
    pub key: Key,
    notification: UserNotification,
}

impl Reader {
    pub fn new() -> Result<Self> {
        let com = ComGuard::multithreaded();
        Ok(Self {
            listener: UserNotificationListener::Current()?,
            _com: com,
        })
    }

    /// Everything Windows keeps in its notification centre, without looking at
    /// what it says. `None` while the user does not allow it, because Windows
    /// would just say that there are none.
    pub fn list(&self) -> Result<Option<Vec<Found>>> {
        if self.listener.GetAccessStatus()? != Status::Allowed {
            return Ok(None);
        }
        let list = wait(
            self.listener
                .GetNotificationsAsync(NotificationKinds::Toast)?,
        )?;
        // One that cannot be read must not cost the others.
        let found = list.into_iter().filter_map(|notification| {
            let key = Key {
                created: notification.CreationTime().ok()?.UniversalTime,
                id: notification.Id().ok()?,
            };
            Some(Found { key, notification })
        });
        Ok(Some(found.collect()))
    }
}

impl Found {
    /// What the program that sent it is called by Windows.
    pub fn sender(&self) -> Option<String> {
        let id = self.notification.AppInfo().ok()?.AppUserModelId().ok()?;
        Some(id.to_string())
    }

    pub fn read(&self) -> Notice {
        let info = self.notification.AppInfo();
        let app = self.sender().and_then(|id| apps_folder::find(&id));
        let name = app.as_ref().map(|app| app.name.clone()).or_else(|| {
            let name = info.ok()?.DisplayInfo().ok()?.DisplayName().ok()?;
            Some(name.to_string())
        });
        let texts = texts(&self.notification).unwrap_or_default();
        Notice::new(self.key, app, name.unwrap_or_default(), &texts)
    }

    pub fn age(&self) -> std::time::Duration {
        age_of(self.key.created)
    }
}

fn texts(notification: &UserNotification) -> windows::core::Result<Vec<String>> {
    let visual = notification.Notification()?.Visual()?;
    let binding = visual.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?;
    let elements = binding.GetTextElements()?;
    elements
        .into_iter()
        .map(|element| Ok(element.Text()?.to_string()))
        .collect()
}

/// Whether Windows itself would hold a notification back now: during games,
/// fullscreen applications and presentations, while the computer is locked, and
/// while the user does not want to be disturbed.
pub fn is_quiet() -> bool {
    let state = unsafe { SHQueryUserNotificationState() };
    let mode = ToastNotificationManager::GetDefault().and_then(|user| user.NotificationMode());
    silences(state.ok().map(|state| state.0), mode.ok()) || quiet::is_on() == Some(true)
}

/// Older versions of Windows 11 cannot tell the mode.
fn silences(state: Option<i32>, mode: Option<ToastNotificationMode>) -> bool {
    let accepts = [QUNS_ACCEPTS_NOTIFICATIONS.0, QUNS_APP.0];
    state.is_some_and(|state| !accepts.contains(&state))
        || mode.is_some_and(|mode| mode != ToastNotificationMode::Unrestricted)
}

/// How long the user may think about the question.
pub fn wait_for_answer(answer: &mpsc::Receiver<()>) -> Result<()> {
    answer
        .recv_timeout(PATIENCE * 40)
        .map_err(|_| NativeError::from(ERROR_TIMEOUT).into())
}

#[cfg(test)]
mod tests {
    use std::{
        thread,
        time::{Duration, Instant},
    };

    use windows::{
        Data::Xml::Dom::XmlDocument, Foundation::TypedEventHandler,
        UI::Notifications::ToastNotification,
    };

    use super::*;

    #[test]
    fn stays_silent_whenever_windows_does() {
        let mode = |mode| Some(ToastNotificationMode(mode));
        assert!(!silences(Some(5), mode(0)));
        assert!(!silences(None, None) && !silences(Some(7), None));
        for busy in [1, 2, 3, 4, 6] {
            assert!(silences(Some(busy), mode(0)), "{busy}");
        }
        assert!(silences(Some(5), mode(1)) && silences(Some(5), mode(2)));
    }

    #[test]
    #[ignore = "looks at the real notifications, and prints only how many there are"]
    fn windows_answers() {
        println!("{:?}, quiet: {}", access().unwrap(), is_quiet());
        let reader = Reader::new().unwrap();
        println!("{:?} listed", reader.list().unwrap().map(|list| list.len()));
        let started = Instant::now();
        for _ in 0..100 {
            reader.list().unwrap();
        }
        println!("{:?} each", started.elapsed() / 100);
    }

    /// Once this fails, looking every few seconds is no longer needed.
    #[test]
    #[ignore = "depends on the version of Windows"]
    fn new_ones_are_not_announced() {
        let reader = Reader::new().unwrap();
        let handler = TypedEventHandler::new(|_, _| Ok(()));
        assert!(reader.listener.NotificationChanged(&handler).is_err());
    }

    /// Windows PowerShell comes with Windows and may send notifications.
    const SENDER: &str =
        "{1AC14E77-02E7-4E5D-B744-2EEB1AE5198B}\\WindowsPowerShell\\v1.0\\powershell.exe";
    const TAG: &str = "test";

    struct Sent;

    impl Sent {
        fn new() -> windows::core::Result<Self> {
            let content = XmlDocument::new()?;
            content.LoadXml(&HSTRING::from(
                "<toast><visual><binding template='ToastGeneric'><text>A test</text>\
                 <text>It works</text></binding></visual><audio silent='true'/></toast>",
            ))?;
            let toast = ToastNotification::CreateToastNotification(&content)?;
            toast.SetTag(&HSTRING::from(TAG))?;
            toast.SetGroup(&HSTRING::from(OURS))?;
            toast.SetSuppressPopup(true)?;
            ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(SENDER))?
                .Show(&toast)?;
            Ok(Self)
        }
    }

    impl Drop for Sent {
        fn drop(&mut self) {
            let [tag, group, sender] = [TAG, OURS, SENDER].map(HSTRING::from);
            let _ = ToastNotificationManager::History()
                .and_then(|history| history.RemoveGroupedTagWithId(&tag, &group, &sender));
        }
    }

    #[test]
    #[ignore = "puts a notification into the notification centre for a moment"]
    fn reads_one_of_our_own() {
        assert_eq!(
            access().unwrap(),
            Access::Allowed,
            "nothing can be checked while Windows keeps notifications away"
        );
        let reader = Reader::new().unwrap();
        let list = || reader.list().unwrap().expect("not allowed");
        let before: Vec<_> = list().iter().map(|found| found.key).collect();
        let _sent = Sent::new().unwrap();
        let started = Instant::now();
        let notice = loop {
            assert!(started.elapsed() < Duration::from_secs(5), "never arrived");
            thread::sleep(Duration::from_millis(100));
            // Others are not read, only asked who they are from.
            let found = list().into_iter().find(|found| {
                let sender = found
                    .notification
                    .AppInfo()
                    .and_then(|a| a.AppUserModelId());
                !before.contains(&found.key) && sender.is_ok_and(|id| id == SENDER)
            });
            if let Some(found) = found {
                assert!(found.age() < Duration::from_secs(10));
                break found.read();
            }
        };
        assert_eq!((&*notice.title, &*notice.text), ("A test", "It works"));
        assert!(notice.name.contains("PowerShell") && notice.app.is_some());
    }
}
