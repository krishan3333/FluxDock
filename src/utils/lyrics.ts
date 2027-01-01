import type { LyricsLine } from "../types/ipc";

/** The line being sung, or `-1` before the first one. */
export function lineAt(lines: readonly LyricsLine[], positionMs: number): number {
  let low = 0;
  let high = lines.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (lines[middle]!.at <= positionMs) low = middle + 1;
    else high = middle;
  }
  return low - 1;
}

/** How long until the next line, or `null` when there is none to wait for. */
export function untilNextLine(lines: readonly LyricsLine[], positionMs: number, rate: number): number | null {
  const next = lines[lineAt(lines, positionMs) + 1];
  return next && rate > 0 ? (next.at - positionMs) / rate : null;
}

/** Who gets what, for everyone to read before they turn it on. */
export const LYRICS_HINT =
  "The words come from LRCLIB.net. It is sent the title and the artist of what plays, videos too, and like every website it sees your IP address.";
