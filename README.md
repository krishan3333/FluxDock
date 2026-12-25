# FluxDock

A lightweight floating dock for Windows 11. It runs alongside the normal
taskbar and leaves Windows Explorer untouched.

Phases 1 and 2 of 5 are implemented. See `PLAN.md` for the design and `TASKS.md` for
what is done and tested.

## Using the dock

| Action | Result |
| --- | --- |
| Click | Open, switch to, or minimise. With several windows, moves to the next one |
| Shift+click or middle-click | Open another window |
| Right-click | List windows, pin or unpin, close |
| Drag a pinned icon | Change the order |
| Sliders button | Always on top, magnification, restart, quit |
| Tray icon | Show or hide the dock, always on top, restart, quit |

### Dynamic Island

The pill on the left shows the volume at rest, and music, the timer or notices
when there are any.

| Action | Result |
| --- | --- |
| Click | Open music, volume and timer controls. Click elsewhere to close |
| Mouse wheel | Change the volume |
| Point at it while music plays | Show play or pause |
| Hold + or - , or scroll over the minutes | Change the timer length quickly |
| Click "Time is up" | Dismiss the timer |

On first run the dock pins File Explorer and any desktop programs pinned to
your taskbar. It hides while a fullscreen application is in front.

## Commands

Requires Node 22, Rust (stable, MSVC) and the Visual Studio C++ build tools.

```powershell
npm install
npm run tauri dev                   # run with live reload
npm run tauri build -- --no-bundle  # src-tauri\target\release\fluxdock.exe
npm run build                       # type-check and build the UI
npm test                            # UI logic tests
cd src-tauri; cargo test; cargo clippy --all-targets; cargo fmt --check
```

Plain `tauri build` also makes an installer, and downloads the NSIS tools the
first time.

## Files it writes

- Preferences: `%APPDATA%\app.fluxdock.desktop\preferences.json`
- Log and WebView2 data: `%LOCALAPPDATA%\app.fluxdock.desktop\`

## Making room for the dock

FluxDock sits just above the taskbar. To give it the bottom of the screen, turn
on **Settings > Personalisation > Taskbar > Taskbar behaviours > Automatically
hide the taskbar**. The taskbar then slides over the dock whenever it appears.
FluxDock never changes this setting for you.
