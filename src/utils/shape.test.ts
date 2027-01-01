import { describe, expect, it } from "vitest";
import { motionTokens } from "../animations/springs";
import { groupWidgets } from "./widgets";
import { shapeOf } from "./shape";
import { DEFAULT_PLACES, showPiece } from "./places";
import type { Widget } from "../types/ipc";

const rest = {
  places: DEFAULT_PLACES,
  island: { enabled: true, media: true, volume: true, microphone: true, battery: true, inUse: true, notifications: false, capsLock: true, brightness: true, bluetooth: true, bluetoothGone: false, wifi: false },
  launcherButton: true,
  tray: true, bin: false,
};

const usual = {
  dockSize: 56,
  cornerRadius: 26,
  iconSize: 32,
  iconSpacing: 12,
  bottomMargin: 12,
  magnification: true,
  magnificationScale: 130,
};

describe("shape", () => {
  it("matches the original design by default", () => {
    expect(shapeOf(usual)).toEqual({ height: 56, radius: 26, icon: 32, slot: 44, margin: 12, maxScale: 1.3 });
  });

  it("keeps icons and corners inside a small dock", () => {
    const small = shapeOf({ ...usual, dockSize: 48, iconSize: 48, cornerRadius: 36, magnification: false });
    expect(small).toMatchObject({ icon: 32, radius: 24, maxScale: 1 });
  });
});

describe("motion", () => {
  const ratio = ({ stiffness, damping, mass }: ReturnType<typeof motionTokens>["physics"]) =>
    damping / (2 * Math.sqrt(stiffness * mass));

  it("matches the original spring by default", () => {
    expect(motionTokens(100, 30).physics).toEqual({ stiffness: 350, damping: 27.9, mass: 0.8 });
  });

  it("changes speed without changing the bounce", () => {
    const slow = motionTokens(50, 60);
    const fast = motionTokens(200, 60);
    expect(ratio(slow.physics)).toBeCloseTo(ratio(fast.physics), 2);
    expect(fast.fade).toMatchObject({ duration: 0.07 });
    expect(ratio(motionTokens(100, 0).physics)).toBeCloseTo(1, 2);
  });
});

describe("widgets", () => {
  it("shares a capsule between neighbours of the same kind", () => {
    expect(groupWidgets(["cpu", "memory", "network", "clock"])).toEqual([
      { kind: "performance", widgets: ["cpu", "memory"] },
      { kind: "system", widgets: ["network", "clock"] },
    ]);
    expect(groupWidgets(["cpu", "clock", "memory"]).map(({ kind }) => kind)).toEqual([
      "performance",
      "system",
      "performance",
    ]);
    expect(groupWidgets([])).toEqual([]);
  });

  it("puts a new widget in its usual place", () => {
    const toggle = (widgets: Widget[], widget: Widget) =>
      showPiece({ ...rest, widgets }, widget, !widgets.includes(widget)).widgets;
    expect(toggle(["cpu", "clock"], "network")).toEqual(["cpu", "network", "clock"]);
    expect(toggle(["cpu", "clock"], "clock")).toEqual(["cpu"]);
    expect(toggle(["cpu"], "clock")).toEqual(["cpu", "clock"]);
  });
});
