import { invoke } from "@tauri-apps/api/core";
import type { Wallpaper, WallpaperSection, WallpaperSource, WallpapersView } from "../types/ipc";

/** Typed wrappers around the wallpapers' commands. */
export const wallpapers = {
  view: () => invoke<WallpapersView>("wallpapers"),
  /** Today's pictures of a section. Refused until online wallpapers are on. */
  section: (section: WallpaperSection) => invoke<Wallpaper[]>("wallpaper_section", { section }),
  /** A JPEG; empty where there is no picture. */
  picture: (which: WallpaperSource) => invoke<ArrayBuffer>("wallpaper_picture", { which }),
  /** Opens Windows' dialog. Puts nothing up yet; `null` when nothing was chosen. */
  choose: () => invoke<Wallpaper | null>("choose_wallpaper"),
  /** On one display, or on all with `null`. */
  set: (id: string, display: string | null) => invoke<void>("set_wallpaper", { id, display }),
  /** Goes back to what the user had before. */
  restore: () => invoke<void>("restore_wallpaper"),
};
