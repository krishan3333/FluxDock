use std::{
    cell::{Cell, RefCell},
    env,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

use super::{DockState, Visibility};
use crate::{
    calendar, events, notifications,
    platform::{
        actions,
        backdrop::Backdrop,
        drag_source,
        hit_test::Region,
        notice, screen, theme,
        thumbnails::{Preview, Previews},
        watcher::Watcher,
        webview::{self, Failure},
    },
    shelf,
    utils::Result,
};

const LABEL: &str = "dock";

/// Leaves room above the capsules for menus, previews and the launcher. The
/// rest of the window is transparent and passes clicks through.
const CANVAS_HEIGHT: f64 = 720.0;

/// Failing twice within this time means that starting over does not help.
const FAILURE_WINDOW: Duration = Duration::from_secs(60);
/// Tells the next process that it replaces one that failed.
const RECOVERING: &str = "FLUXDOCK_RECOVERING";

thread_local! {
    /// Lives on the main thread, like the windows it belongs to.
    static BACKDROP: RefCell<Option<Backdrop>> = const { RefCell::new(None) };
    static PREVIEWS: RefCell<Previews> = RefCell::default();
    static LAST_FAILURE: Cell<Option<Instant>> = const { Cell::new(None) };
}

fn with_backdrop(action: impl FnOnce(&mut Backdrop) -> Result<()>) {
    BACKDROP.with_borrow_mut(|backdrop| {
        if let Some(Err(error)) = backdrop.as_mut().map(action) {
            log::warn!("Could not update the backdrop: {error}");
        }
    });
}

/// Creates the dock, hidden until the UI has drawn itself. Main thread only.
pub fn create(app: &AppHandle) -> Result<()> {
    let state = app.state::<DockState>();
    let backdrop = Backdrop::new()
        .inspect_err(|error| log::warn!("Native blur is unavailable: {error}"))
        .ok();

    let mut builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("FluxDock")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .always_on_top(state.preferences().always_on_top)
        .additional_browser_args(webview::BROWSER_ARGUMENTS)
        .visible(false);
    if let Some(backdrop) = &backdrop {
        builder = builder.owner_raw(backdrop.window());
    }
    let window = builder.build()?;
    window.set_ignore_cursor_events(true)?;
    state.regions.set_window(window.hwnd()?.0 as isize as i64);

    BACKDROP.set(backdrop);
    state
        .native_backdrop
        .store(blur_is_possible(&state), Ordering::Relaxed);
    place(app, &window)?;

    let handle = app.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::CloseRequested { api, .. } => api.prevent_close(),
        WindowEvent::ScaleFactorChanged { .. } => refresh_screen(&handle),
        _ => {}
    });

    if env::var_os(RECOVERING).is_some() {
        env::remove_var(RECOVERING);
        LAST_FAILURE.set(Some(Instant::now()));
    }
    let handle = app.clone();
    let dock = window.hwnd()?.0 as isize as i64;
    window.with_webview(move |webview| {
        // Now that the page's own windows exist, which would take them otherwise.
        if let Err(error) = shelf::accept_files(&handle, dock) {
            log::error!("Files cannot be dropped on the dock: {error}");
        }
        let report = move |failure| recover(&handle, failure);
        if let Err(error) = webview::on_failure(&webview, report) {
            log::warn!("Crashes of the page will go unnoticed: {error}");
        }
    })?;
    Ok(())
}

