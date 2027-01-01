import { create } from "zustand";
import { on } from "../services/dock";
import { wallpapers } from "../services/wallpapers";
import type { Wallpaper, WallpaperSection, WallpaperSource, WallpapersView } from "../types/ipc";
import { browserPictures } from "../utils/pictures";
import { closeLauncher, openHub } from "./launcherStore";

interface WallpaperStore {
  view: WallpapersView | null;
  section: WallpaperSection;
  /** Today's pictures, by section. */
  lists: Partial<Record<WallpaperSection, Wallpaper[]>>;
  /** Shown large. */
  selected: Wallpaper | null;
  /** The id of the one that is being put up, or `original`. */
  busy: string | null;
  problem: string | null;
}

export const useWallpaperStore = create<WallpaperStore>()(() => ({
  view: null,
  section: "calm",
  lists: {},
  selected: null,
  busy: null,
  problem: null,
}));

const { getState, setState } = useWallpaperStore;

const nameOf = (source: WallpaperSource) =>
  source.kind === "picture"
    ? `${source.id}${source.large ? ":large" : ""}`
    : source.kind === "desktop"
      ? `desktop:${source.display}`
      : "original";

export const smallPictures = browserPictures<WallpaperSource>({ name: nameOf, fetch: wallpapers.picture, most: 240 });
export const largePictures = browserPictures<WallpaperSource>({ name: nameOf, fetch: wallpapers.picture, most: 12 });

async function refresh() {
  try {
    const view = await wallpapers.view();
    // These show whatever is there now.
    for (const { id } of view.displays) smallPictures.forget({ kind: "desktop", display: id });
    smallPictures.forget({ kind: "original" });
    setState({ view });
  } catch (error) {
    console.error("Could not look at the desktop", error);
    setState({ problem: String(error) });
  }
}

/** Keeps the page current until the returned function is called. */
export function watchWallpapers(): () => void {
  void refresh();
  const listening = on("wallpapers:changed", () => void refresh());
  return () => void listening.then((stop) => stop());
}

/** Shows a section, and asks for its pictures unless that was done today. */
export async function openSection(section: WallpaperSection) {
  setState({ section, problem: null });
  try {
    const list = await wallpapers.section(section);
    setState(({ lists }) => ({ lists: { ...lists, [section]: list } }));
  } catch (error) {
    console.warn("No wallpapers", error);
    if (getState().section === section) setState({ problem: String(error) });
  }
}

export const selectWallpaper = (selected: Wallpaper | null) => setState({ selected, problem: null });

/** The dialog needs the keyboard, and comes in front of the hub. */
export async function chooseOwnWallpaper() {
  setState({ problem: null });
  closeLauncher(false);
  try {
    const chosen = await wallpapers.choose();
    if (chosen) setState({ selected: chosen });
  } catch (error) {
    setState({ problem: String(error) });
  }
  openHub("wallpapers");
}

async function change(busy: string, action: () => Promise<void>) {
  if (getState().busy) return;
  setState({ busy, problem: null });
  try {
    await action();
  } catch (error) {
    console.error("The wallpaper was not changed", error);
    setState({ problem: String(error) });
  }
  setState({ busy: null });
}

export const putUp = (id: string, display: string | null) => change(id, () => wallpapers.set(id, display));
export const putBack = () => change("original", wallpapers.restore);
