import { beforeEach, describe, expect, it, vi } from "vitest";
import type { DockPreferences, Notices } from "../types/ipc";

const handlers = new Map<string, (payload: never) => void>();
const saved = vi.hoisted(() => ({ notices: { notices: [], news: false, revision: 0 } as Notices }));

vi.mock("../services/dock", () => ({
  dock: {},
  on: (event: string, handler: (payload: never) => void) => {
    handlers.set(event, handler);
    return Promise.resolve(() => undefined);
  },
}));
vi.mock("../services/island", () => ({
  island: {
    state: () =>
      Promise.resolve({
        volume: null,
        microphoneMuted: null,
        media: null,
        timer: { phase: "idle", durationMs: 0, remainingMs: 0 },
        inUse: { microphone: [], camera: [] },
        awake: false,
      }),
    notices: () => Promise.resolve(saved.notices),
  },
}));

const { useDockStore } = await import("./dockStore");
const { connectIsland, useIslandStore } = await import("./islandStore");

const update = (revision: number, ...titles: string[]): Notices => ({
  notices: titles.map((title) => ({ id: title, app: null, name: "Mail", title, text: "" })),
  news: titles.length > 0,
  revision,
});
const send = (notices: Notices) => handlers.get("island:notifications")!(notices as never);
const turn = (notifications: boolean) =>
  useDockStore.setState({ preferences: { island: { enabled: true, notifications } } as DockPreferences });
const shown = () => {
  const { notices, glances } = useIslandStore.getState();
  return { titles: notices.map((notice) => notice.title), glances };
};
const nothing = { titles: [], glances: [] };

describe("notifications", () => {
  let last = 0;
  const next = () => ++last;

  beforeEach(async () => {
    if (handlers.size === 0) await connectIsland();
    turn(false);
    turn(true);
    await vi.waitFor(() => expect(shown()).toEqual(nothing));
  });

  it("vanish at once when turned off, and late ones are dropped", () => {
    send(update(next(), "Private"));
    expect(shown()).toEqual({ titles: ["Private"], glances: ["notifications"] });
    turn(false);
    expect(shown()).toEqual(nothing);
    send(update(next(), "Late"));
    expect(shown()).toEqual(nothing);
  });

  it("are not undone by an older update that was overtaken", () => {
    const older = update(next(), "Private");
    send(update(next()));
    send(older);
    expect(shown()).toEqual(nothing);
  });

  it("are asked for again when turned on", async () => {
    turn(false);
    saved.notices = { ...update(next(), "Waiting"), news: false };
    turn(true);
    await vi.waitFor(() => expect(shown()).toEqual({ titles: ["Waiting"], glances: [] }));
    saved.notices = update(next());
  });
});
