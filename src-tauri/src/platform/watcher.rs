//! Watches the desktop from a background thread.
//!
//! Everything here is driven by messages: WinEvents say when windows change, raw
//! input says when the mouse moves, and broadcasts say when the screen changes.
//! Short one-shot timers merge bursts of events into a single update.

use std::{
    cell::{Cell, OnceCell, RefCell},
    mem::size_of,
    sync::{mpsc, Arc},
    thread,
};

use windows::{
    core::w,
    Win32::{
        Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Security::TOKEN_QUERY,
        System::{
            LibraryLoader::GetModuleHandleW,
            Power::{
                RegisterPowerSettingNotification, UnregisterPowerSettingNotification, HPOWERNOTIFY,
                POWERBROADCAST_SETTING,
            },
            SystemServices::GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS,
            Threading::{
                GetCurrentProcessId, OpenProcess, OpenProcessToken,
                PROCESS_QUERY_LIMITED_INFORMATION,
            },
        },
        UI::{
            Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK},
            Input::{
                GetRawInputData,
                KeyboardAndMouse::{
                    GetAsyncKeyState, GetKeyState, RegisterHotKey, UnregisterHotKey,
                    HOT_KEY_MODIFIERS, MOD_ALT, MOD_NOREPEAT, MOD_SHIFT, VIRTUAL_KEY, VK_CAPITAL,
                    VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
                },
                RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER,
                RIDEV_INPUTSINK, RIDEV_REMOVE, RID_INPUT, RIM_TYPEKEYBOARD,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DeregisterShellHookWindow, DispatchMessageW,
                GetAncestor, GetCursorPos, GetForegroundWindow, GetMessageW, GetWindowRect,
                GetWindowThreadProcessId, IsWindowVisible, KillTimer, PostMessageW, RegisterClassW,
                RegisterShellHookWindow, RegisterWindowMessageW, SendMessageW, SetTimer,
                TranslateMessage, CHILDID_SELF, DEVICE_NOTIFY_WINDOW_HANDLE, EVENT_OBJECT_CLOAKED,
                EVENT_OBJECT_CREATE, EVENT_OBJECT_HIDE, EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, GA_ROOT, HSHELL_HIGHBIT,
                HSHELL_REDRAW, MSG, OBJID_WINDOW, PBT_APMRESUMEAUTOMATIC, PBT_POWERSETTINGCHANGE,
                RI_KEY_BREAK, RI_MOUSE_LEFT_BUTTON_DOWN, RI_MOUSE_MIDDLE_BUTTON_DOWN,
                RI_MOUSE_RIGHT_BUTTON_DOWN, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP,
                WM_DISPLAYCHANGE, WM_HOTKEY, WM_INPUT, WM_POWERBROADCAST, WM_SETTINGCHANGE,
                WM_TIMECHANGE, WM_TIMER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
            },
        },
    },
};

use super::{
    attention::{Attention, SETTLE_MS},
    com::ComGuard,
    enumerate::{is_ours, title, WindowLister},
    fullscreen, handle,
    hit_test::HitRegions,
    hwnd,
    metrics::Sampler,
    power,
};
use crate::{
    applications::RunningWindow,
    island::Battery,
    news::News,
    settings::Shortcut,
    system::Metrics,
    utils::{Error, Result},
};

const SCAN_TIMER: usize = 1;
const SCREEN_TIMER: usize = 2;
const POINTER_TIMER: usize = 3;
const FULLSCREEN_TIMER: usize = 4;
const SETTLE_TIMER: usize = 5;
const METRICS_TIMER: usize = 6;
const ATTENTION_TIMER: usize = 7;

/// Long enough to merge the burst of events a new window causes, short enough
/// that the active indicator still feels immediate.
const SCAN_DELAY_MS: u32 = 40;
const SCREEN_DELAY_MS: u32 = 250;
const POINTER_INTERVAL_MS: u32 = 100;
const FULLSCREEN_DELAY_MS: u32 = 120;
const SETTLE_DELAY_MS: u32 = 10;
/// The first reading comes sooner, so the widgets are not empty for long.
const FIRST_METRICS_MS: u32 = 400;
const METRICS_INTERVAL_MS: u32 = 2000;

/// Missing from the bindings; defined like this in `winuser.h`.
const HSHELL_FLASH: u32 = HSHELL_REDRAW | HSHELL_HIGHBIT;

const CHECK_POINTER: u32 = WM_APP + 1;
const SET_MONITORING: u32 = WM_APP + 2;
const RESERVE_SHORTCUT: u32 = WM_APP + 3;
const CHECK_FOREGROUND: u32 = WM_APP + 4;
const FINISH_SHORTCUT: u32 = WM_APP + 5;
const RELEASE_SHORTCUT: u32 = WM_APP + 6;
const SET_NUMBERS: u32 = WM_APP + 7;

/// Registrations for the digits follow these of the other shortcuts.
const NUMBER_IDS: i32 = 100;
const FOLLOW: u32 = WM_APP + 8;

/// What `FOLLOW` asks for.
const CAPS_LOCK: usize = 1;
const BRIGHTNESS: usize = 2;

/// What a global shortcut opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hotkey {
    Launcher,
    Clipboard,
    Hub,
    Switcher,
    Preview,
}

