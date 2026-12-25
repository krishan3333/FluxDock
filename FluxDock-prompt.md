You are a senior Windows desktop application engineer, Rust developer,
UI/UX designer and performance optimisation expert.

Your task is to design and develop a production-quality Windows 11
desktop customisation application called "FluxDock".

FluxDock is a lightweight, modern, floating taskbar and dynamic
widget system that enhances the Windows desktop experience.

The visual inspiration comes from macOS Dock, Apple Dynamic Island,
Windows Fluent Design, glassmorphism and the attached reference video.

Create an original visual identity with premium animations, native
Windows integration and minimal resource consumption.

==================================================
1. TECHNOLOGY STACK
==================================================

Use the following technologies:

- Tauri 2
- Rust
- React
- TypeScript
- Vite
- Tailwind CSS
- Motion for React (Framer Motion)
- Zustand for state management
- Lucide React for interface icons
- windows-rs for native Windows APIs
- Tauri Store or JSON for persistent preferences
- Tokio where asynchronous operations are necessary

Target platform:
- Windows 11
- x86_64
- High refresh rate displays
- Multiple display resolutions and DPI scaling

Do not use Electron.
Do not introduce unnecessary dependencies.
Do not use a remote backend.
The core application must work completely offline.

==================================================
2. APPLICATION CONCEPT
==================================================

Build a floating, modular taskbar positioned near the bottom
centre of the Windows desktop.

The taskbar should consist of independent floating capsules
with small gaps between them.

The general layout should be:

LEFT SECTION
- CPU usage
- RAM usage
- Mini performance graph

SYSTEM SECTION
- Weather (optional)
- Wi-Fi status
- Volume
- Battery percentage
- Date and time

CENTRE SECTION
- Dynamic Island
- Music playback
- Volume indicator
- Focus timer
- Contextual notifications

RIGHT SECTION
- Custom application launcher
- Pinned applications
- Running applications
- Active application indicators
- Settings button

Each section must be independently configurable.

The dock should automatically adjust its width according
to the visible content.

==================================================
3. UI AND DESIGN LANGUAGE
==================================================

Create a premium desktop interface with the following style:

- Floating glass-like capsules
- Translucent backgrounds
- Native Windows backdrop effects where supported
- Subtle gradient borders
- Soft ambient shadows
- Rounded corners
- Minimal typography
- Clean spacing
- Smooth transitions
- Adaptive dark and light themes
- Original visual identity

Suggested design tokens:

Background: rgba(20, 20, 28, 0.75)
Border: rgba(255, 255, 255, 0.12)
Primary accent: #A78BFA
Secondary accent: #818CF8
Primary text: #F5F5F7
Secondary text: #A1A1AA

Dock height: 56px
Application icon size: 32px
Hovered icon size: 42px
Capsule radius: 24-28px
Spacing between capsules: 8px
Bottom screen margin: 12px

Use Segoe UI Variable as the primary font.

Implement real desktop backdrop effects through supported
Windows APIs where possible. CSS backdrop-filter alone
must not be assumed to blur the desktop behind a WebView.

Provide a visually attractive fallback if native blur
is unavailable.

Avoid:
- Excessive gradients
- Excessive neon effects
- Generic dashboard designs
- Oversized typography
- Unnecessary text
- Generic AI-generated UI
- Fake functionality

The application should feel like an integrated part
of a premium operating system.

==================================================
4. FLOATING DOCK
==================================================

Create a real native desktop dock.

Requirements:

- Transparent window
- Borderless window
- No standard title bar
- No standard window controls
- No unnecessary taskbar entry
- Configurable always-on-top behaviour
- Bottom-centre positioning
- Automatic width adjustment
- Correct DPI scaling
- Rounded visual appearance
- Non-interactive transparent regions should not
  block desktop mouse interactions

Application functionality:

- Detect currently running applications
- Display actual application icons
- Launch installed applications
- Pin and unpin applications
- Reorder icons using drag and drop
- Minimise applications
- Restore applications
- Switch between application windows
- Display active application indicators
- Group multiple windows belonging to one application
- Provide right-click context menus
- Persist pinned applications and their order

Use native Windows APIs through Rust.

Consider:
- EnumWindows
- GetWindowTextW
- GetForegroundWindow
- ShowWindow
- SetForegroundWindow
- SetWinEventHook
- ShellExecuteExW

Handle Windows foreground activation restrictions correctly.

Filter out irrelevant background windows, invisible
windows and internal application windows.

==================================================
5. DYNAMIC ISLAND
==================================================

Create a central expandable pill that reacts to
system activities.

Implement a state-driven architecture.

Supported states:

