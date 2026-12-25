export const DOCK_HEIGHT = 56;
export const CAPSULE_RADIUS = 26;
export const CAPSULE_PADDING = 10;
export const ICON_SIZE = 32;
export const HOVERED_ICON_SIZE = 42;
export const MAX_SCALE = HOVERED_ICON_SIZE / ICON_SIZE;

const SLOT = 44;
const MIN_SLOT = 22;
/** Room for the control capsule, padding and gaps. */
const RESERVED = 180;

/** Slot width that keeps every icon on screen, shrinking only when crowded. */
export function slotWidth(iconCount: number, available: number): number {
  if (iconCount === 0) return SLOT;
  return Math.max(MIN_SLOT, Math.min(SLOT, Math.floor((available - RESERVED) / iconCount)));
}

export function iconSize(slot: number): number {
  return Math.round((slot / SLOT) * ICON_SIZE);
}

export function move<T>(items: readonly T[], from: number, to: number): T[] {
  const next = [...items];
  const [item] = next.splice(from, 1);
  if (item !== undefined) next.splice(to, 0, item);
  return next;
}

/** Which slot a dragged icon is over, given its left edge. */
export function slotAt(left: number, slot: number, count: number): number {
  return Math.max(0, Math.min(count - 1, Math.round(left / slot)));
}