impl Hotkey {
    const COUNT: usize = 5;
    const ALL: [Self; Self::COUNT] = [
        Self::Launcher,
        Self::Clipboard,
        Self::Hub,
        Self::Switcher,
        Self::Preview,
    ];

    /// Each has two registrations, so that one can replace the other.
    fn ids(self) -> [i32; 2] {
        let first = self as i32 * 2 + 1;
        [first, first + 1]
    }
}

type Binding = (i32, Shortcut);

/// Keep the original Windows registration throughout the disk write. Otherwise
/// another process could take it before a failed write can be rolled back.
struct Shortcuts {
    ids: [i32; 2],
    active: Cell<Option<Binding>>,
    pending: Cell<Option<Binding>>,
}

impl Shortcuts {
    fn new(hotkey: Hotkey) -> Self {
        Self {
            ids: hotkey.ids(),
            active: Cell::default(),
            pending: Cell::default(),
        }
    }

    fn is_active(&self, id: i32) -> bool {
        self.active.get().is_some_and(|(active, _)| active == id)
    }

    fn reserve(&self, shortcut: Shortcut, register: impl FnOnce(i32) -> bool) -> bool {
        if self.pending.get().is_some() {
            return false;
        }
        if self.active.get().is_some_and(|(_, key)| key == shortcut) {
            return true;
        }
        let [first, second] = self.ids;
        let id = if self.is_active(first) { second } else { first };
        if !register(id) {
            return false;
        }
        self.pending.set(Some((id, shortcut)));
        true
    }

    /// Returns the registration to release, if any.
    fn finish(&self, saved: bool) -> Option<i32> {
        let candidate = self.pending.take()?;
        if saved {
            self.active.replace(Some(candidate)).map(|(id, _)| id)
        } else {
            Some(candidate.0)
        }
    }
}

pub enum ShellEvent {
    /// Open application windows, topmost first.
    Windows(Vec<RunningWindow>),
    /// Resolution, scaling, taskbar or theme may have changed.
    ScreenChanged,
    PointerEntered,
    PointerLeft,
    PressedOutside,
    /// Something that was dragged over the dock is no longer held.
    DragEnded,
    /// The pointer came close to an auto-hiding dock, or went away again.
    Near(bool),
    /// A fullscreen application came to the front or left it.
    Fullscreen(bool),
    /// The battery level or the charger may have changed.
    Battery(Battery),
    /// The computer woke from sleep.
    Resumed,
    /// Another application came to the front.
    Activated,
    Metrics(Metrics),
    /// Caps Lock or the brightness of the built-in screen changed.
    News(News),
    /// The user changed the clock or the time zone.
    ClockChanged,
    /// A global shortcut was pressed.
    Shortcut(Hotkey),
    /// Alt+Shift and a digit from 1 to 9.
    Number(u8),
}

type Handler = Box<dyn Fn(ShellEvent)>;

/// Raw input is the only way to be told of Caps Lock, and it tells of every key.
/// So it is never on while a game may be running, on whichever monitor.
#[derive(Clone, Copy, Debug, Default)]
struct Keyboard {
    wanted: bool,
    /// The active window is known, and did not change a moment ago.
    settled: bool,
    /// Whether the active window fills its monitor, or the last one that was not
    /// the dock's. `None` before the first look, and while nothing is active.
    game: Option<bool>,
}

impl Keyboard {
    fn may_be_heard(self) -> bool {
        self.wanted && self.settled && self.game == Some(false)
    }
}

struct Context {
    window: HWND,
    taskbar_created: u32,
    /// Windows tells the taskbar about windows with this message.
    shell_hook: u32,
    attention: RefCell<Attention>,
    regions: Arc<HitRegions>,
    handler: Handler,
    lister: RefCell<WindowLister>,
    scan_pending: Cell<bool>,
    inside: Cell<bool>,
    near: Cell<bool>,
    settle_pending: Cell<bool>,
    fullscreen: Cell<bool>,
    fullscreen_pending: Cell<bool>,
    shortcuts: [Shortcuts; Hotkey::COUNT],
    numbers: Cell<bool>,
    /// Present while the load widgets are on screen.
    sampler: RefCell<Option<Sampler>>,
    /// Follows the active application's windows as they move and resize.
    location_hook: Cell<HWINEVENTHOOK>,
    /// The process that hook belongs to.
    followed: Cell<u32>,
    keyboard: Cell<Keyboard>,
    /// The keyboard is listened to now.
    hears_keyboard: Cell<bool>,
    /// Present while changes of the brightness are wanted.
    brightness_notice: Cell<Option<HPOWERNOTIFY>>,
    brightness: Cell<Option<u8>>,
}

thread_local! {
    static CONTEXT: OnceCell<Context> = const { OnceCell::new() };
}

fn with_context(action: impl FnOnce(&Context)) {
    CONTEXT.with(|context| {
        if let Some(context) = context.get() {
            action(context);
        }
    });
}

#[derive(Clone, Copy)]
pub struct Watcher {
    window: i64,
}

impl Watcher {
    /// Re-evaluates the pointer after the dock's shapes changed under it.
    pub fn check_pointer(self) {
        self.post(CHECK_POINTER, 0);
    }

    /// Looks at the active application again, after the dock changed monitor or
    /// brought a window forward itself, which Windows may not announce.
    pub fn check_foreground(self) {
        self.post(CHECK_FOREGROUND, 0);
    }

