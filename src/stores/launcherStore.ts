import { create } from "zustand";
import { dock, on } from "../services/dock";
import { launcher } from "../services/launcher";
import type { HubTab, LauncherApp, ShortcutsReady } from "../types/ipc";
import { useDockStore } from "./dockStore";
import { useIslandStore } from "./islandStore";
import { dismissPreview } from "./previewStore";

export type LauncherView = "search" | "clipboard" | "hub" | "switcher" | "preview";

interface LauncherStore extends ShortcutsReady {
  open: boolean;
  view: LauncherView;
  /** The page of the hub that was open last; `null` for the first one. */
  tab: HubTab | null;
  /** The dock itself has the keyboard, after F6 in the launcher. */
  dockFocused: boolean;
  /** `null` until the first list arrives. */
  apps: LauncherApp[] | null;
  recent: string[];
  userName: string;
  picture: string | null;
  /** Something worth telling, such as an application that would not start. */
  problem: string | null;
}

export const useLauncherStore = create<LauncherStore>()(() => ({
  open: false,
  view: "search",
  tab: null,
  dockFocused: false,
  apps: null,
  recent: [],
  userName: "",
  picture: null,
  shortcutReady: true,
  clipboardShortcutReady: true,
  hubShortcutReady: true,
  switcherShortcutReady: true,
  previewShortcutReady: true,
  problem: null,
}));

const { getState, setState } = useLauncherStore;

function report(action: Promise<void>) {
  action.catch((error: unknown) => console.error("Launcher action failed", error));
}

export function openLauncher(view: LauncherView = "search") {
  const before = getState();
  // Changing between them keeps the keyboard.
  if (before.open) {
    setState({ view, problem: null });
    if (listsApps(view) && !listsApps(before.view)) loadApps();
    return;
  }
  borrowed = false; // The launcher takes it over.
  dismissPreview();
  useDockStore.getState().closeMenu();
  useIslandStore.getState().setExpanded(false);
  setState({ open: true, view, dockFocused: false, problem: null });
  report(dock.takeFocus());
  if (listsApps(view)) loadApps();
}

/** The others show windows and files. */
const listsApps = (view: LauncherView) => view !== "switcher" && view !== "preview";

function loadApps() {
  launcher
    .state()
    .then(setState)
    .catch((error: unknown) => {
      console.error("Could not list the applications", error);
      setState({ apps: [], problem: "Your applications could not be listed" });
    });
  if (getState().picture === null) void loadPicture();
}

/** Returns the keyboard to the application that had it, unless told not to. */
export function closeLauncher(giveBack = true) {
  if (!getState().open) return;
  setState({ open: false });
  report(dock.releaseFocus(giveBack));
}

/** Moves the keyboard from the launcher to the dock's own buttons. */
export function focusDock() {
  if (getState().open) setState({ open: false, dockFocused: true });
}

export function leaveDock(giveBack = true) {
  if (!getState().dockFocused) return;
  setState({ dockFocused: false });
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
  report(dock.releaseFocus(giveBack));
}

/** A card with something to type in has the keyboard. */
let borrowed = false;

export function borrowKeyboard() {
  if (borrowed || getState().open || getState().dockFocused) return;
  borrowed = true;
  report(dock.takeFocus());
}

export function returnKeyboard(giveBack = true) {
  if (!borrowed) return;
  borrowed = false;
  report(dock.releaseFocus(giveBack));
}

/** Someone else has the keyboard, or nobody can see the dock. */
function loseFocus() {
  returnKeyboard(false);
  closeLauncher(false);
  leaveDock(false);
}

/** The keyboard has been given back already. */
export function launcherClosed() {
  setState({ open: false });
}

const isOpen = (view: LauncherView) => getState().open && getState().view === view;

function toggle(view: LauncherView) {
  if (isOpen(view)) closeLauncher();
  else openLauncher(view);
}

/** Opens the hub, on the page that was open last unless told otherwise. */
export function openHub(tab?: HubTab) {
  const { hiddenTabs } = useDockStore.getState().preferences;
  const last = getState().tab;
  setState({ tab: tab ?? (last && hiddenTabs?.includes(last) ? null : last) });
  openLauncher("hub");
}

export const toggleHub = () => (isOpen("hub") ? closeLauncher() : openHub());
export const toggleLauncher = () => toggle("search");
export const toggleClipboard = () => toggle("clipboard");

export async function launchFromLauncher(app: LauncherApp, elevated = false) {
  try {
    // While FluxDock still has the keyboard, so that Windows lets the new
    // application take it over.
    await dock.launch(app.id, elevated);
    closeLauncher(false);
  } catch (error) {
    console.error("Could not open", app.name, error);
    setState({ problem: `${app.name} could not be opened` });
  }
}

async function loadPicture() {
  try {
    const bytes = await launcher.userPicture();
    if (bytes.byteLength > 0) setState({ picture: URL.createObjectURL(new Blob([bytes])) });
  } catch (error) {
    console.warn("Could not load the account picture", error);
  }
}

export async function connectLauncher(): Promise<void> {
  await Promise.all([
    on("launcher:toggle", toggleLauncher),
    on("hub:toggle", toggleHub),
    on("dock:app-number", (number) => {
      const app = useDockStore.getState().apps[number - 1];
      if (app) report(dock.activate(app.id));
    }),
    on("clipboard:toggle", toggleClipboard),
    on("launcher:close", loseFocus),
    on("launcher:apps", (apps) => setState({ apps })),
    on("dock:pressed-outside", loseFocus),
    on("dock:visibility", (visible) => {
      if (!visible) loseFocus();
    }),
  ]);
}
