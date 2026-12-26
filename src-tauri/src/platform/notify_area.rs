//! Receives the notification area icons of other programs.
//!
//! Programs hand their icons to whichever window is found first under the
//! taskbar's class name. While the app tray is on, that is a hidden window of
//! ours, which notes the icon and passes every message on to the real taskbar.
//! Explorer therefore stays complete and simply carries on when this ends.

use std::{
    sync::{mpsc, Mutex, MutexGuard, PoisonError},
    thread::{self, JoinHandle},
};

use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        System::{
            DataExchange::COPYDATASTRUCT,
            LibraryLoader::GetModuleHandleW,
            Threading::{GetCurrentProcessId, GetCurrentThreadId},
        },
        UI::WindowsAndMessaging::{
            ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW, DestroyWindow,
            DispatchMessageW, FindWindowExW, FindWindowW, GetCursorPos, GetMessageW, GetWindowRect,
            GetWindowThreadProcessId, InSendMessage, IsWindow, PostMessageW, PostThreadMessageW,
            RegisterClassW, RegisterWindowMessageW, SendMessageTimeoutW, SendNotifyMessageW,
            SetTimer, SetWindowPos, HICON, HWND_BROADCAST, HWND_TOPMOST, MSG, MSGFLT_ALLOW,
            SMTO_ABORTIFHUNG, SWP_NOACTIVATE, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_COPYDATA,
            WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP,
            WM_SYSCOMMAND, WM_TIMER, WM_USER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
            WS_EX_TOPMOST, WS_POPUP,
        },
    },
};

use super::{actions, hwnd, icons, icons::Picture};
use crate::{
    system::TrayClick,
    utils::{Error, Result},
};

const CLASS: PCWSTR = w!("Shell_TrayWnd");
/// How often to check that programs still find our window first.
const CHECK_MS: u32 = 2000;
/// Programs wait for the answer, so a taskbar that hangs must not hold them up.
const PATIENCE_MS: u32 = 2000;

/// `COPYDATASTRUCT::dwData` for icons. Other values are for the taskbar only.
const ICON_MESSAGE: usize = 1;
const SIGNATURE: u32 = 0x3475_3423;
/// The signature and action, then a `NOTIFYICONDATAW` with 32-bit handles.
const MESSAGE_BYTES: usize = 8 + 956;

const ADD: u32 = 0;
const MODIFY: u32 = 1;
const DELETE: u32 = 2;
const SET_VERSION: u32 = 4;

const HAS_CALLBACK: u32 = 0x01;
const HAS_ICON: u32 = 0x02;
const HAS_TIP: u32 = 0x04;
const HAS_STATE: u32 = 0x08;
const HAS_GUID: u32 = 0x20;
const HIDDEN: u32 = 1;
/// Tells programs of version 3 and later that an icon was chosen.
const SELECTED: u32 = WM_USER;

/// What a program says about its icon.
#[derive(Clone, Debug, PartialEq)]
struct Message {
    action: u32,
    window: i64,
    uid: u32,
    flags: u32,
    callback: u32,
    icon: u32,
    tip: String,
    state: u32,
    state_mask: u32,
    version: u32,
    guid: Option<[u8; 16]>,
}

impl Message {
    fn parse(bytes: &[u8]) -> Option<Self> {
        // Up to the picture is always there; the rest depends on the program.
        if bytes.len() < 32 {
            return None;
        }
        let mut data = [0; MESSAGE_BYTES];
        let length = bytes.len().min(MESSAGE_BYTES);
        data[..length].copy_from_slice(&bytes[..length]);
        let number = |at: usize| u32::from_le_bytes([0, 1, 2, 3].map(|i| data[at + i]));
        if number(0) != SIGNATURE {
            return None;
        }
        let flags = number(20);
        let tip: Vec<u16> = data[32..288]
            .chunks_exact(2)
            .map(|unit| u16::from_le_bytes([unit[0], unit[1]]))
            .take_while(|&unit| unit != 0)
            .collect();
        Some(Self {
            action: number(4),
            window: i64::from(number(12)),
            uid: number(16),
            flags,
            callback: number(24),
            icon: number(28),
            tip: String::from_utf16_lossy(&tip),
            state: number(288),
            state_mask: number(292),
            version: number(808),
            guid: (flags & HAS_GUID != 0)
                .then(|| data[944..960].try_into().expect("sixteen bytes")),
        })
    }
}

