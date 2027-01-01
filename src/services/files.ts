import { invoke } from "@tauri-apps/api/core";
import type { Landing } from "../types/ipc";

/** Files that are dragged onto the dock, or out of it. */
export const files = {
  /** Says what the files with this ticket were dropped on. */
  finishDrop: (ticket: number, landing: Landing) => invoke<void>("finish_drop", { ticket, landing }),
  /** One of the shelf, or all. Only while the mouse button is down; ends when it is let go. */
  dragShelved: (id: number | null) => invoke<void>("drag_shelved", { id }),
  /** Files or a picture from the clipboard history. */
  dragClip: (id: number) => invoke<void>("drag_clip", { id }),
};
