import type { Shape } from "./shape";

export const CAPSULE_PADDING = 10;

const MIN_SLOT = 22;
/** Padding and gaps around the applications, besides the control capsule. */
const RESERVED = 124;
const GAP = 8;
/** Below this share of their size, icons matter more than widgets do. */
const COMFORTABLE = 0.68;

type SlotShape = Pick<Shape, "slot" | "height">;

/** Slot width that keeps every icon on screen, shrinking only when crowded. */
export function slotWidth(iconCount: number, available: number, { slot, height }: SlotShape): number {
  if (iconCount === 0) return slot;
  const room = available - RESERVED - height;
  return Math.max(MIN_SLOT, Math.min(slot, Math.floor(room / iconCount)));
}

/**
 * Decides which optional capsules fit beside the icons, given their widths with
 * the least important one first. Later ones are only dropped after earlier ones.
 */
export function fitCapsules(
  iconCount: number,
  available: number,
  widths: readonly number[],
  shape: SlotShape,
) {
  const shown = widths.map((width) => width > 0);
  const room = () =>
    widths.reduce((left, width, i) => (shown[i] ? left - width - GAP : left), available);
  for (let i = 0; i < widths.length; i++) {
    if (slotWidth(iconCount, room(), shape) >= shape.slot * COMFORTABLE) break;
    shown[i] = false;
  }
  return { shown, slot: slotWidth(iconCount, room(), shape) };
}

/** Of icons in a slot that may have shrunk. */
export function iconSize(slot: number, shape: Pick<Shape, "slot" | "icon">): number {
  return Math.round((slot / shape.slot) * shape.icon);
}

export function move<T>(items: readonly T[], from: number, to: number): T[] {
  const next = [...items];
  const [item] = next.splice(from, 1);
  if (item !== undefined) next.splice(to, 0, item);
  return next;
}

/**
 * Puts the items named by `ids` in that order, in the places they already take up
 * together. The others do not move.
 */
export function rearrange<T extends { id: string }>(items: readonly T[], ids: readonly string[]): T[] {
  const moving = ids.flatMap((id) => items.find((item) => item.id === id) ?? []);
  return items.map((item) => (ids.includes(item.id) ? moving.shift()! : item));
}

/** Which slot a dragged icon is over, given its left edge. */
export function slotAt(left: number, slot: number, count: number): number {
  return Math.max(0, Math.min(count - 1, Math.round(left / slot)));
}