#[derive(Clone, Debug)]
struct Icon {
    serial: u32,
    /// Counts the pictures, so the UI knows when to ask for a new one.
    revision: u32,
    window: i64,
    uid: u32,
    guid: Option<[u8; 16]>,
    callback: u32,
    version: u32,
    tip: String,
    hidden: bool,
    picture: Option<Picture>,
}

impl Icon {
    fn id(&self) -> String {
        format!("tray:{}", self.serial)
    }

    fn is(&self, message: &Message) -> bool {
        match (self.guid, message.guid) {
            (Some(mine), Some(other)) => mine == other,
            _ => self.window == message.window && self.uid == message.uid,
        }
    }

    /// Volume, network, power and notifications, which Windows draws itself.
    fn belongs_to_windows(&self) -> bool {
        self.guid.is_some_and(|id| {
            (0x73..=0x76).contains(&id[0]) && id[1..6] == [0xae, 0x20, 0x78, 0xe3, 0x23]
        })
    }

    /// The messages a program expects for a click, as `(wParam, lParam)`.
    fn messages(&self, click: TrayClick, at: POINT) -> Vec<(usize, isize)> {
        let mut events = match click {
            TrayClick::Left => vec![WM_LBUTTONDOWN, WM_LBUTTONUP],
            TrayClick::Double => vec![WM_LBUTTONDBLCLK, WM_LBUTTONUP],
            TrayClick::Right => vec![WM_RBUTTONDOWN, WM_RBUTTONUP],
        };
        if self.version >= 3 {
            match click {
                TrayClick::Left => events.push(SELECTED),
                TrayClick::Double => {}
                TrayClick::Right => events.push(WM_CONTEXTMENU),
            }
        }
        let pair = |low: u32, high: u32| (low & 0xffff) | (high << 16);
        let parameters = |event| {
            if self.version >= 4 {
                let place = pair(at.x as u32, at.y as u32);
                (place as usize, pair(event, self.uid) as i32 as isize)
            } else {
                (self.uid as usize, event as isize)
            }
        };
        events.into_iter().map(parameters).collect()
    }
}

struct Icons {
    list: Vec<Icon>,
    next: u32,
}

static ICONS: Mutex<Icons> = Mutex::new(Icons {
    list: Vec::new(),
    next: 1,
});
static AREA: Mutex<Option<Area>> = Mutex::new(None);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Icons {
    fn apply(&mut self, message: Message, picture: Option<Picture>) {
        let known = self.list.iter().position(|icon| icon.is(&message));
        if message.action == DELETE {
            if let Some(index) = known {
                self.list.remove(index);
            }
            return;
        }
        if !matches!(message.action, ADD | MODIFY | SET_VERSION) {
            return;
        }
        let index = known.unwrap_or_else(|| {
            self.list.push(Icon {
                serial: self.next,
                revision: 0,
                window: message.window,
                uid: message.uid,
                guid: message.guid,
                callback: 0,
                version: 0,
                tip: String::new(),
                hidden: false,
                picture: None,
            });
            self.next += 1;
            self.list.len() - 1
        });
        let icon = &mut self.list[index];
        if message.action == SET_VERSION {
            icon.version = message.version;
            return;
        }
        // A program that was restarted keeps its GUID but has a new window.
        icon.window = message.window;
        icon.uid = message.uid;
        if message.flags & HAS_CALLBACK != 0 {
            icon.callback = message.callback;
        }
        if message.flags & HAS_TIP != 0 {
            icon.tip = message.tip;
        }
        if message.flags & HAS_STATE != 0 && message.state_mask & HIDDEN != 0 {
            icon.hidden = message.state & HIDDEN != 0;
        }
        if message.flags & HAS_ICON != 0 && icon.picture != picture {
            icon.picture = picture;
            icon.revision += 1;
        }
    }
}

/// An icon that can be clicked.
#[derive(Clone, Debug)]
pub struct LiveIcon {
    pub id: String,
    /// Names the picture, and changes with it.
    pub picture: Option<String>,
    pub process: u32,
    pub tip: String,
}

