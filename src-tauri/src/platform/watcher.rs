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
        Foundation::{CloseHandle, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Security::TOKEN_QUERY,
        System::{
            LibraryLoader::GetModuleHandleW,
            Threading::{OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION},
        },
        UI::{
            Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK},
            Input::{
                GetRawInputData,
                KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON},
                RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER,
                RIDEV_INPUTSINK, RIDEV_REMOVE, RID_INPUT,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DispatchMessageW, GetAncestor, GetCursorPos,
                GetForegroundWindow, GetMessageW, GetWindowRect, GetWindowThreadProcessId,
                IsWindowVisible, KillTimer, PostMessageW, RegisterClassW, RegisterWindowMessageW,
                SetTimer, TranslateMessage, CHILDID_SELF, EVENT_OBJECT_CLOAKED,
                EVENT_OBJECT_CREATE, EVENT_OBJECT_HIDE, EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, GA_ROOT, MSG, OBJID_WINDOW,
                PBT_APMRESUMEAUTOMATIC, PBT_POWERSETTINGCHANGE, RI_MOUSE_LEFT_BUTTON_DOWN,
                RI_MOUSE_MIDDLE_BUTTON_DOWN, RI_MOUSE_RIGHT_BUTTON_DOWN, WINEVENT_OUTOFCONTEXT,
                WINEVENT_SKIPOWNPROCESS, WM_APP, WM_DISPLAYCHANGE, WM_INPUT, WM_POWERBROADCAST,
                WM_SETTINGCHANGE, WM_TIMER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
            },
        },
    },
};

use super::{
    com::ComGuard, enumerate::WindowLister, fullscreen, handle, hit_test::HitRegions, hwnd, power,
};
use crate::{applications::RunningWindow, island::Battery, utils::Result};

const SCAN_TIMER: usize = 1;
const SCREEN_TIMER: usize = 2;
const POINTER_TIMER: usize = 3;
const FULLSCREEN_TIMER: usize = 4;
const SETTLE_TIMER: usize = 5;

/// Long enough to merge the burst of events a new window causes, short enough
/// that the active indicator still feels immediate.
const SCAN_DELAY_MS: u32 = 40;
const SCREEN_DELAY_MS: u32 = 250;
const POINTER_INTERVAL_MS: u32 = 100;
const FULLSCREEN_DELAY_MS: u32 = 120;
const SETTLE_DELAY_MS: u32 = 10;

const CHECK_POINTER: u32 = WM_APP + 1;

pub enum ShellEvent {
    /// Open application windows, topmost first.
    Windows(Vec<RunningWindow>),
    /// Resolution, scaling, taskbar or theme may have changed.
    ScreenChanged,
    PointerEntered,
    PointerLeft,
    PressedOutside,
    /// A fullscreen application came to the front or left it.
    Fullscreen(bool),
    /// The battery level or the charger may have changed.
    Battery(Battery),
    /// The computer woke from sleep.
    Resumed,
}

type Handler = Box<dyn Fn(ShellEvent)>;

struct Context {
    window: HWND,
    taskbar_created: u32,
    regions: Arc<HitRegions>,
    handler: Handler,
    lister: RefCell<WindowLister>,
    scan_pending: Cell<bool>,
    inside: Cell<bool>,
    settle_pending: Cell<bool>,
    fullscreen: Cell<bool>,
    fullscreen_pending: Cell<bool>,
    /// Follows the active application's windows as they move and resize.
    location_hook: Cell<HWINEVENTHOOK>,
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
        let window = hwnd(self.window);
        if let Err(error) =
            unsafe { PostMessageW(Some(window), CHECK_POINTER, WPARAM(0), LPARAM(0)) }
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
        listen_to_mouse(window, true)?;
        CONTEXT.with(|context| {
            let _ = context.set(Context {
                window,
                taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
                regions,
                handler,
                lister: RefCell::default(),
                scan_pending: Cell::new(false),
                inside: Cell::new(false),
                settle_pending: Cell::new(false),
                fullscreen: Cell::new(false),
                fullscreen_pending: Cell::new(false),
                location_hook: Cell::default(),
            });
        });
        Ok(window)
    }
}

