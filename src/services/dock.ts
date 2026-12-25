import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  Battery,
  DockPreferences,
  DockSnapshot,
  DockState,
  FocusTimer,
  Media,
  Region,
  Volume,
} from "../types/ipc";

/** Typed wrappers around the dock's own commands. */
export const dock = {
  state: () => invoke<DockState>("dock_state"),
  ready: () => invoke<void>("dock_ready"),
  setRegions: (regions: Region[]) => invoke<void>("set_dock_regions", { regions }),
  icon: (id: string) => invoke<ArrayBuffer>("app_icon", { id }),
  activate: (id: string) => invoke<void>("activate_app", { id }),
  launch: (id: string) => invoke<void>("launch_app", { id }),
  closeAll: (id: string) => invoke<void>("close_app", { id }),
  focusWindow: (handle: number) => invoke<void>("focus_window", { handle }),
  closeWindow: (handle: number) => invoke<void>("close_window", { handle }),
  setPinned: (id: string, pinned: boolean) => invoke<void>("set_pinned", { id, pinned }),
  reorderPins: (ids: string[]) => invoke<void>("reorder_pins", { ids }),
  setPreferences: (preferences: DockPreferences) =>
    invoke<void>("set_preferences", { preferences }),
  restart: () => invoke<void>("restart_app"),
  quit: () => invoke<void>("quit_app"),
};

interface DockEvents {
  "dock:snapshot": DockSnapshot;
  "dock:preferences": DockPreferences;
  "dock:backdrop": boolean;
  /** The cursor left every capsule; the WebView may not see this itself. */
  "dock:pointer-left": null;
  /** A mouse button went down somewhere outside the dock. */
  "dock:pressed-outside": null;
  "dock:visibility": boolean;
  "island:volume": Volume | null;
  "island:microphone": boolean | null;
  "island:media": Media | null;
  "island:timer": FocusTimer;
  /** Sent only when the charger or a warning level changes. */
  "island:battery": Battery;
  /** Output loudness from 0 to 1, while a visualiser asks for it. */
  "island:level": number;
}

export function on<K extends keyof DockEvents>(
  event: K,
  handler: (payload: DockEvents[K]) => void,
): Promise<UnlistenFn> {
  return listen<DockEvents[K]>(event, ({ payload }) => handler(payload));
}
