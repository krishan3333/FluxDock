import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  Battery,
  Clip,
  ClockFormat,
  Converting,
  Display,
  DockPreferences,
  DockSnapshot,
  DockState,
  FocusTimer,
  InUse,
  Language,
  LauncherApp,
  Media,
  Metrics,
  Network,
  NetworkSpeed,
  News,
  Notices,
  Place,
  PowerAction,
  PreferenceSnapshot,
  Preview,
  Region,
  Screenshot,
  ShelfItem,
  Size,
  SoonEvent,
  Surroundings,
  SystemPage,
  Todos,
  Volume,
  WeatherView,
} from "../types/ipc";

/** Typed wrappers around the dock's own commands. */
export const dock = {
  state: () => invoke<DockState>("dock_state"),
  ready: () => invoke<void>("dock_ready"),
  /** `near` is where the pointer keeps an auto-hiding dock out. */
  setRegions: (regions: Region[], near: Region | null) =>
    invoke<void>("set_dock_regions", { regions, near }),
  icon: (id: string) => invoke<ArrayBuffer>("app_icon", { id }),
  activate: (id: string) => invoke<void>("activate_app", { id }),
  /** Opens another window, `elevated` as administrator. */
  launch: (id: string, elevated = false) => invoke<void>("launch_app", { id, elevated }),
  closeAll: (id: string) => invoke<void>("close_app", { id }),
  focusWindow: (handle: number) => invoke<void>("focus_window", { handle }),
  closeWindow: (handle: number) => invoke<void>("close_window", { handle }),
  setPinned: (id: string, pinned: boolean) => invoke<void>("set_pinned", { id, pinned }),
  /** Icons that are not mentioned stay where they are. */
  reorderApps: (ids: string[]) => invoke<void>("reorder_apps", { ids }),
  setExcluded: (id: string, excluded: boolean) => invoke<void>("set_excluded", { id, excluded }),
  /** Changes the given fields only. */
  setPreferences: (change: Partial<DockPreferences>, revision: number) =>
    invoke<PreferenceSnapshot>("set_preferences", { change, revision }),
  openSettings: () => invoke<void>("open_settings"),
  /** The preview size of each window, or `null` where there is none. */
  previewSizes: (handles: number[]) => invoke<(Size | null)[]>("preview_sizes", { handles }),
  /** Shows exactly these live previews; an empty list hides them. */
  showPreviews: (previews: Preview[]) => invoke<void>("show_previews", { previews }),
  /** Lets the dock receive typing, which it otherwise never does. */
  takeFocus: () => invoke<void>("take_focus"),
  releaseFocus: (giveBack: boolean) => invoke<void>("release_focus", { giveBack }),
  /** Minimises everything, or brings it all back. */
  showDesktop: () => invoke<void>("show_desktop"),
  openPage: (page: SystemPage) => invoke<void>("open_page", { page }),
  power: (action: PowerAction) => invoke<void>("power", { action }),
  /** Searches somewhere, or opens a site. */
  openPlace: (place: Place, text: string) => invoke<void>("open_place", { place, text }),
  /** Opens Windows' own Snipping Tool. */
  screenshot: (kind: Screenshot) => invoke<void>("screenshot", { kind }),
  copyText: (text: string) => invoke<void>("copy_text", { text }),
  restart: () => invoke<void>("restart_app"),
  quit: () => invoke<void>("quit_app"),
};

interface DockEvents {
  /** Caps Lock, brightness, Bluetooth and Wi-Fi, as the preferences ask. */
  "island:news": News;
  "dock:snapshot": DockSnapshot;
  "dock:preferences": PreferenceSnapshot;
  "dock:backdrop": boolean;
  "dock:surroundings": Surroundings;
  /** The pointer came close to an auto-hiding dock, or went away again. */
  "dock:near": boolean;
  /** The cursor left every capsule; the WebView may not see this itself. */
  "dock:pointer-left": null;
  /** A mouse button went down somewhere outside the dock. */
  "dock:pressed-outside": null;
  "dock:visibility": boolean;
  "dock:displays": Display[];
  /** Another program holds files over the dock. Physical pixels. */
  "dock:files-over": { x: number; y: number };
  /** They were dropped or went elsewhere. */
  "dock:files-left": null;
  /** They were dropped there, and `finish_drop` waits to hear on what. Physical pixels. */
  "dock:files-dropped": { ticket: number; x: number; y: number };
  /** Whether anything is in the Recycle Bin. */
  "dock:bin": boolean;
  /** Unread notifications of each application that has any. */
  "dock:badges": Record<string, number>;
  /** Only while its widget is on screen, as is the next one. */
  "gauges:language": Language;
  "gauges:speed": NetworkSpeed;
  "shelf:items": ShelfItem[];
  /** So many of the files that were just dropped did not fit. */
  "shelf:full": number;
  /** The other program did not say which files it had. */
  "shelf:unread": null;
  /** The settings window asks to rearrange the dock. */
  "dock:edit": null;
  /** The global shortcut was pressed. */
  "launcher:toggle": null;
  /** Another application took the keyboard. */
  "launcher:close": null;
  "launcher:apps": LauncherApp[];
  /** Other global shortcuts, which the user may set. */
  "hub:toggle": null;
  "switcher:next": null;
  "preview:toggle": null;
  /** Alt+Shift and a digit from 1 to 9. */
  "dock:app-number": number;
  /** The clipboard history's global shortcut was pressed. */
  "clipboard:toggle": null;
  "clipboard:clips": Clip[];
  "todos:changed": Todos;
  /** Every two seconds while a load widget is on screen. */
  "system:metrics": Metrics;
  "system:network": Network | null;
  "system:battery": Battery;
  /** The clock jumped, or its format may have changed. */
  "system:clock": ClockFormat;
  "weather:view": WeatherView;
  "tools:converting": Converting;
  /** Another picture is on the desktop. */
  "wallpapers:changed": null;
  "island:volume": Volume | null;
  "island:microphone": boolean | null;
  "island:media": Media | null;
  "island:timer": FocusTimer;
  "island:in-use": InUse;
  "island:awake": boolean;
  "island:notifications": Notices;
  /** Sent only when the charger or a warning level changes. */
  "island:battery": Battery;
  /** Output loudness from 0 to 1, while a visualiser asks for it. */
  "island:level": number;
  /** Another program began or stopped to play. */
  "music:sources": null;
  /** Events were added, changed or removed. */
  "calendar:changed": null;
  /** An event begins soon. */
  "calendar:soon": SoonEvent;
}

export function on<K extends keyof DockEvents>(
  event: K,
  handler: (payload: DockEvents[K]) => void,
): Promise<UnlistenFn> {
  return listen<DockEvents[K]>(event, ({ payload }) => handler(payload));
}
