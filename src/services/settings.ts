import { invoke } from "@tauri-apps/api/core";
import type { PreferenceSnapshot, SettingsState } from "../types/ipc";

/** What only the settings window may ask for. */
export const settings = {
  state: () => invoke<SettingsState>("settings_state"),
  /** Shows the window, now that there is something to see. */
  ready: () => invoke<void>("settings_ready"),
  setLaunchOnStartup: (enabled: boolean) => invoke<void>("set_launch_on_startup", { enabled }),
  reset: () => invoke<PreferenceSnapshot>("reset_preferences"),
  /** Starts rearranging, in the dock itself. */
  editDock: () => invoke<void>("edit_dock"),
  openLog: () => invoke<void>("open_log"),
};
