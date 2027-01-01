import { invoke } from "@tauri-apps/api/core";
import type { FilePreview, FoundFile } from "../types/ipc";

/** Typed wrappers around finding and previewing files. */
export const files = {
  /** By name, or the one at a path that was typed. */
  find: (query: string) => invoke<FoundFile[]>("find_files", { query }),
  recent: () => invoke<FoundFile[]>("recent_files"),
  open: (id: number) => invoke<void>("open_found", { id }),
  /** Opens its folder, with it selected. */
  show: (id: number) => invoke<void>("show_found", { id }),
  /** What is selected in File Explorer, while that is in front. */
  selected: () => invoke<FilePreview | null>("selected_file"),
  /** The one `step` further in its folder, by name. */
  nearby: (id: number, step: number) => invoke<FilePreview>("nearby_file", { id, step }),
  /** A PNG. Fails for files that only have an icon. */
  picture: (id: number) => invoke<ArrayBuffer>("preview_picture", { id }),
};
