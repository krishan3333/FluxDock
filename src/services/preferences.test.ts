import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { DockPreferences, PreferenceSnapshot } from "../types/ipc";
import { createPreferenceSender } from "./preferences";

const start = { dockSize: 56, iconSize: 32, autoHide: false } as DockPreferences;

function snapshot(change: Partial<DockPreferences>, revision: number, resetRevision = 0) {
  return { preferences: { ...start, ...change }, revision, resetRevision };
}

function setup(send?: Parameters<typeof createPreferenceSender>[0]) {
  const sent: Partial<DockPreferences>[] = [];
  let shown = start;
  let saved = start;
  const sender = createPreferenceSender(
    async (change, revision) => {
      sent.push(change);
      if (send) return send(change, revision);
      saved = { ...saved, ...change };
      return snapshot(saved, revision + 1);
    },
    (preferences) => (shown = preferences),
  );
  sender.confirm(snapshot({}, 0));
  return { sender, sent, shown: () => shown };
}

function deferred() {
  let resolve!: (snapshot: PreferenceSnapshot) => void;
  const result = new Promise<PreferenceSnapshot>((done) => (resolve = done));
  return { result, resolve };
}

describe("preference sender", () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());

  it("shows changes at once and merges the ones made meanwhile", async () => {
    const { sender, sent, shown } = setup();
    const first = sender.change({ dockSize: 57 });
    await vi.advanceTimersByTimeAsync(0);
    for (const dockSize of [58, 59, 60]) void sender.change({ dockSize });
    void sender.change({ autoHide: true });
    expect(shown()).toMatchObject({ dockSize: 60, autoHide: true });
    await vi.advanceTimersByTimeAsync(100);
    await first;
    expect(sent).toEqual([{ dockSize: 57 }, { dockSize: 60, autoHide: true }]);
  });

  it("is not pulled back by an older answer", async () => {
    const { sender, shown } = setup();
    void sender.change({ dockSize: 57 });
    await vi.advanceTimersByTimeAsync(0);
    void sender.change({ dockSize: 64 });
    sender.confirm(snapshot({ dockSize: 57, iconSize: 40 }, 2));
    expect(shown()).toMatchObject({ dockSize: 64, iconSize: 40 });
  });

  it("keeps normalized values when the event precedes the reply", async () => {
    const reply = deferred();
    const { sender, shown } = setup(() => reply.result);
    const sent = sender.change({ dockSize: 900, iconSize: 8 });
    await vi.advanceTimersByTimeAsync(0);
    void sender.change({ iconSize: 40 });
    const normalized = snapshot({ dockSize: 72, iconSize: 24 }, 1);
    sender.confirm(normalized);
    expect(shown()).toMatchObject({ dockSize: 72, iconSize: 40 });
    reply.resolve(normalized);
    await sent;
    expect(shown()).toMatchObject({ dockSize: 72, iconSize: 40 });
  });

  it("uses the normalized reply even without an event", async () => {
    const { sender, shown } = setup(async () => snapshot({ dockSize: 72 }, 1));
    await sender.change({ dockSize: 900 });
    sender.confirm(snapshot({}, 0));
    expect(shown().dockSize).toBe(72);
  });

  it("discards a queued batch before resetting, but keeps edits after the click", async () => {
    const { sender, sent, shown } = setup();
    const queued = sender.change({ dockSize: 64 });
    const reset = sender.reset(async () => snapshot({}, 1, 1));
    const later = sender.change({ autoHide: true });
    await vi.runAllTimersAsync();
    await Promise.all([queued, reset, later]);
    expect(sent).toEqual([{ autoHide: true }]);
    expect(shown()).toEqual({ ...start, autoHide: true });
  });

  it("finishes an in-flight write before reset and drops the next slider value", async () => {
    const reply = deferred();
    const { sender, sent, shown } = setup(() => reply.result);
    const first = sender.change({ dockSize: 59 });
    await vi.advanceTimersByTimeAsync(0);
    const queued = sender.change({ dockSize: 64 });
    const reset = vi.fn(async () => snapshot({}, 2, 2));
    const done = sender.reset(reset);
    await vi.advanceTimersByTimeAsync(200);
    expect(reset).not.toHaveBeenCalled();
    reply.resolve(snapshot({ dockSize: 59 }, 1));
    await vi.runAllTimersAsync();
    await Promise.all([first, queued, done]);
    expect(sent).toEqual([{ dockSize: 59 }]);
    expect(shown()).toEqual(start);
  });

  it("an external reset supersedes queued edits and late replies from the dock", async () => {
    const reply = deferred();
    const { sender, sent, shown } = setup(() => reply.result);
    const first = sender.change({ dockSize: 61 });
    await vi.advanceTimersByTimeAsync(0);
    const queued = sender.change({ iconSize: 42 });
    sender.confirm(snapshot({}, 2, 2));
    expect(shown()).toEqual(start);
    reply.resolve(snapshot({ dockSize: 61 }, 1));
    await vi.runAllTimersAsync();
    await Promise.all([first, queued]);
    expect(sent).toEqual([{ dockSize: 61 }]);
    expect(shown()).toEqual(start);
  });

  it("propagates reset failure and accepts new edits", async () => {
    const { sender, shown } = setup();
    await expect(sender.reset(() => Promise.reject(new Error("disk")))).rejects.toThrow("disk");
    await sender.change({ dockSize: 65 });
    expect(shown().dockSize).toBe(65);
  });

  it("undoes only what was refused", async () => {
    const { sender, shown } = setup(async (change) => {
      if (change.dockSize) throw "no";
      return snapshot(change, 1);
    });
    const refused = sender.change({ dockSize: 70 });
    const check = expect(refused).rejects.toBe("no");
    await vi.advanceTimersByTimeAsync(0);
    const accepted = sender.change({ iconSize: 40 });
    await vi.advanceTimersByTimeAsync(100);
    await Promise.all([check, accepted]);
    expect(shown()).toMatchObject({ dockSize: 56, iconSize: 40 });
  });
});