/// Every icon a program shows at the moment, except our own.
pub fn live_icons() -> Vec<LiveIcon> {
    let mut icons = lock(&ICONS);
    // Programs that crash do not say goodbye.
    icons
        .list
        .retain(|icon| unsafe { IsWindow(Some(hwnd(icon.window))) }.as_bool());
    icons
        .list
        .iter()
        .filter(|icon| !icon.hidden && icon.callback != 0 && !icon.belongs_to_windows())
        .map(|icon| LiveIcon {
            id: icon.id(),
            picture: icon
                .picture
                .as_ref()
                .map(|_| format!("{}:{}", icon.id(), icon.revision)),
            process: process(icon.window),
            tip: icon.tip.trim().to_owned(),
        })
        .filter(|icon| icon.process != unsafe { GetCurrentProcessId() })
        .collect()
}

/// `None` when this does not name a picture of ours.
pub fn picture(name: &str) -> Option<Result<Vec<u8>>> {
    let (id, _) = name.strip_prefix("tray:")?.split_once(':')?;
    let icons = lock(&ICONS);
    let icon = icons.list.iter().find(|icon| icon.serial.to_string() == id);
    Some(match icon.and_then(|icon| icon.picture.as_ref()) {
        Some(picture) => icons::encode(picture),
        None => Err(Error::UnknownApp),
    })
}

/// Passes a click on to the program, which answers as it would in the taskbar.
pub fn click(id: &str, click: TrayClick) -> Result<()> {
    let icon = lock(&ICONS)
        .list
        .iter()
        .find(|icon| icon.id() == id)
        .cloned()
        .ok_or(Error::UnknownApp)?;
    let mut at = POINT::default();
    // Refused while Windows shows an administrator prompt; most programs ask again.
    let _ = unsafe { GetCursorPos(&mut at) };
    // A menu only closes by itself when its program may come to the front.
    actions::allow_foreground(process(icon.window));
    for (wparam, lparam) in icon.messages(click, at) {
        unsafe {
            PostMessageW(
                Some(hwnd(icon.window)),
                icon.callback,
                WPARAM(wparam),
                LPARAM(lparam),
            )
        }?;
    }
    Ok(())
}

fn process(window: i64) -> u32 {
    let mut id = 0;
    unsafe { GetWindowThreadProcessId(hwnd(window), Some(&mut id)) };
    id
}

struct Area {
    thread_id: u32,
    thread: JoinHandle<()>,
}

/// Starts or stops receiving icons. Without it they go straight to Explorer.
pub fn set_active(active: bool) {
    let mut area = lock(&AREA);
    if active == area.is_some() {
        return;
    }
    if let Some(Area { thread_id, thread }) = area.take() {
        let _ = unsafe { PostThreadMessageW(thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        let _ = thread.join();
        lock(&ICONS).list.clear();
        return;
    }
    let (sender, started) = mpsc::channel();
    let thread = thread::Builder::new()
        .name("notification-area".into())
        .spawn(move || {
            // Not on the main thread: every program with an icon waits for it.
            if let Err(error) = listen(&sender) {
                log::error!("Could not receive notification icons: {error}");
            }
        });
    match (thread, started.recv()) {
        (Ok(thread), Ok(thread_id)) => *area = Some(Area { thread_id, thread }),
        (Err(error), _) => log::error!("Could not start the notification area: {error}"),
        _ => {}
    }
}

fn listen(started: &mpsc::Sender<u32>) -> Result<()> {
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        // Fails harmlessly when it was registered before.
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: instance,
            lpszClassName: CLASS,
            ..Default::default()
        });
        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            CLASS,
            None,
            WS_POPUP, // Never shown.
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )?;
        // Sandboxed programs have icons too.
        let _ = ChangeWindowMessageFilterEx(window, WM_COPYDATA, MSGFLT_ALLOW, None);
        stay_first(window);
        SetTimer(Some(window), 1, CHECK_MS, None);
        let _ = started.send(GetCurrentThreadId());

        // What a new taskbar says, so that programs hand in their icons again.
        let created = RegisterWindowMessageW(w!("TaskbarCreated"));
        let _ = SendNotifyMessageW(HWND_BROADCAST, created, WPARAM(0), LPARAM(0));

        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            DispatchMessageW(&message);
        }
        DestroyWindow(window)?;
    }
    Ok(())
}

