//! The settings window. It exists only while it is open, so that it costs
//! nothing the rest of the time.

use std::thread;

use tauri::{window::Color, AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use super::Theme;
use crate::{
    dock::{refresh_surroundings, DockState},
    platform::{actions, theme, webview},
    utils::Result,
};

const LABEL: &str = "settings";
const SIZE: (f64, f64) = (880.0, 640.0);
const SMALLEST: (f64, f64) = (720.0, 480.0);

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(LABEL)
}

pub fn is_open(app: &AppHandle) -> bool {
    window(app).is_some()
}

/// Opens the window, or brings it forward if it is already there.
pub fn open(app: &AppHandle) {
    let app = app.clone();
    // Creating a window waits for the main thread, so this must not be it.
    thread::spawn(move || {
        let result = match window(&app) {
            Some(window) => present(&window),
            None => create(&app),
        };
        if let Err(error) = result {
            log::error!("Could not open the settings: {error}");
        }
    });
}

/// Hidden until its page has drawn itself; the page then calls `reveal`.
fn create(app: &AppHandle) -> Result<()> {
    let theme = current_theme(app);
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html#settings".into()))
        .title("FluxDock Settings")
        .inner_size(SIZE.0, SIZE.1)
        .min_inner_size(SMALLEST.0, SMALLEST.1)
        .center()
        .maximizable(false)
        // The dock does not list its own windows, so it could not be restored.
        .minimizable(false)
        .theme(Some(theme))
        .background_color(page_color(theme))
        .additional_browser_args(webview::BROWSER_ARGUMENTS)
        .visible(false)
        .build()?;
    Ok(())
}

pub fn reveal(app: &AppHandle) {
    refresh_surroundings(app);
    if let Some(Err(error)) = window(app).as_ref().map(present) {
        log::error!("Could not show the settings: {error}");
    }
}

fn present(window: &WebviewWindow) -> Result<()> {
    window.unminimize()?;
    window.show()?;
    actions::focus(window.hwnd()?.0 as isize as i64).or_else(|_| Ok(window.set_focus()?))
}

fn current_theme(app: &AppHandle) -> tauri::Theme {
    let light = match app.state::<DockState>().preferences().theme {
        Theme::System => theme::is_light(),
        Theme::Light => true,
        Theme::Dark => false,
    };
    if light {
        tauri::Theme::Light
    } else {
        tauri::Theme::Dark
    }
}

/// `--color-page` in `src/styles/index.css`, seen while the window is resized.
fn page_color(theme: tauri::Theme) -> Color {
    if theme == tauri::Theme::Light {
        Color(0xf3, 0xf3, 0xf6, 0xff)
    } else {
        Color(0x1c, 0x1c, 0x22, 0xff)
    }
}

/// Keeps the title bar in step with the page.
pub fn refresh_theme(app: &AppHandle) {
    if let Some(window) = window(app) {
        let theme = current_theme(app);
        let result = window
            .set_theme(Some(theme))
            .and_then(|()| window.set_background_color(Some(page_color(theme))));
        if let Err(error) = result {
            log::warn!("Could not change the title bar: {error}");
        }
    }
}
