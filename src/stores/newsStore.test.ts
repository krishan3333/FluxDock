import { beforeEach, describe, expect, it, vi } from "vitest";
import type { News } from "../types/ipc";

const handlers = new Map<string, (payload: never) => void>();
const sent = vi.hoisted(() => [] as number[]);

vi.mock("../services/dock", () => ({
  dock: {},
  on: (event: string, handler: (payload: never) => void) => {
    handlers.set(event, handler);
    return Promise.resolve(() => undefined);
  },
}));
vi.mock("../services/island", () => ({ island: {} }));
vi.mock("../services/system", () => ({
  system: {
    setBrightness: (level: number) => {
      sent.push(level);
      return Promise.resolve();
    },
  },
}));

const { muffle, useIslandStore } = await import("./islandStore");
const { connectNews, useNewsStore } = await import("./newsStore");

const tell = (news: News) => handlers.get("island:news")!(news as never);
const glances = () => useIslandStore.getState().glances;

describe("small news", () => {
  beforeEach(async () => {
    useIslandStore.setState({ glances: [] });
    await connectNews();
  });

  it("keeps a device that came apart from one that went", () => {
    tell({ kind: "bluetooth", name: "Buds", connected: true, battery: 80 });
    tell({ kind: "bluetooth", name: "Mouse", connected: false, battery: null });
    expect(glances()).toEqual(["bluetooth", "bluetoothGone"]);
    expect(useNewsStore.getState().device?.name).toBe("Buds");
    expect(useNewsStore.getState().goneDevice?.name).toBe("Mouse");
  });

  it("keeps quiet about what a slider on screen already shows", () => {
    const unmuffle = muffle("brightness");
    tell({ kind: "brightness", level: 40 });
    expect(glances()).toEqual([]);
    unmuffle();
    tell({ kind: "brightness", level: 50 });
    expect(glances()).toEqual(["brightness"]);
  });

  it("does not pull the slider back while it is being moved", async () => {
    useNewsStore.getState().setBrightness(60);
    useNewsStore.getState().setBrightness(70);
    useNewsStore.getState().setBrightness(80);
    tell({ kind: "brightness", level: 60 });
    expect(useNewsStore.getState().brightness).toBe(80);
    await new Promise((resolve) => setTimeout(resolve));
    expect(sent).toEqual([60, 80]);
  });
});
