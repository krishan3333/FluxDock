//! FluxDock: a floating dock that temporarily hides the Windows taskbar.

mod app_menu;
mod applications;
mod clipboard;
mod commands;
mod dock;
mod drag_out;
mod drops;
mod events;
mod gauges;
mod island;
mod notifications;
mod platform;
mod recycle_bin;
mod settings;
mod shelf;
mod system;
mod taskbar;
mod todos;
mod tray;
mod utils;
mod weather;

use std::{sync::atomic::Ordering, thread, time::Duration};

use tauri::{AppHandle, Manager, RunEvent};

use dock::{refresh_surroundings, window, DockState};
use platform::watcher::{self, Hotkey, ShellEvent, Watcher};

pub fn run() {
    if taskbar::run_guard() || platform::icon_worker::run() || platform::jump_list::run() {
        return;
    }
    let app = tauri::Builder::default()
        // Must be the first plugin so a second instance stops immediately.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            tray::reveal(app)
        }))
        .setup(|app| {
            setup(app.handle()).unwrap_or_else(|error| refuse_to_start(&error));
            Ok(())
        })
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
            commands::reorder_apps,
            commands::set_excluded,
            commands::set_preferences,
            commands::reset_preferences,
            commands::open_settings,
            commands::settings_state,
            commands::settings_ready,
            commands::set_launch_on_startup,
            commands::open_log,
            commands::preview_sizes,
            commands::show_previews,
            commands::launcher_state,
            commands::user_picture,
            commands::take_focus,
            commands::release_focus,
            commands::show_desktop,
            commands::open_page,
            commands::system_state,
            commands::set_monitoring,
            commands::refresh_network,
            commands::tray_apps,
            commands::open_tray_app,
            commands::click_tray_icon,
            commands::end_tray_app,
            commands::edit_dock,
            commands::wifi_networks,
            commands::connect_wifi,
            commands::radios,
            commands::switch_radio,
            commands::battery_details,
            commands::weather_state,
            commands::refresh_weather,
            commands::find_places,
            commands::island_state,
            commands::media_artwork,
            commands::control_media,
            commands::set_volume,
            commands::set_muted,
            commands::set_metering,
            commands::control_timer,
            commands::keep_awake,
            commands::todos,
            commands::change_todos,
            commands::power,
            commands::open_place,
            commands::copy_text,
            commands::clips,
            commands::clip_picture,
            commands::use_clip,
            commands::pin_clip,
            commands::remove_clip,
            commands::clear_clips,
            commands::notifications,
            commands::open_notification,
            commands::clear_notifications,
            commands::notification_access,
            commands::shelf,
            commands::open_shelved,
            commands::show_shelved,
            commands::copy_shelved,
            commands::remove_shelved,
            commands::screenshot,
            commands::mixer,
            commands::set_app_volume,
            commands::set_app_muted,
            commands::set_output,
            commands::brightness,
            commands::set_brightness,
            commands::restart_app,
            commands::quit_app,
            app_menu::jump_list,
            app_menu::jump_icon,
            app_menu::open_jump_item,
            app_menu::can_end_app,
            app_menu::end_app,
            drag_out::drag_shelved,
            drag_out::drag_clip,
            drops::finish_drop,
            gauges::watch_gauges,
            gauges::language,
            gauges::choose_language,
            gauges::set_microphone_muted,
            notifications::badges::badges,
            recycle_bin::bin_full,
            recycle_bin::bin_icon,
            recycle_bin::open_bin,
            recycle_bin::empty_bin,
        ])
        .build(tauri::generate_context!())
        .unwrap_or_else(|error| refuse_to_start(&error));
    app.run(|_, event| {
        if let RunEvent::Exit = event {
            platform::notify_area::set_active(false);
            taskbar::set_active(false);
            window::destroy();
            log::info!("Stopped");
        }
    });
}

/// Otherwise it would look as if nothing had happened. Tauri itself explains a
/// missing WebView2.
fn refuse_to_start(error: &dyn std::fmt::Display) -> ! {
    log::error!("Could not start: {error}");
    taskbar::set_active(false);
    platform::notice::show(&format!("FluxDock could not start.\n\n{error}"));
    std::process::exit(1)
}

