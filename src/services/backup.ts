import { invoke } from "@tauri-apps/api/core";
import type { ChosenBackup } from "../types/ipc";

/** Typed wrappers around the commands of backups. Each shows a dialog of Windows. */
export const backup = {
  /** The name of the new file; `null` if the user changed their mind. */
  export: () => invoke<string | null>("export_backup"),
  /** Checks a backup without using it yet. */
  choose: () => invoke<ChosenBackup | null>("choose_backup"),
  /** Uses the chosen one and restarts the dock. */
  restore: () => invoke<void>("restore_backup"),
};
