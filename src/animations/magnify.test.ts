import { describe, expect, it } from "vitest";
import { CAPSULE_PADDING } from "../utils/layout";
import { magnify } from "./magnify";

const MAX_SCALE = 1.3;
const row = { count: 8, slot: 44, icon: 32, maxScale: MAX_SCALE };
const at = (pointer: number | null, index: number) => magnify({ ...row, pointer, index });

describe("magnify", () => {
  it("rests when the pointer is away", () => {
    expect(at(null, 3)).toEqual({ scale: 1, shift: 0 });
  });

  it("is largest under the pointer, which does not move", () => {
    const { scale, shift } = at(3.5 * 44, 3);
    expect(scale).toBeCloseTo(MAX_SCALE);
    expect(shift).toBeCloseTo(0);
  });

  it("pushes neighbours apart symmetrically", () => {
    expect(at(3.5 * 44, 4).shift).toBeGreaterThan(0);
    expect(at(3.5 * 44, 2).shift).toBeCloseTo(-at(3.5 * 44, 4).shift);
  });

  it("never overlaps icons or spills out of the capsule", () => {
    for (let pointer = 0; pointer <= row.count * row.slot; pointer += 3) {
      const icons = Array.from({ length: row.count }, (_, index) => {
        const { scale, shift } = at(pointer, index);
        const centre = (index + 0.5) * row.slot + shift;
        const half = (row.icon * scale) / 2;
        return { left: centre - half, right: centre + half };
      });
      for (let i = 1; i < icons.length; i++) {
        expect(icons[i]!.left - icons[i - 1]!.right).toBeCloseTo(row.slot - row.icon);
      }
      expect(icons[0]!.left).toBeGreaterThan(-CAPSULE_PADDING);
      expect(icons.at(-1)!.right).toBeLessThan(row.count * row.slot + CAPSULE_PADDING);
    }
  });
});