/// The taskbar is hidden while the dock shows, so a dock that stays blank would
/// leave the user with neither.
fn recover(app: &AppHandle, failure: Failure) {
    let again = LAST_FAILURE
        .replace(Some(Instant::now()))
        .is_some_and(|last| last.elapsed() < FAILURE_WINDOW);
    if again {
        log::error!("It keeps failing, so FluxDock stops");
        crate::taskbar::set_active(false);
        notice::show(
            "FluxDock has stopped because its window keeps crashing. \
             The Windows taskbar is back.",
        );
        app.exit(1);
        return;
    }
    match failure {
        Failure::Page => {
            log::info!("Loading the dock again");
            show_previews(app, Vec::new());
            release_focus(app, false);
            on_main(app, |_, window| {
                if let Err(error) = window.reload() {
                    log::error!("Could not load the dock again: {error}");
                }
            });
        }
        Failure::Browser => {
            log::info!("Restarting");
            env::set_var(RECOVERING, "1");
            app.request_restart();
        }
    }
}

fn dock_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(LABEL)
}

/// Runs on the main thread, where the windows live.
fn on_main(app: &AppHandle, action: impl FnOnce(&AppHandle, &WebviewWindow) + Send + 'static) {
    let handle = app.clone();
    let result = app.run_on_main_thread(move || {
        if let Some(window) = dock_window(&handle) {
            action(&handle, &window);
        }
    });
    if let Err(error) = result {
        log::warn!("The main thread is not responding: {error}");
    }
}

/// Gives the window to something that has to run on its thread.
pub fn with_handle(app: &AppHandle, action: impl FnOnce(i64) + Send + 'static) {
    on_main(app, |_, window| {
        if let Ok(window) = window.hwnd() {
            action(window.0 as isize as i64);
        }
    });
}

/// Fills the bottom of the chosen display.
fn place(app: &AppHandle, window: &WebviewWindow) -> Result<()> {
    let displays = screen::displays();
    let preferred = app.state::<DockState>().preferences().display;
    let Some(display) = screen::choose(&displays, preferred.as_deref()) else {
        return Ok(()); // Every display is off; Windows will tell when one is back.
    };
    let area = display.area;
    let height = ((CANVAS_HEIGHT * area.scale).round() as i32).min(area.height);
    let y = area.y + area.height - height;
    window.set_position(PhysicalPosition::new(area.x, y))?;
    window.set_size(PhysicalSize::new(area.width, height))?;
    with_backdrop(|backdrop| backdrop.place(area.x, y, area.width, height));
    Ok(())
}

/// Reacts to a new resolution, scale, taskbar size or transparency setting.
pub fn refresh_screen(app: &AppHandle) {
    on_main(app, |app, window| {
        if let Err(error) = place(app, window) {
            log::error!("Could not position the dock: {error}");
        }
        if let Some(watcher) = app.try_state::<Watcher>() {
            watcher.check_foreground();
        }
        events::displays(app);
        update_backdrop(app);
        // Explorer puts itself above other topmost windows when it restarts.
        apply_always_on_top(window, app.state::<DockState>().preferences().always_on_top);
    });
}

/// Main thread only.
fn blur_is_possible(state: &DockState) -> bool {
    BACKDROP.with_borrow(Option::is_some)
        && theme::has_transparency()
        && state.preferences().uses_blur()
}

fn update_backdrop(app: &AppHandle) {
    let state = app.state::<DockState>();
    let available = blur_is_possible(&state);
    if state.native_backdrop.swap(available, Ordering::Relaxed) != available {
        show_backdrop(state.is_visible() && available);
        events::backdrop(app, available);
    }
}

/// Reacts to blur being switched on or off in the settings.
pub fn refresh_backdrop(app: &AppHandle) {
    on_main(app, |app, _| update_backdrop(app));
}

fn show_backdrop(visible: bool) {
    with_backdrop(|backdrop| {
        backdrop.set_visible(visible);
        Ok(())
    });
}

pub fn set_regions(app: &AppHandle, regions: Vec<Region>, near: Option<Region>) {
    app.state::<DockState>().regions.set(regions.clone(), near);
    on_main(app, move |_, _| {
        with_backdrop(|backdrop| backdrop.update(&regions))
    });
}

