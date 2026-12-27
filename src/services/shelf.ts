import { invoke } from "@tauri-apps/api/core";
import type { ShelfItem } from "../types/ipc";

/** Typed wrappers around the file shelf's commands. The files stay where they are. */
export const shelf = {
  /** Looks whether they are still there. */
  items: () => invoke<ShelfItem[]>("shelf"),
  open: (id: number) => invoke<void>("open_shelved", { id }),
  showInFolder: (id: number) => invoke<void>("show_shelved", { id }),
  /** One of them, or all. Answers how many were missing. */
  copy: (id: number | null) => invoke<number>("copy_shelved", { id }),
  /** Forgets one of them, or all. */
  remove: (id: number | null) => invoke<void>("remove_shelved", { id }),
};
