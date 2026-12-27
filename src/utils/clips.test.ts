import { expect, it } from "vitest";
import type { Clip } from "../types/ipc";
import { describeClip, findClips, formatAge, lookOf } from "./clips";

const clip = (id: number, text: string, more: Partial<Clip> = {}): Clip => ({
  id, text, kind: "text", size: text.length, width: 0, height: 0, source: null, at: 1, pinned: false, ...more,
});
const clips = [
  clip(1, "Café au lait", { source: "Notepad" }),
  clip(2, " https://example.com/a "),
  clip(3, "#a78bfa", { pinned: true }),
  clip(4, "", { kind: "image", width: 20, height: 10, source: "Snipping Tool" }),
  clip(5, "C:\\a\\Report.pdf\nC:\\b\\", { kind: "files" }),
];
const ids = (...args: Parameters<typeof findClips> extends [unknown, ...infer Rest] ? Rest : never) =>
  findClips(clips, ...args).map(({ id }) => id);

it("recognises what was copied", () => {
  expect(clips.map(lookOf)).toEqual(["text", "link", "color", "image", "files"]);
  expect(lookOf(clip(9, "#12"))).toBe("text");
  expect(lookOf(clip(9, "see https://example.com"))).toBe("text");
  expect(clips.slice(3).map(describeClip)).toEqual(["Picture, 20 × 10", "Report.pdf, b"]);
  expect(describeClip(clip(9, "\r\n\r\n a\r\n\r\n\r\nb"))).toBe("a\nb");
});

it("searches every word, without accents, and in the source", () => {
  expect(ids("", "all")).toEqual([1, 2, 3, 4, 5]);
  expect(ids("lait cafe", "all")).toEqual([1]);
  expect(ids("notepad", "all")).toEqual([1]);
  expect(ids("picture snip", "all")).toEqual([4]);
  expect(ids("report", "text")).toEqual([]);
  expect(ids("", "links")).toEqual([2]);
  expect(ids("", "pinned")).toEqual([3]);
});

it("tells how long ago", () => {
  const minute = 60_000;
  const now = 10 ** 9;
  expect(formatAge(0, now)).toBeNull();
  expect([0, 5, 60 * 3, 60 * 30, 60 * 72].map((ago) => formatAge(now - ago * minute, now))).toEqual([
    "Just now", "5 min ago", "3 h ago", "Yesterday", "3 days ago",
  ]);
});
