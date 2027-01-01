import type { Size } from "../types/ipc";
import { thumbnailSize } from "./previews";

export const SWITCHER_GAP = 8;
export const SWITCHER_PADDING = 14;
/** The line with the title, and the space around the picture. */
export const SWITCHER_CHROME = 42;

const LARGEST: Size = { width: 248, height: 148 };

export interface SwitcherLayout {
  columns: number;
  card: Size;
  /** Of every window, in the same order. */
  pictures: Size[];
  /** Windows beyond this many have no room, even at the smallest size. */
  shown: number;
}

/** Cards of one size in rows, as large as the space allows. */
export function layoutSwitcher(sources: readonly (Size | null)[], space: Size): SwitcherLayout {
  let layout: SwitcherLayout | null = null;
  for (const factor of [1, 0.86, 0.72, 0.6]) {
    const picture = { width: Math.round(LARGEST.width * factor), height: Math.round(LARGEST.height * factor) };
    const card = { width: picture.width + 12, height: picture.height + SWITCHER_CHROME };
    const fit = (available: number, size: number) =>
      Math.max(1, Math.floor((available - SWITCHER_PADDING * 2 + SWITCHER_GAP) / (size + SWITCHER_GAP)));
    const most = fit(space.width, card.width);
    const rows = fit(space.height, card.height);
    const shown = Math.min(sources.length, most * rows);
    layout = {
      // Two even rows look better than a full one above a single window.
      columns: Math.max(1, Math.ceil(shown / Math.ceil(shown / most || 1))),
      card,
      pictures: sources.map((source) => thumbnailSize(source, picture)),
      shown,
    };
    if (shown === sources.length) break;
  }
  return layout!;
}
