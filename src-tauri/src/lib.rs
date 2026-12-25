//! FluxDock: a floating dock that lives alongside the Windows taskbar.

mod applications;
mod commands;
mod dock;
mod events;
mod island;
mod platform;
mod settings;
mod tray;
mod utils;

use tauri::{AppHandle, Manager, RunEvent};

use dock::{window, DockState};
use platform::watcher::{self, ShellEvent};

pub fn run() {
    tauri::Builder::default()
        // Must be the first plugin so a second instance stops immediately.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            tray::reveal(app)
        }))
        .setup(|app| Ok(setup(app.handle())?))
        .invoke_handler(tauri::generate_handler![
            commands::dock_state,
            commands::dock_ready,
            commands::set_dock_regions,
            commands::app_icon,
            commands::activate_app,
            commands::launch_app,
            commands::close_app,
            commands::focus_window,
            commands::close_window,
            commands::set_pinned,
            commands::reorder_pins,
            commands::set_preferences,
            commands::island_state,
            commands::media_artwork,
            commands::control_media,
            commands::set_volume,
            commands::set_muted,
            commands::set_metering,
            commands::control_timer,
            commands::restart_app,
            commands::quit_app,
        ])
        .build(tauri::generate_context!())
        .expect("FluxDock could not start")
        .run(|_, event| {
            if let RunEvent::Exit = event {
                window::destroy_backdrop();
                log::info!("Stopped");
            }
        });
}

fn setup(app: &AppHandle) -> utils::Result<()> {
    utils::logger::init(&app.path().app_log_dir()?);
    log::info!("Starting {}", app.package_info().version);

    let state = DockState::load(&app.path().app_config_dir()?);
    let regions = state.regions.clone();
    app.manage(state);

    // Before the watcher, which reports the battery to it.
    island::start(app)?;

    // Watching starts before the window exists so its first snapshot is ready
    // by the time the UI asks for it.
    let handle = app.clone();
    app.manage(watcher::spawn(regions, move |event| {
        on_shell_event(&handle, event)
    })?);
    window::create(app)?;
    tray::create(app)
}

fn on_shell_event(app: &AppHandle, event: ShellEvent) {
    match event {
        ShellEvent::Windows(windows) => app.state::<DockState>().set_windows(app, windows),
        ShellEvent::ScreenChanged => window::refresh_screen(app),
        ShellEvent::PointerEntered => window::set_click_through(app, false),
        ShellEvent::PointerLeft => {
            window::set_click_through(app, true);
            events::pointer_left(app);
        }
        ShellEvent::Fullscreen(fullscreen) => {
            events::pressed_outside(app); // Do not come back with a menu open.
            window::change_visibility(app, move |visibility| visibility.fullscreen = fullscreen);
        }
        ShellEvent::PressedOutside => events::pressed_outside(app),
        ShellEvent::Battery(battery) => {
            island::with(app, |island| island.set_battery(app, battery))
        }
        ShellEvent::Resumed => island::with(app, |island| island.timer.recheck()),
    }
}
