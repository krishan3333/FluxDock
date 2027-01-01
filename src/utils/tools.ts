import type { Converting, FileFormat, FileKind } from "../types/ipc";

const FORMATS: Partial<Record<FileFormat, string>> = { mp4Small: "MP4, smaller", docx: "Word", xlsx: "Excel", pptx: "PowerPoint" };

export const formatName = (format: FileFormat) => FORMATS[format] ?? format.toUpperCase();

/** What the button says: for a PDF, several pictures become one. */
export function offerName(kind: FileKind, count: number, to: FileFormat): string {
  if (kind === "picture" && to === "pdf" && count > 1) return "One PDF";
  if (kind === "video" && (to === "mp3" || to === "wav")) return `Sound only, ${formatName(to)}`;
  if (kind === "pdf" && (to === "jpg" || to === "png")) return `Pages as ${formatName(to)}`;
  return formatName(to);
}

const KINDS: Record<FileKind, readonly [one: string, several: string]> = {
  picture: ["picture", "pictures"],
  sound: ["sound file", "sound files"],
  video: ["video", "videos"],
  document: ["document", "documents"],
  pdf: ["PDF", "PDFs"],
  sheet: ["spreadsheet", "spreadsheets"],
  slides: ["presentation", "presentations"],
};

export const countKind = (kind: FileKind, count: number) => `${count} ${KINDS[kind][count === 1 ? 0 : 1]}`;

type Outcome = NonNullable<Converting["outcome"]>;

/** How it went, in a heading and a line below it. */
export function describeOutcome({ made, folder, failed, why, stopped }: Outcome): { title: string; detail: string } {
  const where = folder ? ` in ${folder}` : "";
  const ready = made.length === 1 ? `${made[0]} is ready${where}` : `${made.length} files are ready${where}`;
  if (stopped) return { title: "Stopped", detail: made.length ? ready : "Nothing was changed" };
  if (!made.length) return { title: "That did not work", detail: why ?? "Nothing came out of it" };
  if (!failed.length) return { title: "Done", detail: ready };
  const others = failed.length === 1 ? failed[0] : `${failed.length} files`;
  return { title: "Partly done", detail: `${ready}. Not ${others}${why ? `: ${why}` : ""}` };
}

const MINUTE = 60_000;

/** "Just now", "5 min ago", or the day. */
export function shotTime(at: number, now: number, locale?: string): string {
  const minutes = Math.floor((now - at) / MINUTE);
  if (minutes < 1) return "Just now";
  if (minutes < 60) return `${minutes} min ago`;
  const [day, today] = [new Date(at), new Date(now)];
  const sameDay = day.toDateString() === today.toDateString();
  return sameDay
    ? day.toLocaleTimeString(locale, { timeStyle: "short" })
    : day.toLocaleDateString(locale, { day: "numeric", month: "short" });
}
