import { invoke } from "@tauri-apps/api/core";
import type { LauncherState } from "../types/ipc";

/** Typed wrappers around the launcher's commands. */
export const launcher = {
  state: () => invoke<LauncherState>("launcher_state"),
  userPicture: () => invoke<ArrayBuffer>("user_picture"),
};
