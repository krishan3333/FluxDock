import { create } from "zustand";
import { clipboard } from "../services/clipboard";
import { on } from "../services/dock";
import { files } from "../services/files";
import type { Clip } from "../types/ipc";
import { launcherClosed, useLauncherStore } from "./launcherStore";

/** Latest first. */
export const useClipboardStore = create<{ clips: Clip[] }>()(() => ({ clips: [] }));

function attempt(action: Promise<unknown>, problem: string) {
  action.catch((error: unknown) => {
    console.error("Clipboard action failed", error);
    useLauncherStore.setState({ problem });
  });
}

/** Copies one again, and pastes it where the user was typing. */
export function pickClip(id: number, paste: boolean) {
  attempt(
    clipboard.use(id, paste).then(launcherClosed),
    "Another program is using the clipboard. Try again",
  );
}

export const pinClip = ({ id, pinned }: Clip) =>
  attempt(clipboard.setPinned(id, !pinned), "The pin could not be saved");
export const removeClip = (id: number) => attempt(clipboard.remove(id), "That could not be removed");
export const clearClips = () => attempt(clipboard.clear(), "The history could not be cleared");

/** Drags files or a picture into another program for as long as the mouse button is down. */
export const dragClip = (id: number) => attempt(files.dragClip(id), "That could not be dragged. The files may be gone");

/** Subscribes before reading the initial state so no change can be missed. */
export async function connectClipboard(): Promise<void> {
  await on("clipboard:clips", (clips) => useClipboardStore.setState({ clips }));
  useClipboardStore.setState({ clips: await clipboard.clips() });
}
