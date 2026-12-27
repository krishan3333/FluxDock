import { invoke } from "@tauri-apps/api/core";
import type { Clip } from "../types/ipc";

/** Typed wrappers around the clipboard history's commands. */
export const clipboard = {
  clips: () => invoke<Clip[]>("clips"),
  picture: (id: number) => invoke<ArrayBuffer>("clip_picture", { id }),
  /** Also gives the keyboard back. Answers whether it was pasted. */
  use: (id: number, paste: boolean) => invoke<boolean>("use_clip", { id, paste }),
  setPinned: (id: number, pinned: boolean) => invoke<void>("pin_clip", { id, pinned }),
  remove: (id: number) => invoke<void>("remove_clip", { id }),
  /** Keeps the pinned ones. */
  clear: () => invoke<void>("clear_clips"),
};
