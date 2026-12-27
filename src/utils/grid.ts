export type Direction = "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight";

export interface Grid {
  count: number;
  /** One for a list. */
  columns: number;
}

/**
 * Moves through several grids stacked on top of each other, numbered through
 * from 0. `-1` means that nothing is selected yet.
 */
export function moveSelection(
  sections: readonly Grid[],
  selected: number,
  direction: Direction,
): number {
  const total = sections.reduce((sum, { count }) => sum + count, 0);
  if (total === 0) return -1;
  if (selected < 0) return direction === "ArrowUp" ? total - 1 : 0;
  if (direction === "ArrowLeft") return Math.max(0, selected - 1);
  if (direction === "ArrowRight") return Math.min(total - 1, selected + 1);

  // First index and length of every row on screen.
  const rows: { start: number; length: number }[] = [];
  let start = 0;
  for (const { count, columns } of sections) {
    for (let done = 0; done < count; done += columns) {
      rows.push({ start: start + done, length: Math.min(columns, count - done) });
    }
    start += count;
  }
  const row = rows.findIndex(({ start, length }) => selected < start + length);
  const target = rows[row + (direction === "ArrowDown" ? 1 : -1)];
  if (!target) return selected;
  return target.start + Math.min(target.length - 1, selected - rows[row]!.start);
}
