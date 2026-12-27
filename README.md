<p align="center">
  <img src="src-tauri/icons/128x128.png" width="80" height="80" alt="">
</p>

<h1 align="center">FluxDock</h1>

<p align="center">
  A customizable floating dock for Windows 11.<br>
  Launch apps, switch between windows, and control your music from one row.
</p>

<p align="center">
  <a href="https://github.com/krishan3333/FluxDock/raw/main/download/FluxDock_0.1.0_x64-setup.exe"><b>Download for Windows 11</b></a> ·
  <a href="#install">Install</a> ·
  <a href="#make-it-yours">Customize</a> ·
  <a href="#restore-the-windows-taskbar">Restore the taskbar</a> ·
  <a href="#build-from-source">Build from source</a>
</p>

![FluxDock's Appearance panel showing the Glass preset with sample apps, system widgets, and six dock styles](assets/dock-preview.png)

FluxDock temporarily hides the Windows taskbar on **all displays** and puts a dock on the display you choose. Your usual taskbar comes back when you quit FluxDock. You can still press <kbd>Win</kbd> to open Start.

## Install

FluxDock targets **Windows 11 x64** and uses Microsoft Edge WebView2. Windows 10 and ARM devices haven't been tested.

1. **[Download FluxDock 0.1.0](https://github.com/krishan3333/FluxDock/raw/main/download/FluxDock_0.1.0_x64-setup.exe)** (1.6 MB).
2. Run the installer. It installs for your Windows account and downloads WebView2 if needed. The installer isn't signed, so Windows SmartScreen may warn about an unknown publisher. To continue, choose **More info → Run anyway**.
3. Open FluxDock and press <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>Space</kbd>. Type part of an app's name and press <kbd>Enter</kbd> to launch it.

To check the download, compare its SHA-256 with the output of `Get-FileHash` in PowerShell:

```text
d5fac592f14035f5129e2ace71aa522ba0a9282642bfbbdc9658ed96d2714a50
```

To remove FluxDock, open **Windows Settings → Apps → Installed apps**.

## Make it yours

Open the **sliders menu → Settings → Appearance** to try a preset. Changes appear on the dock as you make them.

| Preset | What you get |
| --- | --- |
| **Classic** | Separate rounded backgrounds for apps, widgets, and controls |
| **Floating Icons** | Larger icons directly on your wallpaper |
| **Glass** | A single translucent surface behind the dock |
| **Minimal** | Small, closely spaced icons without running indicators |
| **Split** | Floating app icons with a background behind the widgets |
| **Edge to edge** | A full-width bar along the bottom of the screen |

Choose **Edit dock** from the sliders menu to move the clock to one edge, keep your apps centered, or hide widgets you don't use. Select **Done** to finish or **Cancel** to undo the layout changes.

## Everyday controls

| Action | How to do it |
| --- | --- |
| Find a particular window | Hover over a running app and click its live preview. |
| Keep an app on the dock | Right-click its icon and choose **Pin to dock**. Drag it into place. |
| Cycle through an app's windows | Hold <kbd>Ctrl</kbd> and click its icon. |
| Open another window | Hold <kbd>Shift</kbd> and click, or middle-click the icon. |
| Check system activity | Click the CPU and memory widget to see the last minute of usage. |
| Adjust volume | Scroll over the center pill. Click it for playback controls and a timer. |
| Reveal an auto-hidden dock | Move the pointer to the bottom edge of the screen. |

## New since 0.1.0

These features are in the source code and will be in the next release. To use them today, [build from source](#build-from-source).

- **Type what you want in the launcher.** Besides apps, it finds open windows, Windows settings pages and commands. It also works out sums and converts units.

  | Type | What you get |
  | --- | --- |
  | `1250*18%` | The answer. Press <kbd>Enter</kbd> to copy it |
  | `5 km in miles` | The converted value |
  | `timer 10`, `volume 40`, `brightness 70` | A ten-minute timer, or the volume or brightness you typed |
  | `lock`, `sleep`, `restart` | The power command. Restarting and shutting down ask first |
  | Anything else | A file search or a web search, only when you choose it |

- **Clipboard history.** Press <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd> to search and paste texts, links, pictures and files you copied. It is off until you turn it on. The history stays in memory. Only texts you pin are saved, encrypted for your Windows account. Copies that password managers mark as private are skipped.
- **Sound for each app.** Click the volume widget to set the volume of each app or choose where sound plays.
- **Screen brightness.** Click the battery widget to change the brightness of a laptop's own screen. External monitors are not supported.
- **Microphone and camera light.** The center pill shows which app is using them.
- **Keep awake.** Stop the computer from going to sleep from the sliders menu or the launcher.
- **Weather.** See the temperature on the dock, and click it for the next hours and days. It is off until you turn it on in **Settings → Widgets** and pick a city. Only the city you type and its rounded coordinates go to [Open-Meteo.com](https://open-meteo.com/), which sees your IP address, as any website does. FluxDock asks at most every 30 minutes, while the widget is on screen. Weather data by Open-Meteo.com ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)). Places come from [GeoNames](https://www.geonames.org/).
- **Windows notifications.** See who wrote and the first line in the center pill, and click it to open the app. It is off until you turn it on in **Settings → Widgets**, and notifications must be on in Windows too. It stays quiet during games, fullscreen apps and Do not disturb. Notifications are kept in memory only, never saved or sent. This has not yet been tried with a real notification, because they are switched off on the development PC.
- **To-dos and reminders.** Type `todo buy milk` or `remind me in 20 min to stretch` in the launcher, and see how the time was understood before you press <kbd>Enter</kbd>. A reminder that is due waits in the center pill until you choose **Done** or **Snooze 10 min**. Reminders you missed while the computer was off or asleep appear when it is back. Click the clock for the list and a calendar. They are saved on this computer only, encrypted for your Windows account. The sound of a reminder also plays during a fullscreen game, while the dock stays hidden.
- **File shelf.** Drop files or folders on the dock to keep them at hand, then open, show, copy or remove them. The files themselves are never moved or changed. The shelf empties when FluxDock closes. Files cannot be dragged back out yet.
- **Screenshots.** Type `screenshot` in the launcher to capture an area or a window with Windows' own Snipping Tool.

## Restore the Windows taskbar

Open the **sliders menu → Quit FluxDock**. If the dock is unresponsive, press <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>Esc</kbd> to open Task Manager and end the main FluxDock app. A separate helper is designed to restore the taskbar if the app exits unexpectedly.

## Build from source

FluxDock uses React and TypeScript for the interface and Rust with Tauri for Windows integration. You'll need Node.js 22, stable Rust with the MSVC toolchain, Visual Studio C++ Build Tools, and WebView2.

From the repository root, install dependencies and start the development app.

```powershell
npm ci
npm run tauri dev
```

Quit the development app before building the Windows installer.

```powershell
npm run tauri build
```

The installer is written to `src-tauri/target/release/bundle/nsis/`.

<details>
<summary>Run the tests</summary>

```powershell
npm test
cargo test --manifest-path src-tauri/Cargo.toml
```

The Windows integration tests run separately. They read the desktop wallpaper, check wireless radios and nearby networks, toggle a temporary startup entry, briefly register test shortcuts, list the sound devices, change the brightness of a built-in screen by 1% and back, ask Open-Meteo.com for the weather in London, count your notifications, put a silent one of their own into the notification center for a moment (this one fails while notifications are off in Windows), drag a sample file on a hidden desktop, and test the clipboard in a separate Windows session space that leaves yours alone.

```powershell
cargo test --manifest-path src-tauri/Cargo.toml -- --ignored
```

</details>
