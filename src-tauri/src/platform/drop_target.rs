//! Takes files that are dragged onto the dock from other programs.
//!
//! Tauri has a drop target too, but it does not say what became of a drop. The
//! program the files come from could then take them for moved and delete them.
//! This one always answers that they were copied, and only reads their names.

use std::{
    cell::Cell,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
};

use windows::{
    core::{implement, Ref, BOOL},
    Win32::{
        Foundation::{HWND, LPARAM, POINT, POINTL, S_OK},
        Globalization::{CompareStringOrdinal, CSTR_EQUAL},
        Graphics::Gdi::ScreenToClient,
        System::{
            Com::{IDataObject, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL},
            Ole::{
                IDropTarget, IDropTarget_Impl, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
                CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE,
                DROPEFFECT_NONE,
            },
            SystemServices::MODIFIERKEYS_FLAGS,
        },
        UI::{
            Shell::{
                IShellItemArray, SHCreateShellItemArrayFromDataObject, HDROP, SIGDN_FILESYSPATH,
            },
            WindowsAndMessaging::EnumChildWindows,
        },
    },
};

use super::{clipboard::files, com::take_string, hwnd};
use crate::utils::{Error, Result};

pub enum Dragged {
    /// In physical pixels within the window. The answer says whether files are
    /// welcome there. Anything else, such as a text, never is.
    Over { x: f32, y: f32, files: bool },
    /// It went elsewhere, or the user gave up.
    Left,
    Dropped {
        files: Vec<PathBuf>,
        /// Where, as above.
        x: f32,
        y: f32,
        /// The other program would let go of them.
        movable: bool,
    },
}

type Handler = Box<dyn Fn(Dragged) -> bool>;

#[implement(IDropTarget)]
struct Target {
    window: HWND,
    handler: Handler,
    /// What is being dragged are files.
    files: Cell<bool>,
    /// The last answer, which the drop repeats.
    effect: Cell<DROPEFFECT>,
}

/// Watches over the whole window from now on, instead of what did before. For the
/// thread that owns the window, once its web page exists. `handler` must be quick:
/// the other program waits for it.
pub fn register(window: i64, handler: impl Fn(Dragged) -> bool + 'static) -> Result<()> {
    unsafe extern "system" fn collect(child: HWND, list: LPARAM) -> BOOL {
        // SAFETY: the list outlives the enumeration, which happens in between.
        unsafe { &mut *(list.0 as *mut Vec<HWND>) }.push(child);
        true.into()
    }
    let window = hwnd(window);
    let mut windows = vec![window];
    let target: IDropTarget = Target {
        window,
        handler: Box::new(handler),
        files: Cell::new(false),
        effect: Cell::new(DROPEFFECT_NONE),
    }
    .into();
    unsafe {
        let list = LPARAM(&raw mut windows as isize);
        let _ = EnumChildWindows(Some(window), Some(collect), list);
        // The web page's own windows lie on top of it, some in other processes.
        // One that refuses is no loss, because Windows then asks its parent.
        let registered = windows.iter().filter(|&&window| {
            let _ = RevokeDragDrop(window);
            RegisterDragDrop(window, &target).is_ok()
        });
        if registered.count() == 0 {
            return Err(Error::Refused);
        }
    }
    Ok(())
}

/// Never "move", after which the other program would delete the files.
fn answer(allowed: DROPEFFECT, welcome: bool) -> DROPEFFECT {
    [DROPEFFECT_COPY, DROPEFFECT_LINK]
        .into_iter()
        .find(|&effect| welcome && allowed.contains(effect))
        .unwrap_or(DROPEFFECT_NONE)
}

impl Target {
    fn within(&self, point: &POINTL) -> (f32, f32) {
        let mut at = POINT {
            x: point.x,
            y: point.y,
        };
        let _ = unsafe { ScreenToClient(self.window, &mut at) };
        (at.x as f32 + 0.5, at.y as f32 + 0.5)
    }

