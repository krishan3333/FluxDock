<h1 align="center">FluxDock</h1>

<p align="center">
  <strong>A free, open-source dock for Windows 11.</strong><br>
  Find apps and files, switch windows, control your music and take notes from the dock.
</p>

<p align="center">
  <a href="https://github.com/krishan3333/FluxDock/releases/download/v0.3.0/FluxDock_0.3.0_x64-setup.exe"><strong>Download FluxDock 0.3.0 for free</strong></a> (Windows 11 x64, unsigned)<br>
  <a href="#install">Install</a> ·
  <a href="#new-in-030">New in 0.3.0</a> ·
  <a href="#video-tours">Video tours</a> ·
  <a href="https://github.com/krishan3333/FluxDock/releases">All releases</a>
</p>

<p align="center">
  <a href="https://github.com/krishan3333/FluxDock/releases/download/v0.3.0/FluxDock-0.3.0-Full-Tour.mp4">
    <img src="assets/fluxdock-0.3.0.webp" width="100%" alt="FluxDock 0.3.0 preview showing Start, Hub controls, synced lyrics, Notes, file conversion, dock editing and window previews. Click to download the full tour.">
  </a>
</p>

## Video tours

Download either 1080p MP4. Both tours have on-screen instructions and chapter markers.

| Video | What you’ll see |
| --- | --- |
| [**What’s new in 0.3.0**](https://github.com/krishan3333/FluxDock/releases/download/v0.3.0/FluxDock-0.3.0-Whats-New.mp4)<br>1 min · 22.6 MB | See the Start screen, file previews, window switching, drag and drop, widgets, all eight Hub pages and backups. |
| [**Full feature tour**](https://github.com/krishan3333/FluxDock/releases/download/v0.3.0/FluxDock-0.3.0-Full-Tour.mp4)<br>2 min · 44.5 MB | Learn how to switch windows, set reminders, organise files, convert a picture and customise the dock. Includes the new features in 0.3.0. |

<details>
<summary>Full tour timestamps</summary>

| Start | Features |
| --- | --- |
| 0:03 | Window previews, jump lists and app actions |
| 0:09 | Start, file search, previews, window switching and shortcuts |
| 0:27 | Calculations, reminders, calendar and to-dos |
| 0:38 | Clipboard history, file shelf and drag and drop |
| 0:46 | Focus timer, playback, per-app volume and battery |
| 0:56 | CPU and memory, weather and Dynamic Island alerts |
| 1:06 | Hub controls, music, lyrics and notes |
| 1:18 | Screen time, Activity, wallpapers, conversion tools and AI assistants |
| 1:38 | Widgets, dock layout, themes and presets |
| 1:49 | Backups and restoring the Windows taskbar |

</details>

> [!IMPORTANT]
> FluxDock hides the Windows taskbar on **all displays** and puts the dock on **one display** of your choice. Press <kbd>Win</kbd> for Start. To [bring the taskbar back](#restore-the-windows-taskbar), open the sliders menu and choose **Quit FluxDock**.

## Install

**Windows 11 x64** · **2.40 MB** · **Per-user install**<br>
Windows 10 and ARM devices are untested.

> [!WARNING]
> The 0.3.0 installer is unsigned. Windows cannot verify the publisher. If Windows blocks it, keep the protection in place and [build from source](#build-from-source) or wait for a signed release.

Upgrading? Choose **Quit FluxDock** from the sliders menu before running the new installer.

1. [**Download the free Windows x64 installer**](https://github.com/krishan3333/FluxDock/releases/download/v0.3.0/FluxDock_0.3.0_x64-setup.exe) and run `FluxDock_0.3.0_x64-setup.exe`. It downloads Microsoft Edge WebView2 if needed.
2. Open FluxDock. Press <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>Space</kbd>, type an app name and press <kbd>Enter</kbd>.
3. Right-click its dock icon, choose **Pin to dock**, then drag it into place.

<details>
<summary>Verify the 0.3.0 installer’s SHA-256</summary>

Run this in PowerShell from the download folder.

```powershell
Get-FileHash .\FluxDock_0.3.0_x64-setup.exe -Algorithm SHA256
```

Compare the result with the SHA-256 below. A match checks the file contents. It cannot verify the publisher.

```text
bec5877b7c7383b4aca29cff6835008b97d7f2f8bf462d73a1e9a74e81d2073a
```

</details>

## New in 0.3.0

Press <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>Space</kbd> to open the new **Start screen**. Type a file name to search the Windows index, or choose **Hub** to open eight pages of controls and tools.

![The hub over the desktop, open on its Controls page with sliders for volume and brightness and twelve switches](assets/hub.webp)

### The hub

You can also open the Hub from the **sliders menu → Hub**. Assign a shortcut in **Settings → General → More shortcuts** and hide individual pages in **Settings → General → Hub**.

| Page | What it does |
| --- | --- |
| **Controls** | Adjust volume and display brightness, manage Wi-Fi and Bluetooth, or switch on Do not disturb, Night light, Dark mode and Energy saver. Find hotspot, Airplane mode, Nearby sharing, accessibility and projection options here too. |
| **Music** | Skip to any point in a song and follow synced lyrics in a player that matches the cover art. |
| **Notes** | Write notes that save automatically and stay encrypted for your Windows account. |
| **Screen time** | See how long you use each app by day, week, month or year. |
| **Activity** | Monitor CPU, memory, GPU, disk and network usage, check free space on drives or end a program. |
| **Wallpapers** | Choose your own pictures or browse eight online collections. Turn on daily changes for a new wallpaper each day. |
| **Tools** | Convert images, audio, video, PDFs and documents, take screenshots, pick a colour or copy text from a picture. Some document conversions need Microsoft Office or LibreOffice. |
| **AI** | Open any of 14 assistants in your browser. |

### Start screen, windows and files

- The **Start screen** brings together pinned and newly installed apps, recent files, folders, weather and a power menu.
- In **Settings → General → More shortcuts**, assign keys to **Switch windows** or **Preview a file** selected in File Explorer.
- In the same menu, enable <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>1</kbd> through <kbd>9</kbd> to open apps in dock order.

### The dock itself

- **Right-click an app** for its recent files and tasks, as in the Windows taskbar, or to end it when it hangs.
- **Drop a file on an app** to open it there. **Drag files out** of the shelf and the clipboard history.
- Add a **Recycle Bin**, network speed, a microphone switch, the keyboard language or a corner that shows the desktop.
- Enable Windows notifications under **Settings → Widgets** to see unread counts on app icons. Change **Unread badges** under **Settings → Applications**.
- The Dynamic Island shows brightness changes, Bluetooth and Wi-Fi updates, Caps Lock and events from calendars you follow.
- Export or restore settings, pinned apps, notes and to-dos in **Settings → Advanced → Backup**. Keep the exported file private because it is unencrypted. Restored data takes effect the next time you start FluxDock.

### Reliability

If a Hub page fails, you can retry it while the dock stays open. A double-click or held key can no longer confirm a shutdown or end a program by accident. FluxDock pauses Caps Lock monitoring when it detects a game.

## What came with 0.2.0

**FluxDock 0.2.0** adds reminders, a file shelf and per-app sound controls. The launcher can now switch windows, calculate answers and run commands.

Press <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>Space</kbd> and type `remind me in 20 min to Stretch`. Check the time FluxDock shows, then press <kbd>Enter</kbd>. When the reminder appears, choose **Done** or **Snooze 10 min**.

![Typing a reminder at 18:40 schedules it for 19:00. Twenty minutes later the dock offers Snooze 10 min and Done.](assets/reminder.webp)

| Type in the launcher | Result |
| --- | --- |
| `5 km in miles` or `1250*18%` | See the answer and press <kbd>Enter</kbd> to copy it. |
| `timer 10` | Start a ten-minute focus timer. |
| `todo buy milk` | Add a task. Click the clock to see your list and calendar. |
| `volume 40` or `brightness 70` | Set volume or adjust a laptop’s built-in display. |
| `screenshot` | Capture an area or window with Windows Snipping Tool. |

The launcher also finds open windows, Windows settings and power commands. You can search in File Explorer or choose a web search. Change the search engine or turn it off in **Settings → General → Web search**.

### Files and clipboard

- **File shelf** — Drop up to 50 files or folders onto the dock. Drag them out or choose **Copy all**. In **Settings → General → File shelf**, choose whether dragging copies or moves files and whether to remember the shelf after a restart.
- **Clipboard history** — Turn on **Settings → General → Remember what you copy**. Press <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd> to search copied text, links, pictures and files. Press <kbd>Enter</kbd> to paste or <kbd>Ctrl</kbd> + <kbd>Enter</kbd> to copy.

### Sound, power and widgets

- Click the **volume** widget to adjust individual apps or switch audio outputs. The center pill shows which apps are using the microphone or camera.
- Click the **battery** widget to adjust laptop brightness. Choose **Keep awake** from the sliders menu to prevent sleep.
- Open **Settings → Widgets** to choose a city for weather forecasts or enable Windows notification previews. Both are off by default.

<details>
<summary>Privacy, weather and notification settings</summary>

Clipboard history, weather, lyrics, calendars, screen time, online wallpapers and Windows notifications are off by default.

| Feature | What happens to your data |
| --- | --- |
| Clipboard | History stays in memory. Only pinned text is saved, encrypted for your Windows account. FluxDock skips items marked private by the copying app. |
| Tasks and reminders | Stored locally and encrypted for your Windows account. Missed reminders appear after waking or reopening FluxDock. The reminder sound can play during fullscreen games. |
| Weather | Choose a city in **Settings → Widgets**. [Open-Meteo](https://open-meteo.com/) receives the city search, rounded coordinates for forecasts and your IP address. Forecasts normally refresh every 30 minutes while visible. |
| Lyrics | Off by default. [LRCLIB](https://lrclib.net/) receives the title and artist of what plays, videos included, and your IP address, once for each song while its words are on screen. They are kept in memory only. |
| Calendars | Only the links you paste are asked, every 30 minutes, and their sites see your IP address. Links are saved encrypted for your Windows account. Events are kept in memory only. |
| Notes | Stored locally and encrypted for your Windows account. |
| Screen time | Counted only while it is on, encrypted for your Windows account, and deleted after the time you choose. |
| Wallpapers | Your own pictures stay on this computer. Once you allow online wallpapers, [Wallhaven](https://wallhaven.cc/), [Bing](https://www.bing.com/) and [Lorem Picsum](https://picsum.photos/) see your IP address and which collection you open. |
| File search | Asks the index that Windows keeps. Nothing leaves this computer. |
| Shelf | In memory, unless you choose to keep it. Then the list of files is saved encrypted. |
| Backups | The exported file contains your settings, pinned apps, notes and to-dos in plain text. Clipboard history and screen time stay out of the backup. |
| Assistants | Open in your browser. A question you type goes into the address of the page, or to the clipboard for services that do not take one. |
| Notifications | Enable them in Windows and **Settings → Widgets**. Previews stay in memory and are suppressed during games, fullscreen apps and Do not disturb. Delivery with real incoming notifications still needs testing. |

Weather data by [Open-Meteo](https://open-meteo.com/) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Place names by [GeoNames](https://www.geonames.org/).

</details>

## Everyday controls

| You want to… | How to do it |
| --- | --- |
| Find one window among several | Hover over the app and click a live preview. <kbd>Ctrl</kbd> + click cycles through its windows. |
| Open another window | Middle-click the app or hold <kbd>Shift</kbd> while clicking. |
| Control playback or start a timer | Click the center pill. Scroll over it to change the volume. |
| Check a CPU spike | Click the CPU and memory graph for the last minute of activity. |
| Use the dock from the keyboard | Open the launcher, press <kbd>F6</kbd> and move with the arrow keys. |
| Get the dock out of the way | Turn on **Settings → General → Hide automatically**. Move the pointer to the bottom edge to reveal it. |

## Make it yours

Open the **sliders menu → Settings → Appearance**. Try **Glass** for a single translucent bar, **Classic** for separate groups or **Floating Icons** to let the wallpaper show through. Changes appear as you make them.

![FluxDock’s Appearance panel with Glass selected and all six presets visible](assets/dock-preview.png)

Want the clock on the right and apps in the middle? Choose **Edit dock** from the sliders menu, drag the clock to the right edge and select **Done**. Choose **Cancel** to undo the rearrangement. For multiple monitors, choose **Settings → General → Display**.

## Restore the Windows taskbar

Open the **sliders menu → Quit FluxDock**. If the dock stops responding, press <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>Esc</kbd> and end the main FluxDock app in Task Manager. A [separate helper](src-tauri/src/taskbar.rs) is designed to restore the taskbar if FluxDock exits unexpectedly.

To uninstall, quit FluxDock and go to **Windows Settings → Apps → Installed apps**.

## Build from source

FluxDock uses [React and TypeScript](src) for the interface and [Rust and Tauri](src-tauri/src) for Windows integration. On Windows 11 x64, install Node.js 22, stable Rust with the MSVC toolchain, Visual Studio C++ Build Tools and WebView2.

From the repository root, run the following in PowerShell. The development app also hides the taskbar.

```powershell
npm ci
npm run tauri dev
```

Quit FluxDock before running `npm run tauri build`. The installer goes to `src-tauri/target/release/bundle/nsis/`.

<details>
<summary>Run the tests</summary>

```powershell
npm test
cargo test --manifest-path src-tauri/Cargo.toml
```

The optional Windows integration tests interact with the desktop. They read the wallpaper, check nearby networks and radios, list audio devices, briefly register shortcuts and a startup entry, and change the built-in display brightness by 1% and back. They request London weather, count notifications and post a temporary silent notification. The notification test needs Windows notifications enabled. File dragging and clipboard checks use isolated Windows environments.

```powershell
cargo test --manifest-path src-tauri/Cargo.toml -- --ignored
```

</details>

<details>
<summary>Sign a Windows release</summary>

Use a publicly trusted code-signing certificate in the current user's Windows certificate store with its private key accessible through the provider. Set `FLUXDOCK_SIGNING_THUMBPRINT` to the certificate thumbprint and `FLUXDOCK_TIMESTAMP_URL` to the provider's RFC 3161 timestamp URL.

Run `npm run build:signed`. The [signing script](scripts/sign-windows.ps1) builds in `src-tauri/target/signed/`, verifies signatures and timestamps for the app and installer, and prints the installer path and SHA-256. It leaves the current download unchanged.

Before publishing, put the signed installer in `download/`, run `npm run build:signed -- -VerifyOnly` and update the download link, signature status, size and SHA-256 above.

</details>

## License

FluxDock is available under the [MIT License](LICENSE). Dependencies and adapted open-source parts retain their [third-party licenses](THIRD-PARTY-NOTICES.txt).

The video tours use FluxDock’s React components with sample apps, windows, files and activity data. The illustrated wallpapers and instrumental music were created for the demos.
