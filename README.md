<p align="center">
  <a href="assets/fluxdock.mp4?raw=true">
    <img src="assets/fluxdock.webp" width="100%" alt="FluxDock on two Windows desktops. Hovering over Photos reveals two windows. Clicking the playing song opens the music controls and a focus timer.">
  </a>
</p>

<h1 align="center">FluxDock</h1>

<p align="center">
  <strong>A floating dock for Windows 11.</strong><br>
  Switch windows, set reminders, keep files handy and control your music from one row.
</p>

<p align="center">
  <a href="assets/fluxdock.mp4?raw=true"><strong>Watch the 28-second tour</strong> (MP4, 6.5 MB)</a><br>
  <a href="download/FluxDock_0.2.0_x64-setup.exe?raw=true"><strong>Download 0.2.0</strong></a> (unsigned) ·
  <a href="#install">Install</a> ·
  <a href="#coming-in-030">Coming in 0.3.0</a>
</p>

> [!IMPORTANT]
> FluxDock hides the Windows taskbar on **all displays** and puts the dock on **one display** of your choice. Press <kbd>Win</kbd> for Start. To [bring the taskbar back](#restore-the-windows-taskbar), open the sliders menu and choose **Quit FluxDock**.

## Install

**Windows 11 x64** · **1.85 MB** · **Per-user install**<br>
Windows 10 and ARM devices are untested.

> [!WARNING]
> The 0.2.0 installer is unsigned. Windows cannot verify the publisher. If Windows blocks it, keep the protection in place and [build from source](#build-from-source) or wait for a signed release.

Upgrading from 0.1.0? Quit FluxDock from the sliders menu before running the new installer.

1. [**Download FluxDock 0.2.0 for Windows x64**](download/FluxDock_0.2.0_x64-setup.exe?raw=true) and run the installer. It downloads Microsoft Edge WebView2 if needed.
2. Open FluxDock. Press <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>Space</kbd>, type an app name and press <kbd>Enter</kbd>.
3. Right-click its dock icon, choose **Pin to dock**, then drag it into place.

<details>
<summary>Verify the 0.2.0 installer’s SHA-256</summary>

Run this in PowerShell from the download folder.

```powershell
Get-FileHash .\FluxDock_0.2.0_x64-setup.exe -Algorithm SHA256
```

Compare the result with the SHA-256 below. A match checks the file contents. It cannot verify the publisher.

```text
56c692c9bbc9078cab570c3c3089e74c82ac3afcf46150b5002db3c45ade01a3
```

</details>

## Coming in 0.3.0

The code here is ahead of the 0.2.0 download. [Build it from source](#build-from-source) to try what follows.

![The hub over the desktop, open on its Controls page with sliders for volume and brightness and twelve switches](assets/hub.webp)

### The hub

Open the **sliders menu → Hub**, or give it a shortcut in **Settings → General → More shortcuts**. Hide the pages you do not need there, too.

| Page | What it does |
| --- | --- |
| **Controls** | Volume, brightness of every screen, Wi-Fi, Bluetooth, Do not disturb, Night light, Dark mode, Energy saver, Airplane mode, hotspot, Nearby sharing, accessibility and projecting. |
| **Music** | The player in the colours of the cover, with a bar to seek and lyrics that follow the song. |
| **Notes** | Saved as you type, and encrypted. |
| **Screen time** | How long you use each app, by day, week, month and year. |
| **Activity** | What the processor, memory, graphics, disk and network are busy with, and a way to end a program. |
| **Wallpapers** | Your own pictures, or eight collections from the web, with a new one every day if you like. |
| **Tools** | Convert pictures, sound, video, PDFs and documents, take screenshots, pick a colour from the screen and copy text out of a picture. |
| **AI** | Fourteen assistants, one click away in your browser. |

### Start screen, windows and files

- The launcher opens as a **Start screen** with the time, the weather, your pinned and new apps, recent files and folders. Typing now finds **files** as well.
- Set a shortcut for the **window switcher** and for a **quick look** at the file that is selected in File Explorer.
- Turn on <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>1</kbd> to <kbd>9</kbd> to open the apps in the dock.

### The dock itself

- **Right-click an app** for its recent files and tasks, as in the Windows taskbar, or to end it when it hangs.
- **Drop a file on an app** to open it there. **Drag files out** of the shelf and the clipboard history.
- Add a **Recycle Bin**, network speed, a microphone switch, the keyboard language or a corner that shows the desktop.
- **Unread badges** count the notifications of each app.
- The Dynamic Island tells of screen brightness, Bluetooth devices, Wi-Fi, Caps Lock and events of the **calendars** you follow.
- **Settings → Advanced** backs up your settings, notes and to-dos, and brings them back.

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

- **File shelf** — Drop up to 50 files or folders onto the dock. Choose **Copy all**, then paste them into another folder. Quitting clears the shelf and leaves the originals in place.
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
| Backups | A backup is a readable file with your settings, notes and to-dos. Keep it somewhere safe. |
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

FluxDock is available under the [MIT License](LICENSE). Parts of it are adapted from [PixelPerch](https://github.com/Rover1218/PixelPerch) by Rover1218, also under the MIT License. Dependencies retain their [third-party licenses](THIRD-PARTY-NOTICES.txt).

The demo uses FluxDock’s React components with sample apps, windows and media. The illustrated wallpapers and instrumental soundtrack were created for this tour.
