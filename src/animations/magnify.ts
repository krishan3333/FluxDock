export interface MagnifyInput {
  /** Pointer position along the row, or `null` when it is not over the row. */
  pointer: number | null;
  index: number;
  count: number;
  slot: number;
  icon: number;
  maxScale: number;
}

/** How many slots away from the pointer the effect reaches. */
const REACH = 2.5;

function scaleAt(distance: number, reach: number, maxScale: number): number {
  if (distance >= reach) return 1;
  return 1 + (maxScale - 1) * 0.5 * (1 + Math.cos((Math.PI * distance) / reach));
}

/**
 * Scale of one icon and how far it moves aside for its neighbours.
 *
 * Icons are pushed away from the pointer by exactly the width the icons between
 * them and the pointer gained, so gaps stay even and the icon under the pointer
 * stays under it.
 */
export function magnify(input: MagnifyInput): { scale: number; shift: number } {
  const { pointer, index, count, slot, icon, maxScale } = input;
  if (pointer === null || maxScale <= 1) return { scale: 1, shift: 0 };

  const growth = (i: number) =>
    icon * (scaleAt(Math.abs((i + 0.5) * slot - pointer), slot * REACH, maxScale) - 1);

  // Growth accumulated from the start of the row up to a position.
  const upTo = (position: number) => {
    let total = 0;
    for (let i = 0; i < count; i++) {
      const covered = Math.min(1, Math.max(0, position / slot - i));
      if (covered === 0) break;
      total += growth(i) * covered;
    }
    return total;
  };

  return {
    scale: 1 + growth(index) / icon,
    shift: upTo((index + 0.5) * slot) - upTo(pointer),
  };
}
