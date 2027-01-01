import { create } from "zustand";
import { on } from "../services/dock";
import { files } from "../services/files";
import { shelf } from "../services/shelf";
import type { ShelfItem } from "../types/ipc";
import { countFiles } from "../utils/shelf";
import { useDockStore } from "./dockStore";
import { focusDock } from "./launcherStore";

/** Files can disappear at any time. Only looked for while the card is open. */
const INTERVAL = 2_000;
/** The button must not come and go while files cross the gaps of the dock. */
const LINGER = 500;
/** Long enough to read a sentence twice. */
const NOTICE_TIME = 8_000;

interface ShelfStore {
  /** Latest first. */
  items: ShelfItem[];
  /** Another program holds files over the dock, or did a moment ago. */
  receiving: boolean;
  /** What happened last, for the open card. */
  notice: { text: string; problem: boolean } | null;
}

export const useShelfStore = create<ShelfStore>()(() => ({ items: [], receiving: false, notice: null }));

const { getState, setState } = useShelfStore;

/** The button exists only while there is a use for it. */
export const useShelfShown = () => useShelfStore(({ items, receiving }) => receiving || items.length > 0);

let silence: ReturnType<typeof setTimeout> | undefined;
function tell(text: string, problem = false) {
  clearTimeout(silence);
  setState({ notice: { text, problem } });
  silence = setTimeout(setState, NOTICE_TIME, { notice: null });
}

/** Says why it did not work, and returns whether it did. */
async function attempt(action: Promise<unknown>): Promise<boolean> {
  try {
    await action;
    return true;
  } catch (error) {
    console.error("The shelf could not do that", error);
    tell(String(error), true);
    return false;
  }
}

/** Opens a file or folder, or the folder it is in, and closes the card. */
export async function openShelved(id: number, inFolder = false) {
  setState({ notice: null });
  if (await attempt(inFolder ? shelf.showInFolder(id) : shelf.open(id))) useDockStore.getState().closeMenu();
}

export async function copyShelved(id: number | null) {
  await attempt(
    shelf.copy(id).then((missing) => {
      const rest = missing > 0 ? `. ${countFiles(missing)} missing and left out` : "";
      tell(`Copied. Paste it in any folder${rest}`);
    }),
  );
}

export async function removeShelved(id: number | null) {
  setState({ notice: null });
  await attempt(shelf.remove(id));
}

/** Drags one of them, or all, into another program for as long as the mouse button is down. */
export async function dragShelved(id: number | null) {
  setState({ notice: null });
  await attempt(files.dragShelved(id));
}

/** Opens the card above its button, or above the middle of the dock without one. */
function openCard() {
  const button =
    document.querySelector("[data-shelf-button]") ?? document.querySelector("[data-dock-options]");
  const box = button?.getBoundingClientRect();
  const anchor = box ? box.left + box.width / 2 : window.innerWidth / 2;
  useDockStore.getState().openMenu({ kind: "card", card: "shelf", anchor });
}

/** From the launcher, whose keyboard moves on into the card. */
export function openShelf() {
  useDockStore.getState().setEditing(false);
  focusDock();
  // Once the dock is drawn and has the keyboard, so that it returns there.
  requestAnimationFrame(() => requestAnimationFrame(openCard));
}

/** Keeps the list current until the returned function is called. */
export function watchShelf(): () => void {
  let timer: ReturnType<typeof setTimeout>;
  let stopped = false;
  const next = async () => {
    // Changes arrive as an event.
    await shelf.items().catch((error: unknown) => console.warn("Could not look at the shelf", error));
    if (!stopped) timer = setTimeout(next, INTERVAL);
  };
  void next();
  return () => {
    stopped = true;
    clearTimeout(timer);
  };
}

/** Subscribes before reading the initial state so no change can be missed. */
export async function connectShelf(): Promise<void> {
  let leaving: ReturnType<typeof setTimeout> | undefined;
  await Promise.all([
    on("shelf:items", (items) => setState({ items })),
    on("shelf:full", (count) => {
      openCard();
      tell(`The shelf is full. ${countFiles(count)} left out`, true);
    }),
    on("shelf:unread", () => {
      openCard();
      tell("What you dropped could not be read. Save it somewhere first, then drag it from there", true);
    }),
    on("dock:files-over", () => {
      clearTimeout(leaving);
      if (!getState().receiving) setState({ receiving: true });
    }),
    on("dock:files-left", () => {
      clearTimeout(leaving);
      leaving = setTimeout(setState, LINGER, { receiving: false });
    }),
  ]);
  setState({ items: await shelf.items() });
}
