import { describe, expect, it } from "vitest";
import { colorTexts, withColor } from "./colors";

describe("colours", () => {
  it("are written in three ways", () => {
    expect(colorTexts("#a78bfa")).toEqual({ hex: "#A78BFA", rgb: "rgb(167, 139, 250)", hsl: "hsl(255, 92%, 76%)" });
    expect(colorTexts("#ff0000").hsl).toBe("hsl(0, 100%, 50%)");
    expect(colorTexts("#00ff00").hsl).toBe("hsl(120, 100%, 50%)");
    expect(colorTexts("#ff00ff").hsl).toBe("hsl(300, 100%, 50%)");
    expect(colorTexts("#ff0001").hsl).toBe("hsl(0, 100%, 50%)");
    expect(colorTexts("#808080").hsl).toBe("hsl(0, 0%, 50%)");
    expect(colorTexts("#000000").hsl).toBe("hsl(0, 0%, 0%)");
  });

  it("are remembered once, latest first", () => {
    expect(withColor(["#111111", "#222222"], "#222222")).toEqual(["#222222", "#111111"]);
    const many = Array.from({ length: 8 }, (_, index) => `#00000${index}`);
    expect(withColor(many, "#ffffff")).toHaveLength(8);
  });
});
