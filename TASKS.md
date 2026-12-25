# FluxDock: progress

Status: **Phase 2 complete, awaiting your review.** Phase 3 has not been started.

## Phase 1: functional foundation

- [x] Tauri 2, React, TypeScript, Vite and Tailwind project
- [x] Transparent, borderless, click-through window above the taskbar
- [x] Glass capsules with native desktop blur, and an opaque fallback
- [x] Running applications, grouped windows, active indicators
- [x] Real icons, including Store and web apps
- [x] Launch, switch, cycle, minimise, restore and close
- [x] Pin, unpin and drag to reorder, saved between launches
- [x] Magnification, labels and context menus
- [x] Tray icon, single instance, saved preferences
- [x] Hides for fullscreen applications (brought forward from Phase 3 on request)

### How it was tested (25 December 2026)

| Check | Result |
| --- | --- |
| Rust unit tests / clippy / fmt | 19 pass / clean / clean |
| UI unit tests / type-check | 7 pass / clean |
| UI in headless Edge with a stand-in backend | 27 checks pass |
| Release build on the desktop: launching (shell app and program), restart, grouping, cycling, minimise, restore, pin, reorder, close, fullscreen, single instance, quit | pass, with clicks sent to the dock's page |
| Real pointer: solid over a capsule, click-through elsewhere | pass, hover only |

Window cycling missed once in the full run and then passed 8 of 8 in a repeat.
Another window taking focus is the likely cause, but this is not proven.

| Target | Measured on the release build |
| --- | --- |
| Idle CPU < 0.5% | 0.01% of the machine over 25 s, all processes |
| Idle memory < 100 MB | 91 MB private, 7 processes (129 MB with test tools attached) |
| Startup < 2 s | 0.5 to 1.1 s |
| Executable | 3.5 MB |

### Not tested

- Real mouse clicks and drags from start to finish, and touch or pen input
- Tray menu items, and a real Explorer restart
- Other display scales, changing resolution, more than one monitor
- Frame pacing at 144 Hz, memory over many hours
- Windows running as administrator

### Known limitations

- Primary monitor only (multi-monitor is Phase 3).
- With an auto-hiding taskbar, the taskbar slides over the dock when it appears.
- Windows of administrator programs may refuse to be moved or closed.
- Shortcuts that need arguments are not imported as pins.
- Keyboard use is limited because the dock never takes focus (Phase 5).

## Phase 2: Dynamic Island

- [x] Expandable pill that changes width, height and content
- [x] Volume: shows real changes, slider, percentage, mute, mouse wheel
- [x] Music: artwork, title, artist, visualiser, play, pause, next, previous, progress
- [x] Focus timer: 1 to 180 minutes, pause, resume, reset, ring, reminder sound
- [x] Microphone mute and battery notices
- [x] Priorities, so short notices never replace music or a timer

### How it was tested (25 December 2026)

| Check | Result |
| --- | --- |
| Rust unit tests / clippy / fmt | 26 pass / clean / clean |
| UI unit tests / type-check | 15 pass / clean |
| UI in headless Edge with a stand-in backend | all checks pass |
| Volume key, set volume, mute and unmute, checked against Windows separately | pass |
| Microphone mute notice | pass |
| Music with a real player: title, artwork, visualiser, progress, pause, next, previous | pass |
| One-minute timer with a pause: finishes on time, stays until dismissed | pass |

Clicks were sent to the dock's page, not made with the real mouse.

| Measured on the release build, all processes | |
| --- | --- |
| CPU, music showing but bars still | 0.04% of the machine |
| CPU, visualiser moving | 0.48% |
| Private memory | about 220 MB; **over the 100 MB target** |

About 110 MB of that is the graphics process with the NVIDIA driver loaded. It is
the same with nothing drawn at all, so the island is not the cause. The 91 MB
measured in Phase 1 could not be reproduced. To be looked at in Phase 5.

### Not tested

- Play after pause on a live player (Windows switched to another player first)
- Battery and charger notices, and the timer across sleep, on real hardware
- Whether the reminder sound was heard; changing the output device while running

### Known limitations

- Windows shows its own volume popup too, and it covers part of the dock.
- The island follows the player Windows considers current; there is no picker.
- Only the Windows microphone mute is seen, not mute buttons inside apps.
- The visualiser shows overall loudness, including other sounds, not frequencies.
- A timer is lost when FluxDock restarts.

## Next

- [ ] Phase 3: previews, launcher, widgets, multi-monitor
- [ ] Phase 4: settings window, themes, accent colours
- [ ] Phase 5: profiling, leak tests, accessibility, installer