/// Asks for mouse movement even while another application is active.
fn listen_to_mouse(window: HWND, listen: bool) -> windows::core::Result<()> {
    let device = RAWINPUTDEVICE {
        usUsagePage: 1, // Generic desktop controls
        usUsage: 2,     // Mouse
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
    let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    let hooks = ranges.map(|(first, last)| {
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
            EVENT_OBJECT_LOCATIONCHANGE => return context.schedule_fullscreen_check(),
            EVENT_SYSTEM_FOREGROUND => context.foreground_changed(),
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
    with_context(|context| context.handle(message, wparam, lparam));
    // Raw input in particular must reach the default handler to be released.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

impl Context {
    /// May be re-entered while the shell is being queried, so it only touches
    /// cells and never holds a borrow across a call.
    fn handle(&self, message: u32, wparam: WPARAM, lparam: LPARAM) {
        match message {
            WM_INPUT => {
                self.update_pointer();
                self.settle_pointer();
                if !self.inside.get() && pressed_button(lparam) {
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
                FULLSCREEN_TIMER => {
                    self.stop_timer(FULLSCREEN_TIMER);
                    self.fullscreen_pending.set(false);
                    self.check_fullscreen();
                }
                _ => {}
            },
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE => self.start_timer(SCREEN_TIMER, SCREEN_DELAY_MS),
            WM_POWERBROADCAST => match wparam.0 as u32 {
                PBT_POWERSETTINGCHANGE => {
                    if let Some(battery) = power::battery() {
                        (self.handler)(ShellEvent::Battery(battery));
                    }
                }
                PBT_APMRESUMEAUTOMATIC => (self.handler)(ShellEvent::Resumed),
                _ => {}
            },
            _ if message == self.taskbar_created => {
                log::info!("Windows Explorer restarted");
                self.start_timer(SCREEN_TIMER, SCREEN_DELAY_MS);
                self.schedule_scan();
            }
            _ => {}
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
        let windows = lister.open_windows();
        drop(lister);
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
        let inside = self.pointer_is_inside();
        if inside == self.inside.get() {
            return;
        }
        // Dragging an icon may briefly leave the dock; let the drag finish.
        if !inside && unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0 {
            return;
        }
        self.inside.set(inside);
        (self.handler)(if inside {
            ShellEvent::PointerEntered
        } else {
            ShellEvent::PointerLeft
        });
    }

    fn pointer_is_inside(&self) -> bool {
        let Some(dock) = self.regions.window().map(hwnd) else {
            return false;
        };
        let mut pointer = POINT::default();
        let mut frame = RECT::default();
        let located = unsafe {
            IsWindowVisible(dock).as_bool()
                && GetCursorPos(&mut pointer).is_ok()
                && GetWindowRect(dock, &mut frame).is_ok()
        };
        located
            && self.regions.contains(
                (pointer.x - frame.left) as f32 + 0.5,
                (pointer.y - frame.top) as f32 + 0.5,
            )
    }

    fn foreground_changed(&self) {
        self.watch_elevated_foreground();
        self.follow_foreground();
        self.schedule_fullscreen_check();
    }

    /// Location events also fire for every mouse movement, so they are only
    /// requested from the active application rather than the whole desktop.
    fn follow_foreground(&self) {
        let mut pid = 0;
        let previous = unsafe {
            GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
            let event = EVENT_OBJECT_LOCATIONCHANGE;
            let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
            // Process 0 would mean every process.
            self.location_hook.replace(if pid == 0 {
                HWINEVENTHOOK::default()
            } else {
                SetWinEventHook(event, event, None, Some(on_event), pid, 0, flags)
            })
        };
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
        let Some(fullscreen) = fullscreen::foreground_is_fullscreen() else {
            return;
        };
        if self.fullscreen.replace(fullscreen) == fullscreen {
            return;
        }
        // The dock is about to hide, so leave a game's mouse input alone.
        if let Err(error) = listen_to_mouse(self.window, !fullscreen) {
            log::warn!("Could not change mouse listening: {error}");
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

fn pressed_button(input: LPARAM) -> bool {
    let mut raw = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    unsafe {
        let copied = GetRawInputData(
            HRAWINPUT(input.0 as *mut _),
            RID_INPUT,
            Some((&raw mut raw).cast()),
            &mut size,
            size_of::<RAWINPUTHEADER>() as u32,
        );
        let pressed =
            RI_MOUSE_LEFT_BUTTON_DOWN | RI_MOUSE_RIGHT_BUTTON_DOWN | RI_MOUSE_MIDDLE_BUTTON_DOWN;
        copied != u32::MAX
            && u32::from(raw.data.mouse.Anonymous.Anonymous.usButtonFlags) & pressed != 0
    }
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