    /// Starts or stops measuring processor and memory load.
    pub fn set_monitoring(self, on: bool) {
        self.post(SET_MONITORING, usize::from(on));
    }

    /// Starts or stops reporting Caps Lock and the brightness.
    pub fn follow(self, caps_lock: bool, brightness: bool) {
        let what = if caps_lock { CAPS_LOCK } else { 0 } | if brightness { BRIGHTNESS } else { 0 };
        self.post(FOLLOW, what);
    }

    /// Replaces the global shortcut. The previous one is kept if this fails.
    pub fn with_shortcut(
        self,
        hotkey: Hotkey,
        shortcut: Shortcut,
        save: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        // Shortcuts belong to the thread that registers them. This waits for
        // the answer.
        let registered = unsafe {
            SendMessageW(
                hwnd(self.window),
                RESERVE_SHORTCUT,
                Some(WPARAM(
                    shortcut.modifiers as usize | (hotkey as usize) << 16,
                )),
                Some(LPARAM(shortcut.key as isize)),
            )
        };
        if registered.0 != 1 {
            return Err(Error::ShortcutTaken);
        }
        let result = save();
        unsafe {
            SendMessageW(
                hwnd(self.window),
                FINISH_SHORTCUT,
                Some(WPARAM(usize::from(result.is_ok()))),
                Some(LPARAM(hotkey as isize)),
            );
        }
        result
    }

    /// Gives a global shortcut back to other programs.
    pub fn release_shortcut(self, hotkey: Hotkey) {
        self.post(RELEASE_SHORTCUT, hotkey as usize);
    }

    /// Takes Alt+Shift+1 to Alt+Shift+9, or gives them back.
    pub fn set_numbers(self, on: bool) {
        self.post(SET_NUMBERS, usize::from(on));
    }

    fn post(self, message: u32, value: usize) {
        let window = hwnd(self.window);
        if let Err(error) = unsafe { PostMessageW(Some(window), message, WPARAM(value), LPARAM(0)) }
        {
            log::warn!("The watcher is not responding: {error}");
        }
    }
}

/// Starts watching. The first scan is delivered straight away.
pub fn spawn(
    regions: Arc<HitRegions>,
    handler: impl Fn(ShellEvent) + Send + 'static,
) -> Result<Watcher> {
    let (sender, started) = mpsc::channel();
    thread::Builder::new()
        .name("shell-watcher".into())
        .spawn(move || {
            let _com = ComGuard::new();
            match start(regions, Box::new(handler)) {
                Ok(window) => {
                    let _ = sender.send(Ok(Watcher {
                        window: handle(window),
                    }));
                    run();
                }
                Err(error) => {
                    let _ = sender.send(Err(error));
                }
            }
        })?;
    Ok(started
        .recv()
        .unwrap_or_else(|_| Err(windows::core::Error::from_thread()))?)
}

fn start(regions: Arc<HitRegions>, handler: Handler) -> windows::core::Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        let class = w!("FluxDockWatcher");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: class,
            ..Default::default()
        });
        // Never shown. It cannot be a message-only window because those do not
        // receive broadcasts such as WM_DISPLAYCHANGE.
        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class,
            w!("FluxDock watcher"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )?;
        listen(window, MOUSE, true)?;
        CONTEXT.with(|context| {
            let _ = context.set(Context {
                window,
                taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
                shell_hook: RegisterWindowMessageW(w!("SHELLHOOK")),
                attention: RefCell::default(),
                regions,
                handler,
                lister: RefCell::default(),
                scan_pending: Cell::new(false),
                inside: Cell::new(false),
                near: Cell::new(false),
                settle_pending: Cell::new(false),
                fullscreen: Cell::new(false),
                fullscreen_pending: Cell::new(false),
                shortcuts: Hotkey::ALL.map(Shortcuts::new),
                numbers: Cell::new(false),
                sampler: RefCell::default(),
                location_hook: Cell::default(),
                followed: Cell::new(0),
                keyboard: Cell::default(),
                hears_keyboard: Cell::new(false),
                brightness_notice: Cell::default(),
                brightness: Cell::default(),
            });
        });
        Ok(window)
    }
}

/// Among the generic desktop controls of `RAWINPUTDEVICE`.
const MOUSE: u16 = 2;
const KEYBOARD: u16 = 6;

/// Asks for its input even while another application is active. Windows sends
/// a copy; nothing stands between the device and the other application.
fn listen(window: HWND, device: u16, listen: bool) -> windows::core::Result<()> {
    let device = RAWINPUTDEVICE {
        usUsagePage: 1, // Generic desktop controls
        usUsage: device,
        dwFlags: if listen {
            RIDEV_INPUTSINK
        } else {
            RIDEV_REMOVE
        },
        hwndTarget: if listen { window } else { HWND::default() },
    };
    unsafe { RegisterRawInputDevices(&[device], size_of::<RAWINPUTDEVICE>() as u32) }
}