1. Idle
2. Music playing
3. Volume changed
4. Microphone muted
5. Focus timer
6. Battery notification
7. Expanded controls

The island should smoothly morph between different
widths, heights, layouts and content.

Music mode:
- Album artwork
- Song title
- Artist name
- Animated audio visualiser
- Play and pause
- Previous and next track
- Playback progress

Use Windows Global System Media Transport Controls
for supported media applications.

Volume mode:
- Detect actual system volume changes
- Display animated volume slider
- Display percentage
- Support mute and unmute
- Automatically return to the previous state

Timer mode:
- Start timer
- Pause timer
- Resume timer
- Reset timer
- Circular progress indicator
- Custom timer duration

Implement a priority system so temporary events,
such as volume changes, do not permanently replace
ongoing music or timer states.

Do not display permanent mock music or system data.

==================================================
6. ANIMATION SYSTEM
==================================================

Animations are a core product feature.

Implement:

- Spring-based icon magnification
- Neighbouring icon displacement
- Smooth capsule resizing
- Dynamic Island morphing
- Animated application indicators
- Smooth opening and closing menus
- Staggered application launcher animations
- Subtle hover effects
- Press feedback
- Smooth drag and drop
- Animated widget transitions

Suggested spring configuration:

stiffness: 350
damping: 28
mass: 0.8

Tune values based on actual visual performance.

Prioritise transforms and opacity.
Avoid unnecessary layout recalculations.
Avoid unnecessary React re-renders.
Stop animations when the interface is hidden.
Respect Windows reduced-motion preferences.

Aim for smooth rendering on 60Hz, 120Hz,
144Hz and 165Hz monitors.

==================================================
7. LIVE WINDOW PREVIEWS
==================================================

When hovering over a running application,
display a floating preview panel above the dock.

Features:

- Live window thumbnails
- Window titles
- Application icons
- Multiple window previews
- Close window button
- Click to activate a window
- Smooth entrance and exit animation
- Hover delay to prevent accidental activation

Investigate and use native DWM thumbnail APIs:

- DwmRegisterThumbnail
- DwmUpdateThumbnailProperties
- DwmUnregisterThumbnail

Use a dedicated native preview window if necessary.

Do not continuously capture desktop screenshots.

Provide a graceful fallback for protected content,
minimised windows and unsupported applications.

==================================================
8. CUSTOM APPLICATION LAUNCHER
==================================================

Create a floating application launcher that opens
above the dock.

Include:

- Search bar
- Installed application discovery
- Pinned applications
- Recently launched applications
- Application grid
- Keyboard navigation
- Fuzzy search
- Settings shortcut
- User profile section

Discover applications using Windows Start Menu
shortcuts and appropriate Windows shell APIs.

Allow the launcher to open using a configurable
global keyboard shortcut.

Close it when the user clicks outside or presses Escape.

==================================================
9. SYSTEM WIDGETS
==================================================

Implement modular widgets for:

- CPU usage
- RAM usage
- Battery percentage
- Charging status
- Network connectivity
- System volume
- Current date
- Current time

Use real system information.

Use the sysinfo crate or native Windows APIs
where appropriate.

Avoid aggressive polling.

System widgets should be individually enabled,
disabled and reordered through settings.

==================================================
10. SETTINGS APPLICATION
==================================================

Create a separate settings window with a premium,
minimal interface.

Settings categories:

GENERAL
- Launch on startup
- Dock positioning
- Auto-hide
- Always on top
- Fullscreen application behaviour

APPEARANCE
- Dark mode
- Light mode
- System theme
- Accent colour
- Transparency
- Blur intensity where supported
- Corner radius
- Dock size
- Icon size
- Bottom margin

ANIMATIONS
- Animation speed
- Spring intensity
- Icon magnification
- Reduced motion

WIDGETS
- Enable or disable widgets
- Reorder widgets
- Configure Dynamic Island

APPLICATIONS
- Manage pinned applications
- Exclude applications
- Configure window grouping

ADVANCED
- Performance mode
- Reset settings
- View application logs
- Quit application

All settings must persist between application launches.

==================================================
11. NATIVE WINDOWS BEHAVIOUR
==================================================

The application must behave like a reliable
Windows desktop utility.

Implement:

- System tray icon
- Open settings from system tray
- Restart dock
- Quit application
- Single-instance application behaviour
- Optional launch on startup
- Display resolution change detection
- DPI change handling
- Fullscreen application detection
- Automatic hiding during fullscreen games
- Recovery after Windows Explorer restarts

Do not permanently modify Windows Explorer.
Do not terminate explorer.exe.
Do not inject code into other processes.
Do not replace the Windows shell.
Do not require administrator privileges for
normal functionality.

