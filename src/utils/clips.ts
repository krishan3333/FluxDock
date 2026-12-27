import type { Clip } from "../types/ipc";
import { fold } from "./fuzzy";

export const CLIP_FILTERS = ["all", "text", "links", "images", "files", "pinned"] as const;
export type ClipFilter = (typeof CLIP_FILTERS)[number];

const LINK = /^https?:\/\/\S+$/i;
const COLOR = /^#(?:[0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/i;

export type ClipLook = "text" | "link" | "color" | "image" | "files";

/** What a copied text is good for. */
export function lookOf({ kind, text }: Clip): ClipLook {
  if (kind !== "text") return kind;
  const plain = text.trim();
  return LINK.test(plain) ? "link" : COLOR.test(plain) ? "color" : "text";
}

/** The name of a file without the folders before it. */
export const fileName = (path: string) => path.split("\\").filter(Boolean).at(-1) ?? path;

export function describeClip(clip: Clip): string {
  if (clip.kind === "image") return `Picture, ${clip.width} × ${clip.height}`;
  if (clip.kind === "files") return clip.text.split("\n").map(fileName).join(", ");
  // The list shows the first lines that say something.
  return clip.text.replace(/\r/g, "").replace(/\n\s*\n/g, "\n").trim();
}

const matches: Record<ClipFilter, (clip: Clip) => boolean> = {
  all: () => true,
  text: ({ kind }) => kind === "text",
  links: (clip) => lookOf(clip) === "link",
  images: ({ kind }) => kind === "image",
  files: ({ kind }) => kind === "files",
  pinned: ({ pinned }) => pinned,
};

/** Every word must appear somewhere: in it, or in where it came from. */
export function findClips(clips: readonly Clip[], query: string, filter: ClipFilter): Clip[] {
  const words = fold(query).split(/\s+/).filter(Boolean);
  return clips.filter((clip) => {
    if (!matches[filter](clip)) return false;
    if (words.length === 0) return true;
    const text = fold(`${clip.kind === "image" ? "picture image" : clip.text} ${clip.source ?? ""}`);
    return words.every((word) => text.includes(word));
  });
}

/** `null` for pins from an earlier session. */
export function formatAge(at: number, now: number): string | null {
  if (at === 0) return null;
  const minutes = Math.floor((now - at) / 60_000);
  if (minutes < 1) return "Just now";
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} h ago`;
  const days = Math.floor(hours / 24);
  return days === 1 ? "Yesterday" : `${days} days ago`;
}
