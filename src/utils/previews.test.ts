import { describe, expect, it } from "vitest";
import { layoutPreviews, panelLeft, thumbnailSize } from "./previews";

const wide = { width: 1920, height: 1080 };

describe("window previews", () => {
  it("keeps the shape of the window", () => {
    const landscape = thumbnailSize(wide);
    expect(landscape.width / landscape.height).toBeCloseTo(16 / 9, 1);
    expect(landscape).toEqual({ width: 232, height: 131 });
    expect(thumbnailSize({ width: 400, height: 1000 })).toEqual({ width: 56, height: 140 });
    expect(thumbnailSize({ width: 100, height: 60 })).toEqual({ width: 100, height: 60 });
  });

  it("gives narrow windows room for their title", () => {
    expect(layoutPreviews([{ width: 400, height: 1000 }], 1000)!.cards[0]!.width).toBe(128);
  });

  it("shrinks, then gives up, when there are many", () => {
    const row = (count: number) => layoutPreviews(Array(count).fill(wide), 1512);
    expect(row(2)!.width).toBe(232 * 2 + 8 + 16);
    expect(row(7)!.cards[0]!.width).toBeLessThan(232);
    expect(row(7)!.width).toBeLessThanOrEqual(1512);
    expect(row(20)).toBeNull();
  });

  it("stays on screen", () => {
    expect(panelLeft(700, 200, 1536)).toBe(600);
    expect(panelLeft(20, 200, 1536)).toBe(12);
    expect(panelLeft(1500, 200, 1536)).toBe(1324);
  });
});
