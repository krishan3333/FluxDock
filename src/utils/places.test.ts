import { describe, expect, it } from "vitest";
import type { Places } from "../types/ipc";
import { blocksOf, DEFAULT_PLACES, isShown, PIECES, placePiece, showPiece, stepPiece } from "./places";

const places: Places = {
  left: ["clock"],
  center: ["cpu", "memory", "volume", "network", "island", "apps", "tray"],
  right: ["controls"],
};
const shown = {
  widgets: ["clock" as const, "cpu" as const, "network" as const],
  island: { enabled: true, media: true, volume: true, microphone: true, battery: true, inUse: true, notifications: false, capsLock: true, brightness: true, bluetooth: true, bluetoothGone: false, wifi: false },
  launcherButton: true,
  tray: true,
  bin: false,
};

describe("places", () => {
  it("moves a part before another, or to the end of a zone", () => {
    expect(placePiece(places, "network", "left", "clock").left).toEqual(["network", "clock"]);
    const last = placePiece(places, "cpu", "right", null);
    expect(last.right).toEqual(["controls", "cpu"]);
    expect(last.center).not.toContain("cpu");
    expect(placePiece(places, "cpu", "center", "cpu")).toBe(places);
  });

  it("steps over hidden parts and into the next zone", () => {
    const seen = (piece: string) => piece !== "volume" && piece !== "memory";
    expect(stepPiece(places, "cpu", 1, seen).center.slice(0, 4)).toEqual(["memory", "volume", "network", "cpu"]);
    expect(stepPiece(places, "cpu", -1, seen).left).toEqual(["clock", "cpu"]);
    expect(stepPiece(places, "tray", 1, seen).right).toEqual(["tray", "controls"]);
    expect(stepPiece(places, "clock", -1, seen)).toBe(places);
    expect(stepPiece(places, "controls", 1, seen)).toBe(places);
  });

  it("shows a widget again in its own place", () => {
    expect(showPiece({ ...shown, places }, "volume", true).widgets).toEqual(["clock", "cpu", "volume", "network"]);
    expect(showPiece({ ...shown, places }, "clock", false).widgets).toEqual(["cpu", "network"]);
    expect(showPiece({ ...shown, places }, "tray", false)).toEqual({ tray: false });
    expect(isShown(shown, "bin")).toBe(false);
    expect(showPiece({ ...shown, places }, "bin", true)).toEqual({ bin: true });
  });

  it("knows every part, and has the weather next to the clock", () => {
    expect([...DEFAULT_PLACES.center].sort()).toEqual(Object.keys(PIECES).sort());
    const clock = DEFAULT_PLACES.center.indexOf("clock");
    expect(DEFAULT_PLACES.center.slice(clock, clock + 2)).toEqual(["clock", "weather"]);
    expect(isShown(shown, "weather")).toBe(false);
    const here = { ...shown, places: DEFAULT_PLACES };
    expect(showPiece(here, "weather", true)).toEqual({ widgets: ["cpu", "network", "clock", "weather"] });
    expect(blocksOf(["clock", "weather", "island"])).toEqual([
      { kind: "system", widgets: ["clock", "weather"] },
      { kind: "island" },
    ]);
  });

  it("groups neighbours of a kind", () => {
    expect(blocksOf(["cpu", "memory", "clock", "apps", "network"])).toEqual([
      { kind: "performance", widgets: ["cpu", "memory"] },
      { kind: "system", widgets: ["clock"] },
      { kind: "apps" },
      { kind: "system", widgets: ["network"] },
    ]);
  });
});