    fn over(&self, point: &POINTL, effect: *mut DROPEFFECT) {
        let files = self.files.get();
        let (x, y) = self.within(point);
        let welcome = (self.handler)(Dragged::Over { x, y, files });
        let answered = answer(unsafe { *effect }, files && welcome);
        self.effect.set(answered);
        unsafe { *effect = answered };
    }
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        data: Ref<IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        self.files.set(data.as_ref().is_some_and(has_files));
        self.over(point, effect);
        Ok(())
    }

    fn DragOver(
        &self,
        _keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        self.over(point, effect);
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        (self.handler)(Dragged::Left);
        Ok(())
    }

    fn Drop(
        &self,
        data: Ref<IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let movable = unsafe { *effect }.contains(DROPEFFECT_MOVE);
        let answered = self.effect.replace(DROPEFFECT_NONE);
        // Said before anything can go wrong.
        unsafe { *effect = answered };
        let wanted = answered != DROPEFFECT_NONE;
        let files = data.as_ref().filter(|_| wanted).map(paths);
        let (x, y) = self.within(point);
        (self.handler)(files.map_or(Dragged::Left, |files| Dragged::Dropped {
            files,
            x,
            y,
            movable,
        }));
        Ok(())
    }
}

const FILES: FORMATETC = FORMATETC {
    cfFormat: CF_HDROP.0,
    ptd: std::ptr::null_mut(),
    dwAspect: DVASPECT_CONTENT.0,
    lindex: -1,
    tymed: TYMED_HGLOBAL.0 as u32,
};

/// Asks only whether there are any: some programs unpack them to answer more.
fn has_files(data: &IDataObject) -> bool {
    let answer = unsafe { data.QueryGetData(&FILES) };
    answer == S_OK
}

fn paths(data: &IDataObject) -> Vec<PathBuf> {
    unsafe {
        match data.GetData(&FILES) {
            Ok(mut medium) => {
                let paths = files(HDROP(medium.u.hGlobal.0));
                ReleaseStgMedium(&mut medium);
                paths
            }
            // File Explorer cannot put very long paths into this format.
            Err(_) => long_paths(data).unwrap_or_else(|error| {
                log::warn!("Could not read what was dropped: {error}");
                Vec::new()
            }),
        }
    }
}

unsafe fn long_paths(data: &IDataObject) -> windows::core::Result<Vec<PathBuf>> {
    let items: IShellItemArray = SHCreateShellItemArrayFromDataObject(data)?;
    let path = |index| {
        let name = items.GetItemAt(index)?.GetDisplayName(SIGDN_FILESYSPATH)?;
        Ok::<_, windows::core::Error>(take_string(name))
    };
    let found = (0..items.GetCount()?).filter_map(|index| path(index).ok().flatten());
    Ok(found.map(PathBuf::from).collect())
}

/// Capitals and small letters are the same to Windows, but not everything that
/// looks alike is.
pub fn same_path(a: &Path, b: &Path) -> bool {
    let [a, b] = [a, b].map(|path| path.as_os_str().encode_wide().collect::<Vec<_>>());
    unsafe { CompareStringOrdinal(&a, &b, true) == CSTR_EQUAL }
}

#[cfg(test)]
mod tests {
    use std::{
        cell::RefCell,
        fs,
        mem::size_of,
        os::windows::io::AsRawHandle,
        path::Path,
        rc::Rc,
        sync::{
            atomic::{AtomicBool, Ordering},
            Arc,
        },
        thread,
        time::{Duration, Instant},
    };

    use tauri::{WebviewUrl, WebviewWindowBuilder};
    use windows::{
        core::{w, HRESULT, HSTRING, PWSTR},
        Win32::{
            Foundation::{
                CloseHandle, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, GENERIC_ALL, HANDLE,
                WPARAM,
            },
            System::{
                Ole::{DoDragDrop, IDropSource, IDropSource_Impl, OleInitialize},
                StationsAndDesktops::{
                    CreateDesktopW, GetThreadDesktop, GetUserObjectInformationW,
                    DESKTOP_CONTROL_FLAGS, UOI_NAME,
                },
                SystemServices::SS_NOTIFY,
                Threading::{
                    CreateProcessW, GetCurrentThreadId, GetExitCodeProcess, TerminateProcess,
                    WaitForSingleObject, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION,
                    STARTF_USESTDHANDLES, STARTUPINFOW,
                },
            },
            UI::{
                Shell::{
                    BHID_DataObject, IShellItem, SHCreateDataObject, SHCreateItemFromParsingName,
                },
                WindowsAndMessaging::{
                    CreateWindowExW, DispatchMessageW, GetGUIThreadInfo, PeekMessageW,
                    PostMessageW, GUITHREADINFO, MSG, PM_REMOVE, WINDOW_EX_STYLE, WINDOW_STYLE,
                    WM_MOUSEMOVE, WS_POPUP, WS_VISIBLE,
                },
            },
        },
    };

    use super::*;
    use crate::platform::{
        handle,
        webview::{on_failure, BROWSER_ARGUMENTS},
    };

