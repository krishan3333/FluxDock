import { describe, expect, it } from "vitest";
import { iconSize, move, slotAt, slotWidth } from "./layout";

describe("layout", () => {
  it("uses the full slot until the dock is crowded", () => {
    expect(slotWidth(10, 1536)).toBe(44);
    expect(slotWidth(40, 1536)).toBeLessThan(44);
    expect(slotWidth(400, 1536)).toBe(22);
    expect(iconSize(44)).toBe(32);
  });

  it("moves items in both directions", () => {
    expect(move(["a", "b", "c"], 0, 2)).toEqual(["b", "c", "a"]);
    expect(move(["a", "b", "c"], 2, 0)).toEqual(["c", "a", "b"]);
    expect(move(["a"], 0, 0)).toEqual(["a"]);
  });

  it("clamps the drop slot to the row", () => {
    expect(slotAt(-80, 44, 5)).toBe(0);
    expect(slotAt(60, 44, 5)).toBe(1);
    expect(slotAt(900, 44, 5)).toBe(4);
  });
});