/// Explorer's own window, unless it is just restarting.
fn taskbar(ours: HWND) -> Option<HWND> {
    let mut after = None;
    while let Ok(window) = unsafe { FindWindowExW(None, after, CLASS, None) } {
        if window != ours {
            return Some(window);
        }
        after = Some(window);
    }
    None
}

/// Programs take the topmost window of the class. Ours also has the place of the
/// taskbar, for those that only want to know where it is.
fn stay_first(ours: HWND) {
    unsafe {
        if FindWindowW(CLASS, None).is_ok_and(|first| first == ours) {
            return;
        }
        let mut place = RECT::default();
        if let Some(taskbar) = taskbar(ours) {
            let _ = GetWindowRect(taskbar, &mut place);
        }
        let _ = SetWindowPos(
            ours,
            Some(HWND_TOPMOST),
            place.left,
            place.top,
            place.right - place.left,
            place.bottom - place.top,
            SWP_NOACTIVATE,
        );
    }
}

/// Returns what the taskbar answered, or `None` if there is none.
fn pass_on(ours: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<usize> {
    let taskbar = taskbar(ours)?;
    let mut answer = 0;
    unsafe {
        SendMessageTimeoutW(
            taskbar,
            message,
            wparam,
            lparam,
            SMTO_ABORTIFHUNG,
            PATIENCE_MS,
            Some(&mut answer),
        );
    }
    Some(answer)
}

unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_COPYDATA => {
            let data = &*(lparam.0 as *const COPYDATASTRUCT);
            let icon = (data.dwData == ICON_MESSAGE && !data.lpData.is_null())
                .then(|| std::slice::from_raw_parts(data.lpData.cast(), data.cbData as usize))
                .and_then(Message::parse);
            let answer = pass_on(window, message, wparam, lparam);
            LRESULT(icon.map_or(answer.unwrap_or(0), |icon| receive(icon, answer)) as isize)
        }
        WM_TIMER => {
            stay_first(window);
            LRESULT(0)
        }
        // Other programs ask the taskbar for things this way. `WM_CLOSE` must
        // not reach the default handler, which would end our window.
        WM_COMMAND | WM_SYSCOMMAND | WM_CLOSE | WM_USER..=0xbfff => {
            if InSendMessage().as_bool() {
                return LRESULT(pass_on(window, message, wparam, lparam).unwrap_or(0) as isize);
            }
            if let Some(taskbar) = taskbar(window) {
                let _ = PostMessageW(Some(taskbar), message, wparam, lparam);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(window, message, wparam, lparam),
    }
}

/// Notes an icon while its program waits, because the picture may be gone
/// afterwards. Returns the answer for the program.
fn receive(message: Message, answer: Option<usize>) -> usize {
    // The taskbar refuses icons it already has. For us they are new, and a
    // program that is told "no" might give up.
    let accepted = message.action == ADD || answer != Some(0);
    if accepted && unsafe { IsWindow(Some(hwnd(message.window))) }.as_bool() {
        let picture = (message.flags & HAS_ICON != 0 && message.icon != 0)
            .then(|| icons::from_handle(HICON(message.icon as i32 as isize as *mut _)).ok())
            .flatten();
        lock(&ICONS).apply(message, picture);
    }
    if accepted {
        answer.unwrap_or(1).max(1)
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::WM_APP;

    fn bytes(action: u32, uid: u32, flags: u32, tip: &str) -> Vec<u8> {
        let mut data = vec![0; MESSAGE_BYTES];
        let mut put =
            |at: usize, value: u32| data[at..at + 4].copy_from_slice(&value.to_le_bytes());
        put(0, SIGNATURE);
        put(4, action);
        put(12, 0x1234);
        put(16, uid);
        put(20, flags);
        put(24, WM_APP + 1);
        put(288, HIDDEN);
        put(292, HIDDEN);
        put(808, 4);
        for (index, unit) in tip.encode_utf16().enumerate() {
            data[32 + index * 2..34 + index * 2].copy_from_slice(&unit.to_le_bytes());
        }
        data[944..960].copy_from_slice(&[7; 16]);
        data
    }

    fn apply(icons: &mut Icons, action: u32, uid: u32, flags: u32, tip: &str) {
        icons.apply(
            Message::parse(&bytes(action, uid, flags, tip)).unwrap(),
            None,
        );
    }

    #[test]
    fn reads_what_programs_send() {
        let message = Message::parse(&bytes(ADD, 5, HAS_TIP | HAS_GUID, "Música")).unwrap();
        assert_eq!((message.window, message.uid), (0x1234, 5));
        assert_eq!(message.callback, WM_APP + 1);
        assert_eq!(message.tip, "Música");
        assert_eq!(message.version, 4);
        assert_eq!(message.guid, Some([7; 16]));
        assert_eq!(Message::parse(&bytes(ADD, 5, 0, "")).unwrap().guid, None);
    }

    #[test]
    fn refuses_damaged_messages() {
        assert_eq!(Message::parse(&[]), None);
        assert_eq!(Message::parse(&[0xff; MESSAGE_BYTES]), None);
        assert_eq!(Message::parse(&bytes(ADD, 1, 0, "")[..31]), None);
        // Older programs send less, newer ones may send more.
        assert!(Message::parse(&bytes(ADD, 1, 0, "")[..160]).is_some());
        let mut long = bytes(ADD, 1, 0, "");
        long.extend([0; 40]);
        assert!(Message::parse(&long).is_some());
    }

    #[test]
    fn follows_an_icon_from_start_to_end() {
        let mut icons = Icons {
            list: Vec::new(),
            next: 1,
        };
        apply(&mut icons, ADD, 1, HAS_CALLBACK | HAS_TIP, "One");
        apply(&mut icons, ADD, 2, HAS_TIP, "Two");
        // Handing one in again, as after a restart of Explorer, adds nothing.
        apply(&mut icons, ADD, 1, HAS_CALLBACK, "");
        assert_eq!(icons.list.len(), 2);
        assert_eq!(icons.list[0].tip, "One");
        apply(&mut icons, SET_VERSION, 1, 0, "");
        assert_eq!((icons.list[0].version, icons.list[1].version), (4, 0));
        apply(&mut icons, MODIFY, 1, HAS_TIP | HAS_STATE, "Changed");
        assert_eq!(icons.list[0].tip, "Changed");
        assert!(icons.list[0].hidden && !icons.list[1].hidden);
        apply(&mut icons, DELETE, 1, 0, "");
        assert_eq!(icons.list.len(), 1);
        assert_eq!(icons.list[0].id(), "tray:2");
    }

    #[test]
    fn clicks_follow_the_version_a_program_asked_for() {
        let mut icons = Icons {
            list: Vec::new(),
            next: 1,
        };
        apply(&mut icons, ADD, 9, 0, "");
        let icon = &mut icons.list[0];
        let at = POINT { x: -5, y: 700 };
        assert_eq!(
            icon.messages(TrayClick::Right, at),
            [(9, WM_RBUTTONDOWN as isize), (9, WM_RBUTTONUP as isize)]
        );
        icon.version = 4;
        let place = 0x02bc_fffb;
        assert_eq!(
            icon.messages(TrayClick::Right, at),
            [WM_RBUTTONDOWN, WM_RBUTTONUP, WM_CONTEXTMENU]
                .map(|event| (place, (event | 9 << 16) as isize))
        );
        assert_eq!(icon.messages(TrayClick::Left, at).len(), 3);
        assert_eq!(icon.messages(TrayClick::Double, at).len(), 2);
    }

    #[test]
    fn leaves_out_what_windows_draws_itself() {
        let mut icons = Icons {
            list: Vec::new(),
            next: 1,
        };
        apply(&mut icons, ADD, 1, HAS_GUID, "");
        assert!(!icons.list[0].belongs_to_windows());
        // {7820AE73-23E3-4229-82C1-E41CB67D5B9C}, the volume.
        icons.list[0].guid = Some([
            0x73, 0xae, 0x20, 0x78, 0xe3, 0x23, 0x29, 0x42, 0x82, 0xc1, 0xe4, 0x1c, 0xb6, 0x7d,
            0x5b, 0x9c,
        ]);
        assert!(icons.list[0].belongs_to_windows());
    }
}