    const EVERYTHING: DROPEFFECT = DROPEFFECT(7);

    #[test]
    fn never_claims_to_have_moved_anything() {
        assert_eq!(
            EVERYTHING,
            DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK
        );
        assert_eq!(answer(EVERYTHING, true), DROPEFFECT_COPY);
        assert_eq!(
            answer(DROPEFFECT_MOVE | DROPEFFECT_LINK, true),
            DROPEFFECT_LINK
        );
        assert_eq!(answer(DROPEFFECT_MOVE, true), DROPEFFECT_NONE);
        assert_eq!(answer(EVERYTHING, false), DROPEFFECT_NONE);
    }

    /// Lets go after it has been over the target a few times.
    #[implement(IDropSource)]
    struct Source(Cell<u32>);

    impl IDropSource_Impl for Source_Impl {
        fn QueryContinueDrag(&self, _escape: BOOL, _keys: MODIFIERKEYS_FLAGS) -> HRESULT {
            self.0.set(self.0.get() + 1);
            if self.0.get() > 3 {
                DRAGDROP_S_DROP
            } else {
                S_OK
            }
        }

        fn GiveFeedback(&self, _effect: DROPEFFECT) -> HRESULT {
            DRAGDROP_S_USEDEFAULTCURSORS
        }
    }

