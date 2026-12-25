use std::{cell::RefCell, sync::atomic::Ordering};

use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

use super::{DockState, Visibility};
use crate::{
    events,
    platform::{backdrop::Backdrop, hit_test::Region, screen},
    utils::Result,
};

const LABEL: &str = "dock";

/// Leaves room above the capsules for labels and menus. The rest of the window
/// is transparent and passes clicks through.
const CANVAS_HEIGHT: f64 = 460.0;

thread_local! {
    /// Lives on the main thread, like the windows it belongs to.
    static BACKDROP: RefCell<Option<Backdrop>> = const { RefCell::new(None) };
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
        .visible(false);
    if let Some(backdrop) = &backdrop {
        builder = builder.owner_raw(backdrop.window());
    }
    let window = builder.build()?;
    window.set_ignore_cursor_events(true)?;
    state.regions.set_window(window.hwnd()?.0 as isize as i64);

    let has_backdrop = backdrop.is_some();
    BACKDROP.set(backdrop);
    state.native_backdrop.store(
        has_backdrop && screen::transparency_enabled(),
        Ordering::Relaxed,
    );
    place(&window)?;

    let handle = app.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::CloseRequested { api, .. } => api.prevent_close(),
        WindowEvent::ScaleFactorChanged { .. } => refresh_screen(&handle),
        _ => {}
    });
    Ok(())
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

/// Fills the bottom of the primary monitor's work area, above the taskbar.
fn place(window: &WebviewWindow) -> Result<()> {
    let area = screen::primary_work_area()?;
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
        if let Err(error) = place(window) {
            log::error!("Could not position the dock: {error}");
        }
        let state = app.state::<DockState>();
        let available = BACKDROP.with_borrow(Option::is_some) && screen::transparency_enabled();
        if state.native_backdrop.swap(available, Ordering::Relaxed) != available {
            show_backdrop(window.is_visible().unwrap_or(false) && available);
            events::backdrop(app, available);
        }
        // Explorer puts itself above other topmost windows when it restarts.
        apply_always_on_top(window, state.preferences().always_on_top);
    });
}

fn show_backdrop(visible: bool) {
    with_backdrop(|backdrop| {
        backdrop.set_visible(visible);
        Ok(())
    });
}

pub fn set_regions(app: &AppHandle, regions: Vec<Region>) {
    app.state::<DockState>().regions.set(regions.clone());
    on_main(app, move |_, _| {
        with_backdrop(|backdrop| backdrop.update(&regions))
    });
}

pub fn change_visibility(app: &AppHandle, edit: impl FnOnce(&mut Visibility) + Send + 'static) {
    on_main(app, move |app, window| {
        let visible = app.state::<DockState>().change_visibility(edit);
        if window.is_visible().is_ok_and(|current| current == visible) {
            return;
        }
        show_backdrop(visible && app.state::<DockState>().has_native_backdrop());
        let result = if visible {
            window.show()
        } else {
            window.hide()
        };
        if let Err(error) = result {
            log::error!("Could not show or hide the dock: {error}");
        }
        events::visibility(app, visible);
    });
}

pub fn set_click_through(app: &AppHandle, click_through: bool) {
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

/// Releases the backdrop while its thread is still running. Main thread only.
pub fn destroy_backdrop() {
    BACKDROP.set(None);
}
