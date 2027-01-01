import { invoke } from "@tauri-apps/api/core";
import type { Notes } from "../types/ipc";

let last: Promise<unknown> = Promise.resolve();

/** One after the other, so that an older text never arrives last. */
function inOrder<T>(action: () => Promise<T>): Promise<T> {
  const next = last.then(action, action);
  last = next;
  return next;
}

/** Typed wrappers around the commands of the notes. */
export const notes = {
  list: () => inOrder(() => invoke<Notes | null>("notes")),
  /** A note with nothing in it is forgotten. */
  write: (id: number, text: string) => inOrder(() => invoke<Notes>("write_note", { id, text })),
  remove: (id: number) => inOrder(() => invoke<Notes>("remove_note", { id })),
  /** Brings back the one that was deleted last. */
  restore: () => inOrder(() => invoke<Notes>("restore_note")),
};
