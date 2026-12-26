//! The notification-area icon: the way back if the dock is hidden.

use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager, Wry,
};

use crate::{
    commands::{change_preferences, ChangeSource},
    dock::{window, DockState},
    settings::{self, DockPreferences},
    utils::Result,
};

struct TrayItems {
    show: CheckMenuItem<Wry>,
    on_top: CheckMenuItem<Wry>,
}

pub fn create(app: &AppHandle) -> Result<()> {
    let on_top = app.state::<DockState>().preferences().always_on_top;
    let items = TrayItems {
        show: CheckMenuItem::with_id(app, "show", "Show dock", true, true, None::<&str>)?,
        on_top: CheckMenuItem::with_id(app, "on-top", "Always on top", true, on_top, None::<&str>)?,
    };
    let menu = Menu::with_items(
        app,
        &[
            &items.show,
            &items.on_top,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "settings", "Settings…", true, None::<&str>)?,
            &MenuItem::with_id(app, "restart", "Restart FluxDock", true, None::<&str>)?,
            &MenuItem::with_id(app, "quit", "Quit FluxDock", true, None::<&str>)?,
        ],
    )?;

    let mut tray = TrayIconBuilder::with_id("fluxdock")
        .tooltip("FluxDock")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| on_select(app, event.id().as_ref()));
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    app.manage(items);
    Ok(())
}

fn on_select(app: &AppHandle, id: &str) {
    let items = app.state::<TrayItems>();
    match id {
        "show" => {
            let dismissed = !items.show.is_checked().unwrap_or(true);
            window::change_visibility(app, move |visibility| visibility.dismissed = dismissed);
        }
        "on-top" => {
            let result = change_preferences(app, ChangeSource::Tray, |current| {
                Ok(DockPreferences {
                    always_on_top: !current.always_on_top,
                    ..current.clone()
                })
            });
            if let Err(error) = result {
                log::error!("Could not save preferences: {error}");
            }
        }
        "settings" => settings::window::open(app),
        "restart" => app.request_restart(),
        "quit" => app.exit(0),
        _ => {}
    }
}

/// Keeps the tick marks right when preferences change elsewhere.
pub fn sync(app: &AppHandle, always_on_top: bool) {
    if let Some(items) = app.try_state::<TrayItems>() {
        let _ = items.on_top.set_checked(always_on_top);
    }
}

/// Starting FluxDock again brings a hidden dock back.
pub fn reveal(app: &AppHandle) {
    if let Some(items) = app.try_state::<TrayItems>() {
        let _ = items.show.set_checked(true);
    }
    window::change_visibility(app, |visibility| visibility.dismissed = false);
}