fn setup(app: &AppHandle) -> utils::Result<()> {
    utils::logger::init(&app.path().app_log_dir()?);
    log::info!("Starting {}", app.package_info().version);
    std::panic::set_hook(Box::new(|details| log::error!("Crashed: {details}")));

    let state = DockState::load(&app.path().app_config_dir()?);
    let regions = state.regions.clone();
    app.manage(state);

    // Before the watcher, which reports the battery to it.
    island::start(app)?;
    weather::start(app); // Before the network, which reports to it.
    system::start(app);
    app.manage(notifications::Notifications::default());
    app.manage(app_menu::JumpLists::default());
    app.manage(drops::Drops::default());
    app.manage(gauges::Gauges::default());
    app.manage(recycle_bin::RecycleBin::default());
    shelf::start(app)?;
    drag_out::start(app);
    clipboard::start(app, app.state::<DockState>().preferences().clipboard)?;
    todos::start(app)?;

    // Watching starts before the window exists so its first snapshot is ready
    // by the time the UI asks for it.
    let handle = app.clone();
    app.manage(watcher::spawn(regions, move |event| {
        on_shell_event(&handle, event)
    })?);
    window::create(app)?;
    app.state::<Watcher>().check_foreground();
    register_shortcuts(app);
    warm_up_library(app);
    recycle_bin::refresh(app);
    platform::notify_area::set_active(app.state::<DockState>().preferences().tray);
    tray::create(app)
}

/// A shortcut that is taken must not stop the dock; the launcher has a button.
fn register_shortcuts(app: &AppHandle) {
    let state = app.state::<DockState>();
    let preferences = state.preferences();
    let register = |hotkey, text: &str| {
        let registered = text.parse().and_then(|shortcut| {
            app.state::<Watcher>()
                .with_shortcut(hotkey, shortcut, || Ok(()))
        });
        if let Err(error) = &registered {
            log::warn!("The shortcut {text} is not available: {error}");
        }
        registered.is_ok()
    };
    let ready = register(Hotkey::Launcher, &preferences.launcher_shortcut);
    state.shortcut_ready.store(ready, Ordering::Relaxed);
    if let Some(text) = preferences.active_clipboard_shortcut() {
        let ready = register(Hotkey::Clipboard, text);
        state
            .clipboard_shortcut_ready
            .store(ready, Ordering::Relaxed);
    }
}

/// Lists the installed applications once things have calmed down, so that the
/// launcher opens without waiting.
fn warm_up_library(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(4));
        if let Err(error) = app.state::<DockState>().refresh_library(&app) {
            log::warn!("Could not list the installed applications: {error}");
        }
    });
}

fn on_shell_event(app: &AppHandle, event: ShellEvent) {
    match event {
        ShellEvent::Windows(windows) => {
            let front = windows.iter().find(|window| window.window.active);
            notifications::came_forward(app, front.map(|window| window.app.id.clone()));
            app.state::<DockState>().set_windows(app, windows);
        }
        ShellEvent::ScreenChanged => {
            window::refresh_screen(app);
            refresh_surroundings(app);
            events::clock(app); // The regional format may have changed.
        }
        ShellEvent::PointerEntered => window::set_click_through(app, false),
        ShellEvent::PointerLeft => {
            window::set_click_through(app, true);
            events::pointer_left(app);
        }
        ShellEvent::Fullscreen(fullscreen) => {
            events::pressed_outside(app); // Do not come back with a menu open.
            window::change_visibility(app, move |visibility| visibility.fullscreen = fullscreen);
        }
        ShellEvent::Near(near) => events::near(app, near),
        ShellEvent::PressedOutside => events::pressed_outside(app),
        ShellEvent::DragEnded => events::files_left(app),
        ShellEvent::Battery(battery) => {
            events::battery_level(app, battery);
            island::with(app, |island| island.set_battery(app, battery));
        }
        ShellEvent::Resumed => {
            island::with(app, |island| island.timer.recheck());
            todos::recheck(app);
            events::clock(app);
            refresh_surroundings(app); // A slideshow may have moved on.
        }
        ShellEvent::ClockChanged => {
            todos::recheck(app);
            events::clock(app);
        }
        ShellEvent::Metrics(metrics) => events::metrics(app, metrics),
        ShellEvent::Activated => {
            if app.state::<DockState>().focused.load(Ordering::Relaxed) {
                events::close_launcher(app);
            }
        }
        ShellEvent::Shortcut(hotkey) => {
            if app.state::<DockState>().is_visible() {
                match hotkey {
                    Hotkey::Launcher => events::toggle_launcher(app),
                    Hotkey::Clipboard => events::toggle_clipboard(app),
                }
            }
        }
    }
}
