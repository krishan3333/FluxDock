import { invoke } from "@tauri-apps/api/core";

/** Windows' Recycle Bin. */
export const bin = {
  full: () => invoke<boolean>("bin_full"),
  icon: (full: boolean) => invoke<ArrayBuffer>("bin_icon", { full }),
  open: () => invoke<void>("open_bin"),
  /** Windows asks first. */
  empty: () => invoke<void>("empty_bin"),
};