    fn data_of(path: &Path) -> IDataObject {
        unsafe {
            let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None).unwrap();
            item.BindToHandler(None, &BHID_DataObject).unwrap()
        }
    }

    /// Drags a file as File Explorer would and returns what it is told became of
    /// it. Without a mouse it is always at the top left of the hidden desktop.
    fn drag(path: &Path) -> DROPEFFECT {
        drag_data(&data_of(path))
    }

    fn drag_data(data: &IDataObject) -> DROPEFFECT {
        let mut effect = DROPEFFECT_NONE;
        let dragging = Arc::new(AtomicBool::new(true));
        unsafe {
            // Windows goes on with a drag only when it hears of the mouse.
            let (thread, going_on) = (GetCurrentThreadId(), dragging.clone());
            let nudge = thread::spawn(move || {
                while going_on.load(Ordering::Relaxed) {
                    let mut info = GUITHREADINFO {
                        cbSize: size_of::<GUITHREADINFO>() as u32,
                        ..Default::default()
                    };
                    let _ = GetGUIThreadInfo(thread, &mut info);
                    if !info.hwndCapture.is_invalid() {
                        let (window, at) = (Some(info.hwndCapture), LPARAM(0));
                        let _ = PostMessageW(window, WM_MOUSEMOVE, WPARAM(1), at);
                    }
                    thread::sleep(Duration::from_millis(20));
                }
            });
            let source: IDropSource = Source(Cell::new(0)).into();
            let result = DoDragDrop(data, &source, EVERYTHING, &mut effect);
            assert_eq!(result, DRAGDROP_S_DROP);
            dragging.store(false, Ordering::Relaxed);
            nudge.join().unwrap();
        }
        effect
    }

    /// What the target was told.
    #[derive(Default)]
    struct Told {
        over: Cell<u32>,
        /// Things that are not files.
        other: Cell<u32>,
        left: Cell<u32>,
        dropped: RefCell<Vec<PathBuf>>,
    }

    fn listen(window: i64, welcome: bool) -> Rc<Told> {
        let told = Rc::new(Told::default());
        let heard = told.clone();
        register(window, move |dragged| {
            match dragged {
                Dragged::Over { files: true, .. } => told.over.set(told.over.get() + 1),
                Dragged::Over { .. } => told.other.set(told.other.get() + 1),
                Dragged::Left => told.left.set(told.left.get() + 1),
                Dragged::Dropped { files, .. } => told.dropped.borrow_mut().extend(files),
            }
            welcome
        })
        .unwrap();
        heard
    }

    const DESKTOP: &str = "FluxDockTest";
    const DONE: u32 = 42;

    fn is_on_another_desktop() -> bool {
        let mut name = [0u16; 64];
        let size = size_of_val(&name) as u32;
        unsafe {
            let desktop = GetThreadDesktop(GetCurrentThreadId()).unwrap();
            let answer = Some(name.as_mut_ptr().cast());
            GetUserObjectInformationW(HANDLE(desktop.0), UOI_NAME, answer, size, None).unwrap();
            String::from_utf16_lossy(&name).starts_with(DESKTOP)
        }
    }

    /// Runs the test again in a process on a desktop that nobody sees and where
    /// no other program is, so that the files cannot end up anywhere else.
    fn on_another_desktop(test: impl FnOnce()) {
        if is_on_another_desktop() {
            test();
            std::process::exit(DONE as i32);
        }
        let name = thread::current().name().unwrap().to_owned();
        let program = std::env::current_exe().unwrap();
        let line = format!(
            "\"{}\" {name} --exact --ignored --nocapture",
            program.display()
        );
        // Not the same twice, because the last one takes a moment to disappear.
        let (process, thread) = (std::process::id(), unsafe { GetCurrentThreadId() });
        let desktop = HSTRING::from(format!("{DESKTOP} {process} {thread}"));
        unsafe {
            let access = GENERIC_ALL.0;
            let flags = DESKTOP_CONTROL_FLAGS::default();
            let _desktop = CreateDesktopW(&desktop, None, None, flags, access, None).unwrap();
            let startup = STARTUPINFOW {
                cb: size_of::<STARTUPINFOW>() as u32,
                lpDesktop: PWSTR(desktop.as_ptr().cast_mut()),
                dwFlags: STARTF_USESTDHANDLES,
                hStdOutput: HANDLE(std::io::stdout().as_raw_handle()),
                hStdError: HANDLE(std::io::stderr().as_raw_handle()),
                ..Default::default()
            };
            let mut process = PROCESS_INFORMATION::default();
            CreateProcessW(
                None,
                Some(PWSTR(HSTRING::from(line).as_ptr().cast_mut())),
                None,
                None,
                true,
                PROCESS_CREATION_FLAGS::default(),
                None,
                None,
                &startup,
                &mut process,
            )
            .unwrap();
            let mut code = 0;
            WaitForSingleObject(process.hProcess, 40_000);
            let _ = GetExitCodeProcess(process.hProcess, &mut code);
            let _ = TerminateProcess(process.hProcess, 1);
            let _ = CloseHandle(process.hThread);
            let _ = CloseHandle(process.hProcess);
            // The browser needs a moment to let go of its files.
            let data = page_data(process.dwProcessId);
            for _ in 0..150 {
                if !data.exists() || fs::remove_dir_all(&data).is_ok() {
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
            assert_eq!(code, DONE, "it failed there, or took too long");
        }
    }

    fn page_data(process: u32) -> PathBuf {
        std::env::temp_dir().join(format!("fluxdock-page-{process}"))
    }

    fn sample() -> PathBuf {
        let (process, thread) = (std::process::id(), unsafe { GetCurrentThreadId() });
        let path = std::env::temp_dir().join(format!("fluxdock-drag-{process}-{thread}.txt"));
        fs::write(&path, "sample").unwrap();
        path
    }

    /// Whatever keys and buttons are held, and whatever the other program allows.
    #[test]
    fn never_moves_whatever_is_held() {
        let _com = crate::platform::com::ComGuard::new();
        let path = sample();
        let data = data_of(&path);
        let dropped = Rc::new(Cell::new(0));
        let count = dropped.clone();
        let target: IDropTarget = Target {
            window: HWND::default(),
            handler: Box::new(move |dragged| {
                if let Dragged::Dropped { files: paths, .. } = dragged {
                    count.set(count.get() + paths.len());
                }
                true
            }),
            files: Cell::new(false),
            effect: Cell::new(DROPEFFECT_NONE),
        }
        .into();
        let at = POINTL::default();
        let mut accepted = 0;
        // Both buttons, Shift, Ctrl, the middle button and Alt.
        for keys in (0..64).map(MODIFIERKEYS_FLAGS) {
            for allowed in (0..8).map(DROPEFFECT) {
                let expected = answer(allowed, true);
                let [mut enter, mut over, mut drop] = [allowed; 3];
                unsafe {
                    target.DragEnter(&data, keys, at, &mut enter).unwrap();
                    target.DragOver(keys, at, &mut over).unwrap();
                    target.Drop(&data, keys, at, &mut drop).unwrap();
                }
                assert_eq!([enter, over, drop], [expected; 3]);
                assert!(!drop.contains(DROPEFFECT_MOVE));
                accepted += usize::from(expected != DROPEFFECT_NONE);
            }
        }
        assert_eq!(dropped.get(), accepted);
        // Without a drag before it, nothing is welcome.
        let mut effect = EVERYTHING;
        unsafe { target.Drop(&data, MODIFIERKEYS_FLAGS(0), at, &mut effect) }.unwrap();
        assert_eq!((effect, dropped.get()), (DROPEFFECT_NONE, accepted));
        assert_eq!(fs::read(&path).unwrap(), b"sample");
        fs::remove_file(path).unwrap();
    }

    #[test]
    #[ignore = "Windows integration: drags a file on a hidden desktop"]
    fn dropped_files_are_named_and_stay_where_they_are() {
        on_another_desktop(|| unsafe {
            OleInitialize(None).unwrap();
            // Without the last style, the mouse goes through this kind of window.
            let style = WS_POPUP | WS_VISIBLE | WINDOW_STYLE(SS_NOTIFY.0);
            let kind = WINDOW_EX_STYLE::default();
            let class = w!("STATIC");
            let window = CreateWindowExW(
                kind, class, None, style, 0, 0, 500, 500, None, None, None, None,
            )
            .unwrap();
            let path = sample();
            let told = listen(handle(window), true);
            assert_eq!(drag(&path), DROPEFFECT_COPY);
            assert!(told.over.get() > 0);
            assert_eq!(*told.dropped.borrow(), std::slice::from_ref(&path));

            let told = listen(handle(window), false);
            assert_eq!(drag(&path), DROPEFFECT_NONE);
            assert!(told.over.get() > 0 && told.dropped.borrow().is_empty());
            assert!(told.left.get() > 0);

            // Anything else is announced too, so that the dock can make way.
            let told = listen(handle(window), true);
            let other: IDataObject = SHCreateDataObject(None, None, None).unwrap();
            assert_eq!(drag_data(&other), DROPEFFECT_NONE);
            assert!(told.other.get() > 0 && told.left.get() > 0);
            assert!(told.over.get() == 0 && told.dropped.borrow().is_empty());
            assert!(path.exists());
            fs::remove_file(path).unwrap();
        });
    }

    /// A window like the dock's, which is shown only after this was set up.
    #[test]
    #[ignore = "Windows integration: drags a file onto a web page on a hidden desktop"]
    fn stands_in_for_the_web_page() {
        on_another_desktop(|| {
            let wait = || unsafe {
                let started = Instant::now();
                let mut message = MSG::default();
                while started.elapsed() < Duration::from_millis(1500) {
                    while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                        DispatchMessageW(&message);
                    }
                    thread::sleep(Duration::from_millis(5));
                }
            };
            let app = tauri::Builder::default()
                .any_thread()
                .build(tauri::generate_context!())
                .unwrap();
            let page = WebviewUrl::External("about:blank".parse().unwrap());
            let window = WebviewWindowBuilder::new(&app, "test", page)
                .data_directory(page_data(std::process::id()))
                .additional_browser_args(BROWSER_ARGUMENTS)
                .transparent(true)
                .decorations(false)
                .resizable(false)
                .position(0.0, 0.0)
                .inner_size(500.0, 500.0)
                .visible(false)
                .build()
                .unwrap();
            let told = listen(handle(window.hwnd().unwrap()), true);
            window.show().unwrap();
            wait();
            let path = sample();
            assert_eq!(drag(&path), DROPEFFECT_COPY);
            assert_eq!(told.dropped.take(), std::slice::from_ref(&path));

            // What the dock lets the mouse through, it lets files through too.
            window.set_ignore_cursor_events(true).unwrap();
            wait();
            assert_eq!(drag(&path), DROPEFFECT_NONE);
            assert!(told.dropped.take().is_empty());

            // Still there with the next page.
            window.set_ignore_cursor_events(false).unwrap();
            window.reload().unwrap();
            wait();
            assert_eq!(drag(&path), DROPEFFECT_COPY);
            assert_eq!(told.dropped.take(), std::slice::from_ref(&path));

            // And with the one after a crash.
            let crashed = Arc::new(AtomicBool::new(false));
            let failed = crashed.clone();
            window
                .with_webview(move |webview| {
                    let report = move |_| failed.store(true, Ordering::Relaxed);
                    on_failure(&webview, report).unwrap();
                    let page = unsafe { webview.controller().CoreWebView2() }.unwrap();
                    unsafe { page.Navigate(w!("edge://crash")) }.unwrap();
                })
                .unwrap();
            wait();
            assert!(crashed.load(Ordering::Relaxed));
            window.reload().unwrap();
            wait();
            assert_eq!(drag(&path), DROPEFFECT_COPY);
            assert_eq!(told.dropped.take(), std::slice::from_ref(&path));
            assert!(path.exists());
            fs::remove_file(path).unwrap();
        });
    }
}
