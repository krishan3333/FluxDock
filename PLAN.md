# FluxDock: plan and architecture

FluxDock is a floating dock for Windows 11 that runs alongside the normal
taskbar. It never modifies Explorer, injects code or needs administrator rights.

## Architecture

```
Windows shell ──WinEvents──▶ watcher thread ──snapshot (only if changed)──▶ React dock
     ▲                            │                                          │
     └── activate / launch ── typed commands ◀───────────────────────────────┘
                                  │
        capsule shapes ──▶ hit-testing + native blur window
```

| Layer | Where | Responsibility |
| --- | --- | --- |
| Platform | `src-tauri/src/platform/` | Every Win32/WinRT call. Nothing else imports `windows`. |
| Domain | `applications/`, `settings/`, `island/` | Grouping, pins, preferences, media, battery and timer rules. Unit tested. |
| Shell | `dock/`, `tray/`, `commands/`, `events/` | Tauri window, tray, IPC. |
| UI | `src/` | React components, Zustand store, Motion values. |

## Decisions

1. **Fixed transparent canvas.** The dock window spans the work area and only the
   capsules are drawn and clickable. Resizing a WebView during an animation
   stutters, so capsules resize inside the canvas instead.
2. **Click-through by hit-testing.** The UI reports its capsule shapes when they
   change. Raw mouse input (event driven, no polling, no global hook) toggles
   whether the window accepts the mouse.
3. **Real blur in a companion window.** CSS cannot blur the desktop. A second,
   click-through window behind the dock draws one rounded
   `CreateHostBackdropBrush` visual per capsule. If it is unavailable, or the
   user turned transparency effects off, capsules become nearly opaque.
4. **Event-driven window tracking.** `SetWinEventHook` (out of context) marks the
   list dirty; one short timer coalesces bursts; identical snapshots are dropped.
5. **Application identity.** Packaged apps and web apps are keyed by
   AppUserModelID, ordinary programs by executable path.
6. **Animation outside React.** Magnification and dragging run on Motion values
   with transforms, so moving the mouse causes no React renders.
7. **No Tokio dependency.** Phase 1 has no asynchronous I/O that needs it.
8. **`platform/` instead of `windows/`**, to avoid clashing with the `windows` crate.
9. **The island shows, it does not remember.** The native side owns the facts
   (volume, media, timer). One pure function, `islandMode` in
   `src/utils/island.ts`, picks what to show: expanded, then short news (volume,
   microphone, battery), then a finished timer, playing music, a running timer,
   recently paused music, idle. When news times out, whatever is still going on
   is simply what remains, so nothing has to be restored.
10. **One thread each for audio and media.** Windows calls back on its own
    threads, where blocking is not allowed, so callbacks only post a message.
    Every wait on a player has a time limit.
11. **The timer runs natively**, so it is exact while the dock is hidden. The UI
    predicts the seconds in between and redraws once a second.
12. **The visualiser shows real loudness** from the Windows output meter. The
    meter is read only while the bars are on screen and something is playing.

## Phases

1. **Functional foundation**: dock, applications, pins, tray, preferences.
2. **Dynamic Island**: volume, media, timer, state machine.
3. **Desktop integration**: previews, launcher, widgets, fullscreen, multi-monitor.
4. **Customisation**: settings window, themes, accent colours.
5. **Production**: profiling, leak tests, accessibility, installer, release docs.

Each phase is tested and reviewed before the next begins. Progress: `TASKS.md`.