fn run() {
    let ranges = [
        (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
        (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
        (EVENT_OBJECT_CREATE, EVENT_OBJECT_HIDE), // Create, destroy, show, hide
        (EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE),
        (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
    ];
    let hooks = ranges.map(|(first, last)| {
        // When the dock brings a window forward, Windows counts that as the
        // dock's own event, so those must not be skipped.
        let flags = if first == EVENT_SYSTEM_FOREGROUND {
            WINEVENT_OUTOFCONTEXT
        } else {
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS
        };
        let hook = unsafe { SetWinEventHook(first, last, None, Some(on_event), 0, 0, flags) };
        if hook.is_invalid() {
            log::error!("Could not watch window events {first:#x}-{last:#x}");
        }
        hook
    });

    with_context(|context| {
        context.scan();
        context.foreground_changed();
        power::notify(context.window);
        if !unsafe { RegisterShellHookWindow(context.window) }.as_bool() {
            log::warn!("Windows that ask for attention will go unnoticed");
        }
    });

    let mut message = MSG::default();
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    for hook in hooks {
        unsafe {
            let _ = UnhookWinEvent(hook);
        }
    }
    with_context(|context| {
        let _ = unsafe { DeregisterShellHookWindow(context.window) };
    });
}

unsafe extern "system" fn on_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    if object != OBJID_WINDOW.0 || child != CHILDID_SELF as i32 || window.is_invalid() {
        return;
    }
    // Controls inside windows raise these events constantly. A window that has
    // already been destroyed has no ancestor and still matters.
    let root = unsafe { GetAncestor(window, GA_ROOT) };
    if !root.is_invalid() && root != window {
        return;
    }
    with_context(|context| {
        match event {
            // Not worth a scan: the list does not show positions.
            EVENT_OBJECT_LOCATIONCHANGE => return context.window_moved(window),
            // The launcher takes the keyboard; that is not another application.
            EVENT_SYSTEM_FOREGROUND if is_ours(window) => return,
            EVENT_SYSTEM_FOREGROUND => {
                context.foreground_changed();
                (context.handler)(ShellEvent::Activated);
            }
            _ => {}
        }
        context.schedule_scan();
    });
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let mut answer = None;
    with_context(|context| answer = context.handle(message, wparam, lparam));
    if let Some(answer) = answer {
        return LRESULT(answer);
    }
    // Raw input in particular must reach the default handler to be released.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

impl Context {
    /// May be re-entered while the shell is being queried, so it only touches
    /// cells and never holds a borrow across a call. Returns an answer only to
    /// messages that expect one.
    fn handle(&self, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<isize> {
        match message {
            RESERVE_SHORTCUT => {
                let shortcut = Shortcut {
                    modifiers: wparam.0 as u32 & 0xffff,
                    key: lparam.0 as u32,
                };
                let reserved = self.shortcuts[wparam.0 >> 16].reserve(shortcut, |id| {
                    let modifiers = HOT_KEY_MODIFIERS(shortcut.modifiers) | MOD_NOREPEAT;
                    unsafe { RegisterHotKey(Some(self.window), id, modifiers, shortcut.key) }
                        .inspect_err(|error| log::warn!("Could not register the shortcut: {error}"))
                        .is_ok()
                });
                return Some(reserved.into());
            }
            FINISH_SHORTCUT => {
                if let Some(id) = self.shortcuts[lparam.0 as usize].finish(wparam.0 != 0) {
                    self.unregister(id);
                }
                return Some(1);
            }
            RELEASE_SHORTCUT => {
                if let Some((id, _)) = self.shortcuts[wparam.0].active.take() {
                    self.unregister(id);
                }
            }
            SET_NUMBERS => self.set_numbers(wparam.0 != 0),
            WM_HOTKEY if (NUMBER_IDS + 1..=NUMBER_IDS + 9).contains(&(wparam.0 as i32)) => {
                (self.handler)(ShellEvent::Number((wparam.0 as i32 - NUMBER_IDS) as u8));
            }
            WM_HOTKEY => {
                let pressed = Hotkey::ALL
                    .into_iter()
                    .find(|&hotkey| self.shortcuts[hotkey as usize].is_active(wparam.0 as i32));
                if let Some(hotkey) = pressed {
                    (self.handler)(ShellEvent::Shortcut(hotkey));
                }
            }
            WM_TIMECHANGE => (self.handler)(ShellEvent::ClockChanged),
            SET_MONITORING => self.set_monitoring(wparam.0 != 0),
            CHECK_FOREGROUND => self.foreground_changed(),
            FOLLOW => self.follow(wparam.0),
            WM_INPUT => {
                let input = raw_input(lparam);
                if let Some(input) = input.filter(|it| it.header.dwType == RIM_TYPEKEYBOARD.0) {
                    if released_caps_lock(&input) {
                        let on = unsafe { GetKeyState(VK_CAPITAL.0.into()) } & 1 != 0;
                        (self.handler)(ShellEvent::News(News::CapsLock { on }));
                    }
                    return None;
                }
                self.update_pointer();
                self.settle_pointer();
                if !self.inside.get() && input.is_some_and(|input| pressed_button(&input)) {
                    (self.handler)(ShellEvent::PressedOutside);
                }
            }
            CHECK_POINTER => self.update_pointer(),
            WM_TIMER => match wparam.0 {
                SCAN_TIMER => {
                    self.stop_timer(SCAN_TIMER);
                    self.scan_pending.set(false);
                    self.scan();
                }
                SCREEN_TIMER => {
                    self.stop_timer(SCREEN_TIMER);
                    (self.handler)(ShellEvent::ScreenChanged);
                }
                POINTER_TIMER => self.update_pointer(),
                SETTLE_TIMER => {
                    self.stop_timer(SETTLE_TIMER);
                    self.settle_pending.set(false);
                    self.update_pointer();
                }
                METRICS_TIMER => self.measure(),
                ATTENTION_TIMER => {
                    self.stop_timer(ATTENTION_TIMER);
                    if self.attention.borrow_mut().settle() {
                        self.schedule_scan();
                    }
                }
                FULLSCREEN_TIMER => {
                    self.stop_timer(FULLSCREEN_TIMER);
                    self.fullscreen_pending.set(false);
                    self.look_for_a_game();
                    self.watch_elevated_foreground();
                    self.follow_foreground();
                    self.check_fullscreen();
                }
                _ => {}
            },
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE => self.start_timer(SCREEN_TIMER, SCREEN_DELAY_MS),
            WM_POWERBROADCAST => match wparam.0 as u32 {
                PBT_POWERSETTINGCHANGE => {
                    // SAFETY: Windows passes this structure along with this event.
                    let setting = unsafe { (lparam.0 as *const POWERBROADCAST_SETTING).as_ref() };
                    if let Some(setting) = setting {
                        self.power_setting(setting);
                    }
                }
                PBT_APMRESUMEAUTOMATIC => (self.handler)(ShellEvent::Resumed),
                _ => {}
            },
            _ if message == self.shell_hook => self.shell_event(wparam.0 as u32, lparam.0 as i64),
            _ if message == self.taskbar_created => {
                log::info!("Windows Explorer restarted");
                self.start_timer(SCREEN_TIMER, SCREEN_DELAY_MS);
                self.schedule_scan();
            }
            _ => {}
        }
        None
    }

    /// Another program may have some of them, which then stay with it.
    fn set_numbers(&self, on: bool) {
        if self.numbers.replace(on) == on {
            return;
        }
        for digit in 1..=9 {
            let id = NUMBER_IDS + digit;
            unsafe {
                if on {
                    let key = u32::from(b'0') + digit as u32;
                    let modifiers = MOD_ALT | MOD_SHIFT | MOD_NOREPEAT;
                    if let Err(error) = RegisterHotKey(Some(self.window), id, modifiers, key) {
                        log::warn!("Alt+Shift+{digit} is not available: {error}");
                    }
                } else {
                    // Fails for those that were not available.
                    let _ = UnregisterHotKey(Some(self.window), id);
                }
            }
        }
    }

    fn power_setting(&self, setting: &POWERBROADCAST_SETTING) {
        if power::is_battery(&setting.PowerSetting) {
            if let Some(battery) = power::battery() {
                (self.handler)(ShellEvent::Battery(battery));
            }
        } else if setting.PowerSetting == GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS
            && setting.DataLength >= 4
        {
            let level = unsafe { setting.Data.as_ptr().cast::<u32>().read_unaligned() };
            let level = level.min(100) as u8;
            // The first one tells how things are, which is not news.
            let before = self.brightness.replace(Some(level));
            if before.is_some_and(|before| before != level) {
                (self.handler)(ShellEvent::News(News::Brightness { level }));
            }
        }
    }

    fn follow(&self, what: usize) {
        self.change_keyboard(|keyboard| keyboard.wanted = what & CAPS_LOCK != 0);
        let brightness = what & BRIGHTNESS != 0;
        if let Some(notice) = self.brightness_notice.take() {
            if brightness {
                self.brightness_notice.set(Some(notice));
            } else if let Err(error) = unsafe { UnregisterPowerSettingNotification(notice) } {
                log::warn!("Could not stop following the brightness: {error}");
            }
        } else if brightness {
            self.brightness.set(None);
            let notice = unsafe {
                RegisterPowerSettingNotification(
                    HANDLE(self.window.0),
                    &GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS,
                    DEVICE_NOTIFY_WINDOW_HANDLE,
                )
            };
            let notice =
                notice.inspect_err(|error| log::warn!("Could not follow the brightness: {error}"));
            self.brightness_notice.set(notice.ok());
        }
    }

    fn change_keyboard(&self, edit: impl FnOnce(&mut Keyboard)) {
        let mut keyboard = self.keyboard.get();
        edit(&mut keyboard);
        self.keyboard.set(keyboard);
        let on = keyboard.may_be_heard();
        if self.hears_keyboard.get() == on {
            return;
        }
        match listen(self.window, KEYBOARD, on) {
            Ok(()) => self.hears_keyboard.set(on),
            Err(error) => log::warn!("Could not change whether Caps Lock is followed: {error}"),
        }
    }

    /// Whether the active window may be a game, now that it is settled which one
    /// that is.
    fn look_for_a_game(&self) {
        let active = unsafe { GetForegroundWindow() };
        self.change_keyboard(|keyboard| {
            keyboard.settled = true;
            if active.is_invalid() {
                keyboard.game = None;
            } else if !is_ours(active) {
                // One with more rights does not say when it grows, and its keys
                // are kept from us anyway.
                let game = fullscreen::fills_its_monitor(active) || is_elevated(active);
                keyboard.game = Some(game);
            }
        });
    }

    /// The active window moved or grew. The keyboard is let go of at once.
    fn window_moved(&self, window: HWND) {
        if self.hears_keyboard.get()
            && window == unsafe { GetForegroundWindow() }
            && fullscreen::fills_its_monitor(window)
        {
            self.change_keyboard(|keyboard| keyboard.game = Some(true));
        }
        self.schedule_fullscreen_check();
    }

    fn unregister(&self, id: i32) {
        if let Err(error) = unsafe { UnregisterHotKey(Some(self.window), id) } {
            log::error!("Could not release shortcut {id}: {error}");
        }
    }

    /// `FlashWindowEx` in another program ends up here. A flash is announced
    /// each time the button should light up, and a redraw when it should not,
    /// but also when only the title changed.
    fn shell_event(&self, event: u32, window: i64) {
        let title = || title(hwnd(window));
        match event {
            HSHELL_FLASH => {
                let title = title();
                if self.attention.borrow_mut().flash(window, title) {
                    self.schedule_scan();
                }
            }
            HSHELL_REDRAW if self.attention.borrow().contains(window) => {
                let title = title();
                if self.attention.borrow_mut().redraw(window, title) {
                    self.start_timer(ATTENTION_TIMER, SETTLE_MS);
                }
            }
            _ => {}
        }
    }

    fn set_monitoring(&self, on: bool) {
        if on {
            self.sampler.replace(Some(Sampler::start()));
            self.start_timer(METRICS_TIMER, FIRST_METRICS_MS);
        } else {
            self.sampler.take();
            self.stop_timer(METRICS_TIMER);
        }
    }

    fn measure(&self) {
        self.start_timer(METRICS_TIMER, METRICS_INTERVAL_MS);
        let metrics = self.sampler.borrow_mut().as_mut().and_then(Sampler::sample);
        if let Some(metrics) = metrics {
            (self.handler)(ShellEvent::Metrics(metrics));
        }
    }

    fn start_timer(&self, id: usize, delay: u32) {
        unsafe { SetTimer(Some(self.window), id, delay, None) };
    }

    fn stop_timer(&self, id: usize) {
        unsafe {
            let _ = KillTimer(Some(self.window), id);
        }
    }

    /// The timer is not restarted by later events, so a constant stream of them
    /// cannot postpone the scan forever.
    fn schedule_scan(&self) {
        if !self.scan_pending.replace(true) {
            self.start_timer(SCAN_TIMER, SCAN_DELAY_MS);
        }
    }

    fn scan(&self) {
        let Ok(mut lister) = self.lister.try_borrow_mut() else {
            return self.schedule_scan(); // Re-entered; try again shortly.
        };
        let mut windows = lister.open_windows();
        drop(lister);
        self.attention.borrow_mut().mark(&mut windows);
        (self.handler)(ShellEvent::Windows(windows));
    }

    /// Raw input can arrive just before the pointer itself moves. After a jump,
    /// such as a touchpad tap, no further input follows to correct the answer,
    /// so the position is read once more.
    fn settle_pointer(&self) {
        if !self.settle_pending.replace(true) {
            self.start_timer(SETTLE_TIMER, SETTLE_DELAY_MS);
        }
    }

    fn update_pointer(&self) {
        let pointer = self.pointer_in_dock_window();
        let inside = pointer.is_some_and(|(x, y)| self.regions.contains(x, y));
        let near = pointer.is_some_and(|(x, y)| self.regions.is_near(x, y));
        let pressed = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(key.0 as i32) } < 0;
        let dragging = || pressed(VK_LBUTTON);
        // A program that ends while it drags something never says goodbye.
        if self.regions.is_receiving()
            && ![VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
                .into_iter()
                .any(pressed)
            && self.regions.set_receiving(false)
        {
            (self.handler)(ShellEvent::DragEnded);
        }
        // Selecting text down to the edge should not bring the dock up, nor
        // should dragging an icon away from the dock hide it.
        if near != self.near.get() && !dragging() {
            self.near.set(near);
            (self.handler)(ShellEvent::Near(near));
        }
        if inside == self.inside.get() {
            return;
        }
        // Dragging an icon may briefly leave the dock; let the drag finish. Files
        // from elsewhere may be on their way to a window behind the dock's.
        if !inside && dragging() && !self.regions.is_receiving() {
            return;
        }
        self.inside.set(inside);
        (self.handler)(if inside {
            ShellEvent::PointerEntered
        } else {
            ShellEvent::PointerLeft
        });
    }

    fn pointer_in_dock_window(&self) -> Option<(f32, f32)> {
        let dock = self.regions.window().map(hwnd)?;
        let mut pointer = POINT::default();
        let mut frame = RECT::default();
        let located = unsafe {
            IsWindowVisible(dock).as_bool()
                && GetCursorPos(&mut pointer).is_ok()
                && GetWindowRect(dock, &mut frame).is_ok()
        };
        located.then(|| {
            (
                (pointer.x - frame.left) as f32 + 0.5,
                (pointer.y - frame.top) as f32 + 0.5,
            )
        })
    }

    /// Windows announces a new active window before it answers with it, so the
    /// timer starts again and everything is looked up once that has settled.
    fn foreground_changed(&self) {
        // It may be a game, so the keyboard is left alone until that is known.
        self.change_keyboard(|keyboard| keyboard.settled = false);
        self.fullscreen_pending.set(true);
        self.start_timer(FULLSCREEN_TIMER, FULLSCREEN_DELAY_MS);
    }

    /// Location events also fire for every mouse movement, so they are only
    /// requested from the active application rather than the whole desktop.
    fn follow_foreground(&self) {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
        // Process 0 would mean every process, and the dock's own do not matter.
        if [0, unsafe { GetCurrentProcessId() }, self.followed.get()].contains(&pid) {
            return;
        }
        let event = EVENT_OBJECT_LOCATIONCHANGE;
        let hook = unsafe {
            SetWinEventHook(
                event,
                event,
                None,
                Some(on_event),
                pid,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        if hook.is_invalid() {
            log::warn!("Could not follow the active application");
            return;
        }
        self.followed.set(pid);
        let previous = self.location_hook.replace(hook);
        if !previous.is_invalid() {
            unsafe {
                let _ = UnhookWinEvent(previous);
            }
        }
    }

    fn schedule_fullscreen_check(&self) {
        if !self.fullscreen_pending.replace(true) {
            self.start_timer(FULLSCREEN_TIMER, FULLSCREEN_DELAY_MS);
        }
    }

    fn check_fullscreen(&self) {
        let dock = self.regions.window().map(hwnd);
        let Some(fullscreen) = dock.and_then(fullscreen::covers_monitor_of) else {
            return;
        };
        if self.fullscreen.replace(fullscreen) == fullscreen {
            return;
        }
        // The dock is about to hide, so leave a game's input alone.
        if let Err(error) = listen(self.window, MOUSE, !fullscreen) {
            log::warn!("Could not change mouse listening: {error}");
        }
        if fullscreen {
            self.follow(0);
        }
        (self.handler)(ShellEvent::Fullscreen(fullscreen));
        self.update_pointer();
    }

    /// Windows withholds raw input while an administrator's window is active.
    /// Only then is the pointer checked on a timer instead.
    fn watch_elevated_foreground(&self) {
        if is_elevated(unsafe { GetForegroundWindow() }) {
            self.start_timer(POINTER_TIMER, POINTER_INTERVAL_MS);
        } else {
            self.stop_timer(POINTER_TIMER);
        }
    }
}

fn raw_input(input: LPARAM) -> Option<RAWINPUT> {
    let mut raw = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    let copied = unsafe {
        GetRawInputData(
            HRAWINPUT(input.0 as *mut _),
            RID_INPUT,
            Some((&raw mut raw).cast()),
            &mut size,
            size_of::<RAWINPUTHEADER>() as u32,
        )
    };
    (copied != u32::MAX).then_some(raw)
}

/// Only of a mouse.
fn pressed_button(input: &RAWINPUT) -> bool {
    let pressed =
        RI_MOUSE_LEFT_BUTTON_DOWN | RI_MOUSE_RIGHT_BUTTON_DOWN | RI_MOUSE_MIDDLE_BUTTON_DOWN;
    let flags = unsafe { input.data.mouse.Anonymous.Anonymous.usButtonFlags };
    u32::from(flags) & pressed != 0
}

/// Only of a keyboard. Every other key is ignored right here. It switches when
/// it goes down, which repeats while it is held.
fn released_caps_lock(input: &RAWINPUT) -> bool {
    let key = unsafe { input.data.keyboard };
    key.VKey == VK_CAPITAL.0 && u32::from(key.Flags) & RI_KEY_BREAK != 0
}

/// A process we may identify but whose token we may not read runs above us.
fn is_elevated(window: HWND) -> bool {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut pid));
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut token = Default::default();
        let readable = OpenProcessToken(process, TOKEN_QUERY, &mut token).is_ok();
        if readable {
            let _ = CloseHandle(token);
        }
        let _ = CloseHandle(process);
        !readable
    }
}

#[cfg(test)]
mod shortcut_tests {
    use super::*;

    #[test]
    fn only_caps_lock_is_noticed_and_only_when_it_is_let_go() {
        let key = |key: VIRTUAL_KEY, flags: u32| {
            let mut input = RAWINPUT::default();
            input.header.dwType = RIM_TYPEKEYBOARD.0;
            input.data.keyboard.VKey = key.0;
            input.data.keyboard.Flags = flags as u16;
            released_caps_lock(&input)
        };
        assert!(key(VK_CAPITAL, RI_KEY_BREAK));
        assert!(!key(VK_CAPITAL, 0));
        assert!(!key(VIRTUAL_KEY(65), RI_KEY_BREAK));
    }

    #[test]
    fn the_keyboard_is_only_heard_once_it_is_known_that_no_game_runs() {
        let heard = |wanted, settled, game| {
            let keyboard = Keyboard {
                wanted,
                settled,
                game,
            };
            keyboard.may_be_heard()
        };
        assert!(heard(true, true, Some(false)));
        assert!(!heard(true, true, Some(true)));
        assert!(!heard(true, true, None));
        assert!(!heard(true, false, Some(false)));
        assert!(!heard(false, true, Some(false)));
        assert!(!Keyboard::default().may_be_heard());
    }

    #[test]
    #[ignore = "Windows integration: temporarily reserves Ctrl+Alt+Shift+F23 and F24"]
    fn windows_releases_the_candidate_when_saving_fails() {
        let window = start(Arc::default(), Box::new(|_| {})).unwrap();
        let watcher = Watcher {
            window: handle(window),
        };
        let old: Shortcut = "Ctrl+Alt+Shift+F23".parse().unwrap();
        let new: Shortcut = "Ctrl+Alt+Shift+F24".parse().unwrap();
        watcher
            .with_shortcut(Hotkey::Launcher, old, || Ok(()))
            .unwrap();
        let result = watcher.with_shortcut(Hotkey::Launcher, new, || {
            Err(std::io::Error::other("simulated save failure").into())
        });
        assert!(matches!(result, Err(Error::Io(_))));
        // Probe the OS directly. The old key is still taken, the new key is free.
        unsafe {
            let modifiers = HOT_KEY_MODIFIERS(old.modifiers) | MOD_NOREPEAT;
            assert!(RegisterHotKey(None, 3, modifiers, old.key).is_err());
            RegisterHotKey(None, 3, modifiers, new.key).unwrap();
            UnregisterHotKey(None, 3).unwrap();
            UnregisterHotKey(Some(window), 1).unwrap();
            windows::Win32::UI::WindowsAndMessaging::DestroyWindow(window).unwrap();
        }
    }

    #[test]
    #[ignore = "Windows integration: listens for Caps Lock and the brightness for a moment"]
    fn listens_to_the_keyboard_only_while_asked() {
        use windows::Win32::UI::{
            Input::GetRegisteredRawInputDevices,
            WindowsAndMessaging::{DestroyWindow, PeekMessageW, PM_REMOVE},
        };
        let listening = || {
            let mut devices = [RAWINPUTDEVICE::default(); 8];
            let mut count = devices.len() as u32;
            let size = size_of::<RAWINPUTDEVICE>() as u32;
            let found = unsafe {
                GetRegisteredRawInputDevices(Some(devices.as_mut_ptr()), &mut count, size)
            };
            let found = &devices[..found as usize];
            found.iter().any(|device| device.usUsage == KEYBOARD)
        };
        let window = start(Arc::default(), Box::new(|_| {})).unwrap();
        let follow = |what| unsafe { SendMessageW(window, FOLLOW, Some(WPARAM(what)), None) };
        assert!(!listening());
        follow(CAPS_LOCK | BRIGHTNESS);
        assert!(listening());
        for _ in 0..50 {
            thread::sleep(std::time::Duration::from_millis(10));
            let mut message = MSG::default();
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&message) };
            }
        }
        with_context(|context| println!("brightness: {:?}", context.brightness.get()));
        follow(0);
        assert!(!listening());
        with_context(|context| assert!(context.brightness_notice.take().is_none()));
        unsafe { DestroyWindow(window) }.unwrap();
    }

    #[test]
    #[ignore = "Windows integration: fails while a mouse button is held"]
    fn notices_that_a_drag_ended_without_a_word() {
        use std::{cell::RefCell, rc::Rc};
        let regions = Arc::<HitRegions>::default();
        let events = Rc::new(RefCell::new(Vec::new()));
        let heard = events.clone();
        let handler = Box::new(move |event| heard.borrow_mut().push(event));
        let window = start(regions.clone(), handler).unwrap();
        let ended = || {
            unsafe { SendMessageW(window, CHECK_POINTER, None, None) };
            let ended = |event: &ShellEvent| matches!(event, ShellEvent::DragEnded);
            events.borrow().iter().filter(|&event| ended(event)).count()
        };
        assert_eq!(ended(), 0);
        regions.set_receiving(true);
        assert_eq!(ended(), 1);
        assert!(!regions.is_receiving());
        assert_eq!(ended(), 1);
        unsafe { windows::Win32::UI::WindowsAndMessaging::DestroyWindow(window) }.unwrap();
    }

    #[test]
    fn each_shortcut_has_its_own_registrations() {
        let [launcher, clipboard, ..] = Hotkey::ALL.map(Shortcuts::new);
        let key = "Ctrl+K".parse().unwrap();
        assert!(launcher.reserve(key, |id| id == 1));
        assert!(clipboard.reserve(key, |id| id == 3));
        launcher.finish(true);
        clipboard.finish(true);
        assert!(launcher.is_active(1) && !launcher.is_active(3));
        assert!(clipboard.is_active(3) && !clipboard.is_active(1));
        assert!(clipboard.reserve("Alt+K".parse().unwrap(), |id| id == 4));
    }

    #[test]
    fn failed_save_releases_only_the_candidate() {
        let keys = Shortcuts::new(Hotkey::Launcher);
        let first = "Ctrl+K".parse().unwrap();
        let next = "Alt+Space".parse().unwrap();
        assert!(keys.reserve(first, |id| id == 1));
        assert_eq!(keys.finish(true), None);
        assert!(keys.reserve(next, |id| id == 2));
        assert_eq!(keys.active.get(), Some((1, first)));
        assert_eq!(keys.finish(false), Some(2));
        assert_eq!(keys.active.get(), Some((1, first)));
        assert!(!keys.reserve(next, |_| false));
        assert!(keys.reserve(next, |id| id == 2));
        assert_eq!(keys.finish(true), Some(1));
        assert_eq!(keys.active.get(), Some((2, next)));
    }

    #[test]
    fn failed_save_without_a_previous_binding_leaves_none() {
        let keys = Shortcuts::new(Hotkey::Launcher);
        assert!(keys.reserve("Ctrl+K".parse().unwrap(), |_| true));
        assert_eq!(keys.finish(false), Some(1));
        assert_eq!(keys.active.get(), None);
    }
}
