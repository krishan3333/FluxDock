import { describe, expect, it } from "vitest";
import { fitCapsules, iconSize, move, rearrange, slotAt, slotWidth } from "./layout";

const shape = { slot: 44, height: 56, icon: 32 };

describe("layout", () => {
  it("uses the full slot until the dock is crowded", () => {
    expect(slotWidth(10, 1536, shape)).toBe(44);
    expect(slotWidth(40, 1536, shape)).toBeLessThan(44);
    expect(slotWidth(400, 1536, shape)).toBe(22);
    expect(iconSize(44, shape)).toBe(32);
  });

  it("drops the least important capsules first when crowded", () => {
    const shown = (icons: number) => fitCapsules(icons, 1400, [130, 200], shape).shown;
    expect(shown(10)).toEqual([true, true]);
    expect(shown(32)).toEqual([false, true]);
    expect(shown(40)).toEqual([false, false]);
    expect(fitCapsules(10, 1400, [0, 200], shape)).toEqual({ shown: [false, true], slot: 44 });
  });

  it("moves items in both directions", () => {
    expect(move(["a", "b", "c"], 0, 2)).toEqual(["b", "c", "a"]);
    expect(move(["a", "b", "c"], 2, 0)).toEqual(["c", "a", "b"]);
    expect(move(["a"], 0, 0)).toEqual(["a"]);
  });

  it("rearranges some items around the others", () => {
    const items = ["p", "x", "q", "y"].map((id) => ({ id }));
    const order = (ids: string[]) => rearrange(items, ids).map(({ id }) => id).join("");
    expect(order(["y", "p", "x", "q"])).toBe("ypxq");
    expect(order(["q", "p"])).toBe("qxpy");
    expect(order(["gone", "y", "x"])).toBe("pyqx");
  });

  it("clamps the drop slot to the row", () => {
    expect(slotAt(-80, 44, 5)).toBe(0);
    expect(slotAt(60, 44, 5)).toBe(1);
    expect(slotAt(900, 44, 5)).toBe(4);
  });
});
