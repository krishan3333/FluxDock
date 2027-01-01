import { describe, expect, it } from "vitest";
import { badgeText, currentLayout, formatSpeed, otherLayout } from "./gauges";

const english = { id: 1, name: "English", code: "ENG" };
const french = { id: 2, name: "French", code: "FRA" };
const greek = { id: 3, name: "Greek", code: "ELL" };

describe("gauges", () => {
  it("keeps speeds short", () => {
    expect(formatSpeed(0)).toBe("0 KB/s");
    expect(formatSpeed(700)).toBe("1 KB/s");
    expect(formatSpeed(999 * 1024)).toBe("999 KB/s");
    expect(formatSpeed(1000 * 1024)).toBe("1.0 MB/s");
    expect(formatSpeed(9.4 * 1024 ** 2)).toBe("9.4 MB/s");
    expect(formatSpeed(120 * 1024 ** 2)).toBe("120 MB/s");
    expect(formatSpeed(5000 * 1024 ** 3)).toBe("5000 GB/s");
  });

  it("switches at once only between two", () => {
    expect(otherLayout({ current: 2, layouts: [english, french] })).toBe(english);
    expect(otherLayout({ current: 1, layouts: [english, french] })).toBe(french);
    expect(otherLayout({ current: 1, layouts: [english, french, greek] })).toBeUndefined();
    expect(otherLayout({ current: 1, layouts: [english] })).toBeUndefined();
  });

  it("shows a layout even when a window uses an unknown one", () => {
    expect(currentLayout({ current: 9, layouts: [english, french] })).toBe(english);
    expect(currentLayout({ current: 0, layouts: [] })).toBeUndefined();
  });

  it("does not let badges grow", () => {
    expect([1, 99, 100].map(badgeText)).toEqual(["1", "99", "99+"]);
  });
});
