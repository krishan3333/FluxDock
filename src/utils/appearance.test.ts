import { describe, expect, it } from "vitest";
import { hasBackground, indicatorWidth, matchingPreset, presetNames, presets, surface } from "./appearance";
import { shapeOf } from "./shape";

const floating = presets["Floating Icons"];

describe("dock appearance", () => {
  it("recognises the current preset from its values, including after reset", () => {
    for (const name of presetNames) {
      expect(matchingPreset({ ...presets[name] })).toBe(name);
    }
    const custom = { ...floating, iconSpacing: 20 };
    expect(matchingPreset(custom)).toBeUndefined();
    expect(matchingPreset({ ...custom, ...presets.Classic })).toBe("Classic");
  });

  it("keeps behaviour, widgets and performance preferences outside each preset", () => {
    const original = {
      widgets: ["clock"],
      performanceMode: true,
      launcherButton: false,
      autoHide: true,
      theme: "light",
    };
    for (const preset of Object.values(presets)) {
      expect({ ...original, ...preset }).toMatchObject(original);
    }
  });

  it("allows each group to float independently and keeps expanded controls readable", () => {
    expect(hasBackground(floating)).toBe(false);
    for (const key of [
      "appBackground",
      "controlBackground",
      "widgetBackground",
      "islandBackground",
    ] as const) {
      expect(surface(floating, key)).toBe("floating");
      const look = { ...floating, [key]: true };
      expect(surface(look, key)).toBe("panel");
      expect(hasBackground(look)).toBe(true);
      expect(surface({ ...look, dockLayout: "unified" }, key)).toBe("shared");
    }
    expect(surface(floating, "islandBackground", true)).toBe("panel");
    expect(hasBackground({ ...floating, dockLayout: "fullWidth" })).toBe(true);
  });

  it("reserves the chosen gap and supports square corners", () => {
    const shape = shapeOf({
      ...floating,
      magnification: true,
      magnificationScale: 120,
      iconSpacing: 18,
      cornerRadius: 0,
    });
    expect(shape).toMatchObject({ slot: 66, icon: 48, radius: 0 });
  });

  it("keeps the original active and multi-window indicators and offers simpler alternatives", () => {
    expect(indicatorWidth("adaptive", true, 1)).toBe(16);
    expect(indicatorWidth("adaptive", false, 2)).toBe(9);
    expect(indicatorWidth("dots", true, 2)).toBe(4);
    expect(indicatorWidth("lines", true, 1)).toBeGreaterThan(indicatorWidth("lines", false, 1));
    expect(indicatorWidth("none", true, 2)).toBe(0);
  });
});