Keep the original Windows taskbar intact.

Start in a coexistence mode with the native taskbar.

Provide instructions for optional native taskbar
auto-hide and investigate supported AppBar APIs
for reserving desktop space.

Ensure the desktop remains usable if FluxDock
crashes or exits.

==================================================
12. PERFORMANCE REQUIREMENTS
==================================================

Performance is a primary engineering requirement.

Target benchmarks:

- Idle CPU below 0.5%
- Idle RAM below 100 MB where achievable
- Startup time below 2 seconds
- Minimal idle GPU consumption
- Smooth animation frame pacing
- Minimal executable and installer sizes

Treat these as measurable targets, not guarantees.

Measure the complete application including
associated WebView2 processes.

Use:

- Event-driven architecture
- Efficient Rust-to-React communication
- Cached application icons
- Lazy-loaded components
- Debounced event handling
- Memoised components
- Appropriate system update intervals
- Proper resource cleanup

Avoid:

- Continuous high-frequency polling
- Unnecessary background animation loops
- Excessive IPC calls
- Memory leaks
- Unnecessary dependencies
- Repeated filesystem scanning

==================================================
13. PROJECT ARCHITECTURE
==================================================

Use a clean modular architecture similar to:

src/
  components/
    dock/
    dynamic-island/
    launcher/
    previews/
    widgets/
    settings/
    common/
  hooks/
  stores/
  services/
  animations/
  types/
  styles/
  utils/
  App.tsx
  main.tsx

src-tauri/
  src/
    commands/
    windows/
    dock/
    applications/
    media/
    audio/
    system/
    events/
    settings/
    tray/
    utils/
    lib.rs
    main.rs
  capabilities/
  Cargo.toml
  tauri.conf.json

Keep platform-specific Windows code isolated
from application business logic.

Use strongly typed IPC communication.

Define shared data structures for applications,
windows, media, system metrics and preferences.

Use minimal Tauri permissions and capabilities.

==================================================
14. DEVELOPMENT PHASES
==================================================

Do not attempt to implement everything at once.

PHASE 1 — FUNCTIONAL FOUNDATION

- Initialise the complete project
- Configure Tauri, React, TypeScript and Tailwind
- Create transparent desktop window
- Implement floating glass dock
- Implement application detection
- Display real application icons
- Launch and switch applications
- Implement pinned applications
- Implement hover magnification
- Add system tray with quit functionality
- Persist basic preferences

PHASE 2 — DYNAMIC ISLAND

- Expandable animated pill
- Real system volume controls
- Music integration
- Timer
- State transition system

PHASE 3 — DESKTOP INTEGRATION

- Live window previews
- Application launcher
- System widgets
- Fullscreen detection
- Multi-monitor support

PHASE 4 — CUSTOMISATION

- Settings window
- Adaptive themes
- Wallpaper-based accent colours
- Widget configuration
- Animation configuration

PHASE 5 — PRODUCTION

- Performance profiling
- Memory leak testing
- Error handling
- Accessibility
- Installer generation
- Compatibility testing
- Release documentation

==================================================
15. DEVELOPMENT RULES
==================================================

Before writing code:

1. Inspect the current workspace.
2. Check installed development prerequisites.
3. Verify compatible package versions using
   current official documentation.
4. Explain the proposed architecture briefly.
5. Create a development plan in PLAN.md.
6. Create a progress tracker in TASKS.md.
7. Begin implementing Phase 1 immediately.

During implementation:

- Write actual working code.
- Do not provide pseudocode instead of implementation.
- Do not create a browser-only simulation.
- Do not leave core features as placeholders.
- Do not hardcode fake running applications.
- Do not claim native integration works without testing.
- Use stable and maintained dependencies.
- Follow Rust and TypeScript best practices.
- Handle errors gracefully.
- Document important architectural decisions.
- Keep files modular and maintainable.
- Fix compilation errors before proceeding.
- Preserve existing working functionality.

Run appropriate verification commands:

- npm run build
- cargo check
- cargo fmt
- cargo clippy
- cargo test
- npm run tauri dev

Test native behaviour on Windows whenever possible.

At the end of Phase 1, provide:

- Implemented features
- Project structure
- Commands to run the application
- Testing results
- Known limitations
- Remaining tasks
- Recommended next development phase

IMPORTANT:

Start by implementing ONLY PHASE 1.

Phase 1 must result in a real, visually polished,
functional floating Windows dock that I can launch
and use on my desktop.

Prioritise visual quality, responsiveness, stability
and real native functionality.

Do not proceed to Phase 2 until Phase 1 is complete,
tested and reviewed.

Begin now.