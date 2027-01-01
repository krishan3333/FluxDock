import { create } from "zustand";
import { on } from "../services/dock";
import { files } from "../services/files";
import type { FilePreview } from "../types/ipc";
import { closeLauncher, openLauncher, useLauncherStore } from "./launcherStore";

interface FilePreviewStore {
  /** `null` when nothing was selected. */
  preview: FilePreview | null;
}

export const useFilePreviewStore = create<FilePreviewStore>()(() => ({ preview: null }));

const { getState, setState } = useFilePreviewStore;

async function toggle() {
  const { open, view } = useLauncherStore.getState();
  if (open && view === "preview") return closeLauncher();
  try {
    // Asked before the keyboard moves here: it is about the window in front.
    setState({ preview: await files.selected() });
    openLauncher("preview");
  } catch (error) {
    console.error("Could not read the selection", error);
  }
}

/** Goes on to the next file in the same folder. */
export async function stepFile(step: number) {
  const { preview } = getState();
  if (!preview) return;
  try {
    const next = await files.nearby(preview.file.id, step);
    // Another one may have been chosen in the meantime.
    if (getState().preview !== preview) return;
    setState({ preview: next });
    useLauncherStore.setState({ problem: null }); // It was about the other file.
  } catch (error) {
    useLauncherStore.setState({ problem: String(error) });
  }
}

export async function connectFilePreview(): Promise<void> {
  await on("preview:toggle", () => void toggle());
}
