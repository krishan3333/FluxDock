import type { Size } from "../types/ipc";

export const PREVIEW_GAP = 8;
export const PREVIEW_PADDING = 8;
export const PREVIEW_TITLE = 28;

const MAX: Size = { width: 232, height: 140 };
/** Narrower than this, a title says nothing. */
const MIN_WIDTH = 128;

/** Fits a window into its card, keeping its shape. `null` means no picture. */
export function thumbnailSize(source: Size | null, max: Size = MAX): Size {
  if (!source) return { width: Math.min(168, max.width), height: max.height };
  const scale = Math.min(max.width / source.width, max.height / source.height, 1);
  return { width: Math.round(source.width * scale), height: Math.round(source.height * scale) };
}

export interface PreviewCard {
  /** Card width; the picture is centred in it. */
  width: number;
  thumbnail: Size;
}

export interface PreviewLayout {
  cards: PreviewCard[];
  width: number;
  /** Every picture area is this tall, so titles line up. */
  height: number;
}

/**
 * Lays the cards of one application out in a row. Returns `null` when they
 * would not fit even at their smallest; a plain list serves better then.
 */
export function layoutPreviews(sources: readonly (Size | null)[], available: number): PreviewLayout | null {
  for (const factor of [1, 0.8, 0.62]) {
    const max = { width: MAX.width * factor, height: MAX.height * factor };
    const cards = sources.map((source) => {
      const thumbnail = thumbnailSize(source, max);
      return { width: Math.max(MIN_WIDTH, thumbnail.width), thumbnail };
    });
    const width =
      cards.reduce((total, card) => total + card.width, 0) +
      PREVIEW_GAP * (cards.length - 1) +
      PREVIEW_PADDING * 2;
    if (width <= available) return { cards, width, height: Math.round(max.height) };
  }
  return null;
}

/** Left edge of a panel centred on its anchor but kept on screen. */
export function panelLeft(anchor: number, width: number, viewport: number, margin = 12): number {
  return Math.round(Math.max(margin, Math.min(viewport - width - margin, anchor - width / 2)));
}
