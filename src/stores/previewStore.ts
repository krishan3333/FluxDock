import { create } from "zustand";
import { on } from "../services/dock";

/** Long enough not to appear while the pointer is only passing by. */
const OPEN_DELAY = 420;
/** Time to cross the gap between the dock and the panel. */
const CLOSE_DELAY = 260;

interface PreviewStore {
  /** The application whose windows are shown, and the middle of its icon. */
  preview: { appId: string; anchor: number } | null;
}

export const usePreviewStore = create<PreviewStore>()(() => ({ preview: null }));

const { getState, setState } = usePreviewStore;
let pending: ReturnType<typeof setTimeout> | undefined;

function later(delay: number, preview: PreviewStore["preview"]) {
  clearTimeout(pending);
  pending = setTimeout(() => setState({ preview }), delay);
}

export function hoverApp(appId: string, anchor: number) {
  // Once a panel is open, moving along the dock switches it at once.
  later(getState().preview ? 40 : OPEN_DELAY, { appId, anchor });
}

/** Without waiting, as after a click. */
export function showPreview(appId: string, anchor: number) {
  clearTimeout(pending);
  setState({ preview: { appId, anchor } });
}

/** The pointer is on the panel, so it stays. */
export function keepPreview() {
  clearTimeout(pending);
}

export function leavePreview() {
  clearTimeout(pending);
  if (getState().preview) later(CLOSE_DELAY, null);
}

export function dismissPreview() {
  clearTimeout(pending);
  if (getState().preview) setState({ preview: null });
}

export async function connectPreviews(): Promise<void> {
  await Promise.all([
    on("dock:pointer-left", leavePreview),
    on("dock:pressed-outside", dismissPreview),
    on("dock:visibility", (visible) => {
      if (!visible) dismissPreview();
    }),
  ]);
}