pub fn change_visibility(app: &AppHandle, edit: impl FnOnce(&mut Visibility) + Send + 'static) {
    on_main(app, move |app, window| {
        let visible = app.state::<DockState>().change_visibility(edit);
        notifications::refresh(app);
        crate::news::refresh(app);
        if window.is_visible().is_ok_and(|current| current == visible) {
            return;
        }
        show_backdrop(visible && app.state::<DockState>().has_native_backdrop());
        let result = if visible {
            window.show()
        } else {
            show_previews(app, Vec::new());
            window.hide()
        };
        match result {
            // Not by asking the window: it is shown and hidden with a delay.
            Ok(()) => crate::taskbar::set_active(visible),
            Err(error) => log::error!("Could not show or hide the dock: {error}"),
        }
        events::visibility(app, visible);
        if visible {
            calendar::recheck(app); // What had to wait can be told now.
        }
    });
}

pub fn set_click_through(app: &AppHandle, click_through: bool) {
    // While files are dragged out of the dock, the window library puts off what
    // follows here until they are dropped, and by then they have to have reached
    // whatever is behind. It is still told, so that it knows how things are.
    // No test can drag, so try this by hand after a change: from the shelf to a
    // window behind an empty part of the dock, and back onto the dock.
    if drag_source::current().is_some() {
        if let Some(window) = app.state::<DockState>().regions.window() {
            drag_source::let_through(window, click_through);
        }
    }
    if let Some(window) = dock_window(app) {
        if let Err(error) = window.set_ignore_cursor_events(click_through) {
            log::warn!("Could not change mouse handling: {error}");
        }
    }
}

pub fn set_always_on_top(app: &AppHandle, on_top: bool) {
    on_main(app, move |_, window| apply_always_on_top(window, on_top));
}

fn apply_always_on_top(window: &WebviewWindow, on_top: bool) {
    if let Err(error) = window.set_always_on_top(on_top) {
        log::warn!("Could not change always on top: {error}");
    }
}

/// Shows live previews of exactly these windows.
pub fn show_previews(app: &AppHandle, previews: Vec<Preview>) {
    on_main(app, move |app, _| {
        let Some(dock) = app.state::<DockState>().regions.window() else {
            return;
        };
        let shown = PREVIEWS.with_borrow_mut(|current| current.show(dock, &previews));
        if let Err(error) = shown {
            log::warn!("Could not show a preview: {error}");
        }
    });
}

/// Gives the keyboard to the dock, which otherwise never takes it.
pub fn take_focus(app: &AppHandle) {
    on_main(app, |app, window| {
        let state = app.state::<DockState>();
        let Some(dock) = state.regions.window() else {
            return;
        };
        if let Some(previous) = actions::foreground() {
            state.return_to.store(previous, Ordering::Relaxed);
        }
        state.focused.store(true, Ordering::Relaxed);
        let result = window
            .set_focusable(true)
            .map_err(Into::into)
            .and_then(|()| actions::focus(dock))
            .and_then(|()| Ok(window.set_focus()?));
        if let Err(error) = result {
            log::warn!("Could not take the keyboard: {error}");
        }
    });
}

/// Stops taking the keyboard, and gives it back to whoever had it if asked to.
pub fn release_focus(app: &AppHandle, give_back: bool) {
    on_main(app, move |app, window| {
        let state = app.state::<DockState>();
        state.focused.store(false, Ordering::Relaxed);
        if let Err(error) = window.set_focusable(false) {
            log::warn!("Could not change keyboard handling: {error}");
        }
        let previous = state.return_to.swap(0, Ordering::Relaxed);
        // Another application may have come forward by itself meanwhile.
        if give_back && previous != 0 && actions::foreground().is_none() {
            if let Err(error) = actions::focus(previous) {
                log::warn!("Could not give the keyboard back: {error}");
            }
            app.state::<Watcher>().check_foreground();
        }
    });
}

/// Releases what belongs to the main thread while it is still running.
pub fn destroy() {
    PREVIEWS.take();
    BACKDROP.set(None);
}
