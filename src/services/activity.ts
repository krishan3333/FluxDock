import { invoke } from "@tauri-apps/api/core";
import type { Activity, Drive } from "../types/ipc";

/** Typed wrappers around the commands of the activity page. */
export const activity = {
  /** Measures since the last time. `stop` lets go of what that needs. */
  read: () => invoke<Activity>("activity"),
  stop: () => invoke<void>("stop_activity"),
  /** Asks its windows to close, unless it has none or `force` is given. */
  end: (id: string, force: boolean) => invoke<"asked" | "ended">("end_program", { id, force }),
  drives: () => invoke<Drive[]>("drives"),
  openDrive: (letter: string) => invoke<void>("open_drive", { letter }),
};
