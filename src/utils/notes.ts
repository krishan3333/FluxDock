import type { Note } from "../types/ipc";
import { formatTime, type TimeFormat } from "./clock";
import { sameDay } from "./calendar";

/** In characters; the backend refuses more. */
export const LONGEST_NOTE = 100_000;

const LONGEST_LINE = 120;

const linesOf = (text: string) =>
  text
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);

/** Its first line with something in it. */
export const titleOf = (text: string) => linesOf(text)[0]?.slice(0, LONGEST_LINE) ?? "New note";

/** What to show below the title: the next line, or the one that was searched for. */
export function snippetOf(text: string, query = ""): string {
  const rest = linesOf(text).slice(1);
  const wanted = query.trim().toLowerCase();
  const found = wanted ? rest.find((line) => line.toLowerCase().includes(wanted)) : undefined;
  if (!found) return rest[0]?.slice(0, LONGEST_LINE) ?? "";
  const start = Math.max(0, found.toLowerCase().indexOf(wanted) - 16);
  return `${start > 0 ? "…" : ""}${found.slice(start, start + LONGEST_LINE)}`;
}

/** Notes with every word of the query in them. */
export function searchNotes(notes: readonly Note[], query: string): Note[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return notes.filter(({ text }) => {
    const content = text.toLowerCase();
    return words.every((word) => content.includes(word));
  });
}

/** The time for today, and the day before that. */
export function formatChanged(at: number, now: Date, region: TimeFormat | null): string {
  const date = new Date(at);
  if (sameDay(date, now)) return formatTime(date, region);
  const sameYear = date.getFullYear() === now.getFullYear();
  return date.toLocaleDateString(region?.locale, {
    day: "numeric",
    month: "short",
    year: sameYear ? undefined : "numeric",
  });
}
