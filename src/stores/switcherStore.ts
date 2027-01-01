import { create } from "zustand";
import { dock, on } from "../services/dock";
import { launcher } from "../services/launcher";
import type { OpenWindow } from "../types/ipc";
import { useDockStore } from "./dockStore";
import { closeLauncher, openLauncher, useLauncherStore } from "./launcherStore";

/** How often to look whether the keys were let go. */
const POLL_MS = 40;

interface SwitcherStore {
  windows: OpenWindow[];
  index: number;
}

export const useSwitcherStore = create<SwitcherStore>()(() => ({ windows: [], index: 0 }));

const { getState, setState } = useSwitcherStore;

const isOpen = () => {
  const { open, view } = useLauncherStore.getState();
  return open && view === "switcher";
};

/** Steps asked for while the list was still being read. */
let waiting: number | null = null;

export function stepWindow(by: number) {
  const { windows, index } = getState();
  if (windows.length) setState({ index: (index + by + windows.length) % windows.length });
}

export const chooseWindow = (index: number) => setState({ index });

/** Brings the chosen window forward and closes the switcher. */
export async function switchToChosen() {
  const window = getState().windows[getState().index];
  try {
    // While FluxDock still has the keyboard, so that it may pass it on.
    if (window) await dock.focusWindow(window.handle);
  } catch (error) {
    console.error("Could not switch to a window", error);
  }
  closeLauncher(!window);
}

export function closeChosen() {
  const { windows, index } = getState();
  const window = windows[index];
  if (!window) return;
  dock.closeWindow(window.handle).catch((error: unknown) => console.error("Could not close a window", error));
  const left = windows.filter((other) => other !== window);
  setState({ windows: left, index: Math.min(index, Math.max(0, left.length - 1)) });
  if (left.length === 0) closeLauncher();
}

/** The keys were let go: that is the choice. */
async function chooseWhenReleased() {
  while (isOpen()) {
    await new Promise((resolve) => setTimeout(resolve, POLL_MS));
    if (isOpen() && !(await launcher.shortcutHeld())) {
      if (isOpen()) await switchToChosen();
      return;
    }
  }
}

async function next() {
  if (waiting !== null) return void waiting++;
  if (isOpen()) return stepWindow(1);
  waiting = 0;
  try {
    const [windows, held] = await Promise.all([launcher.openWindows(), launcher.shortcutHeld()]);
    if (windows.length === 0) return;
    // The first one is where the user is now, unless that is the desktop.
    const first = windows[0]?.active ? 1 : 0;
    setState({ windows, index: (first + waiting) % windows.length });
    // A short press goes straight to the other window. A single key, such as
    // F9, cannot be held, so the switcher stays open for that.
    const single = !useDockStore.getState().preferences.switcherShortcut.includes("+");
    if (!held && !single) return await switchToChosen();
    openLauncher("switcher");
    if (held) void chooseWhenReleased();
  } catch (error) {
    console.error("Could not list the windows", error);
  } finally {
    waiting = null;
  }
}

export async function connectSwitcher(): Promise<void> {
  await on("switcher:next", () => void next());
}
