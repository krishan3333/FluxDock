import { invoke } from "@tauri-apps/api/core";
import type { LauncherState, OpenWindow } from "../types/ipc";

/** Typed wrappers around the launcher's commands. */
export const launcher = {
  state: () => invoke<LauncherState>("launcher_state"),
  /** Identifiers of those installed lately, latest first. */
  newApps: () => invoke<string[]>("new_apps"),
  openWindows: () => invoke<OpenWindow[]>("open_windows"),
  /** Whether Alt, Ctrl or the Windows key is still down. */
  shortcutHeld: () => invoke<boolean>("shortcut_held"),
  userPicture: () => invoke<ArrayBuffer>("user_picture"),
};
