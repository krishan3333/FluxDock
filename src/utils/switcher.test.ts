import { describe, expect, it } from "vitest";
import { layoutSwitcher } from "./switcher";

const windows = (count: number) => Array.from({ length: count }, () => ({ width: 1920, height: 1080 }));
const space = { width: 1400, height: 540 };

describe("layoutSwitcher", () => {
  it("puts a few windows in one row", () => {
    const layout = layoutSwitcher(windows(3), space);
    expect(layout.columns).toBe(3);
    expect(layout.pictures[0]!.width).toBe(248);
  });

  it("spreads more of them evenly", () => {
    expect(layoutSwitcher(windows(6), space).columns).toBe(3);
  });

  it("makes them smaller before leaving any out", () => {
    const many = layoutSwitcher(windows(14), space);
    expect(many.shown).toBe(14);
    expect(many.card.width).toBeLessThan(260);
    expect(layoutSwitcher(windows(99), space).shown).toBeLessThan(99);
  });

  it("copes with none and with very little space", () => {
    expect(layoutSwitcher([], space)).toMatchObject({ columns: 1, shown: 0 });
    expect(layoutSwitcher(windows(3), { width: 100, height: 100 }).shown).toBe(1);
  });
});
