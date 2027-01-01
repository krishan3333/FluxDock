import { describe, expect, it } from "vitest";
import type { FocusTimer, Media } from "../types/ipc";
import {
  formatClock,
  type IslandInputs,
  islandMode,
  describeNotice,
  describeUse,
  islandSize,
  newlyInUse,
  positionAt,
  remainingAt,
} from "./island";

const timer = (phase: FocusTimer["phase"]): FocusTimer => ({
  phase,
  durationMs: 60_000,
  remainingMs: 30_000,
});
const media = (playing: boolean): Media => ({
  title: "Song",
  artist: "Artist",
  artwork: null,
  playing,
  canToggle: true,
  canNext: true,
  canPrevious: true,
  canSeek: true,
  shuffle: null,
  repeat: null,
  positionMs: 10_000,
  durationMs: 60_000,
  rate: 1,
});
const shows = { enabled: true, media: true, volume: true, microphone: true, battery: true, inUse: true, notifications: false, capsLock: true, brightness: true, bluetooth: true, bluetoothGone: false, wifi: false };
const mode = (inputs: Partial<IslandInputs>) =>
  islandMode({ expanded: false, glances: [], timer: timer("idle"), media: null, listening: false, shows, ...inputs });

describe("island priorities", () => {
  it("returns to the ongoing activity once news times out", () => {
    const ongoing = { media: media(true), listening: true };
    expect(mode({ ...ongoing, glances: ["volume"] })).toBe("volume");
    expect(mode(ongoing)).toBe("media");
    expect(mode({ timer: timer("running"), glances: ["battery"] })).toBe("battery");
    expect(mode({ timer: timer("running") })).toBe("timer");
  });

  it("shows the most important news first and keeps the rest", () => {
    expect(mode({ glances: ["battery", "volume"] })).toBe("volume");
    expect(mode({ glances: ["battery"] })).toBe("battery");
  });

  it("tells devices that come from those that go", () => {
    expect(mode({ glances: ["bluetooth"] })).toBe("bluetooth");
    expect(mode({ glances: ["bluetoothGone", "wifi"] })).toBe("idle");
    expect(mode({ glances: ["bluetooth", "capsLock", "brightness"] })).toBe("brightness");
  });

  it("leaves out what the user does not want to see", () => {
    const quiet = { ...shows, volume: false, media: false };
    expect(mode({ shows: quiet, glances: ["volume", "battery"] })).toBe("battery");
    expect(mode({ shows: quiet, media: media(true), listening: true })).toBe("idle");
    expect(mode({ shows: quiet, media: media(true), timer: timer("running") })).toBe("timer");
  });

  it("never interrupts the expanded controls", () => {
    expect(mode({ expanded: true, glances: ["volume"], timer: timer("finished") })).toBe("expanded");
  });

  it("keeps a finished timer above music until it is dismissed", () => {
    expect(mode({ media: media(true), listening: true, timer: timer("finished") })).toBe("finished");
  });

  it("keeps a reminder until it is answered, below short news", () => {
    const ongoing = { reminding: true, media: media(true), timer: timer("finished") };
    expect(mode(ongoing)).toBe("reminder");
    expect(mode({ ...ongoing, glances: ["volume"] })).toBe("volume");
    const noticed = { ...ongoing, shows: { ...shows, notifications: true }, glances: ["notifications" as const] };
    expect(mode(noticed)).toBe("notifications");
    expect(mode({ ...noticed, glances: [] })).toBe("reminder");
    const off = { ...ongoing, shows: { ...shows, enabled: false }, glances: ["volume" as const] };
    expect(mode(off)).toBe("reminder");
    expect(mode({ ...off, expanded: true })).toBe("reminder");
    expect(mode({ ...off, reminding: false })).toBe("idle");
    expect(mode({ ...ongoing, reminding: false })).toBe("finished");
    expect(mode({ ...ongoing, expanded: true })).toBe("expanded");
  });

  it("tells of an event even with the island turned off", () => {
    expect(mode({ glances: ["event"], media: media(true) })).toBe("event");
    const off = { shows: { ...shows, enabled: false }, glances: ["event" as const] };
    expect(mode(off)).toBe("event");
    expect(mode({ ...off, reminding: true })).toBe("reminder");
  });

  it("prefers a running timer over paused music, then lets paused music go", () => {
    expect(mode({ media: media(false), listening: true, timer: timer("running") })).toBe("timer");
    expect(mode({ media: media(false), listening: true })).toBe("media");
    expect(mode({ media: media(false) })).toBe("idle");
  });
});

describe("use of the microphone and camera", () => {
  const nobody = { microphone: [], camera: [] };

  it("is news only when a program starts", () => {
    const call = { microphone: ["Teams"], camera: [] };
    expect(newlyInUse(call, nobody)).toBe(true);
    expect(newlyInUse(call, call)).toBe(false);
    expect(newlyInUse(nobody, call)).toBe(false);
    expect(newlyInUse({ ...call, camera: ["Teams"] }, call)).toBe(true);
  });

  it("says who uses what", () => {
    expect(describeUse(nobody)).toBeNull();
    expect(describeUse({ microphone: ["Teams"], camera: [] })).toBe("Teams uses the microphone");
    expect(describeUse({ microphone: ["Teams"], camera: ["Teams"] })).toBe("Teams uses the camera and microphone");
    expect(describeUse({ microphone: ["A", "B"], camera: [] })).toBe("A and B use the microphone");
    expect(describeUse({ microphone: ["A", "B"], camera: ["C"] })).toBe("C and 2 others use the camera and microphone");
  });
});

describe("notifications", () => {
  const wanted = { ...shows, notifications: true };

  it("are shown only when the user asked for them, after everything else", () => {
    expect(mode({ glances: ["notifications"] })).toBe("idle");
    expect(mode({ shows: wanted, glances: ["notifications"], media: media(true) })).toBe("notifications");
    expect(mode({ shows: wanted, glances: ["notifications", "battery"] })).toBe("battery");
  });

  it("say what they are about and what a click does", () => {
    const notice = { id: "1", app: "app:mail", name: "Mail", title: "Ada", text: "Lunch?" };
    expect(describeNotice(notice)).toBe("Mail: Ada, Lunch?. Open the app");
    expect(describeNotice({ ...notice, app: null, name: "", title: "", text: "" })).toBe(
      "Notification. Show all notifications",
    );
  });
});

describe("island measurements", () => {
  it("makes room only for what exists", () => {
    const devices = { hasVolume: true, microphoneMuted: false, awake: false, inUse: false, notices: 0, height: 56 };
    const plain = islandSize("expanded", { timer: timer("idle"), media: null }, devices);
    const music = islandSize("expanded", { timer: timer("idle"), media: media(true) }, devices);
    expect(plain.height).toBe(114);
    expect(music.height).toBeGreaterThan(plain.height);
    const noticed = islandSize("expanded", { timer: timer("idle"), media: null }, { ...devices, notices: 2 });
    expect(noticed.height).toBe(plain.height + 22 + 2 * 44 + 10);
    const both = islandSize("media", { timer: timer("running"), media: media(true) }, devices);
    expect(both.width).toBe(308);
  });

  it("predicts progress between updates", () => {
    expect(positionAt(media(true), 5_000)).toBe(15_000);
    expect(positionAt(media(false), 5_000)).toBe(10_000);
    expect(positionAt(media(true), 500_000)).toBe(60_000);
    expect(remainingAt(timer("running"), 40_000)).toBe(0);
    expect(remainingAt(timer("paused"), 40_000)).toBe(30_000);
  });

  it("formats clocks", () => {
    expect(formatClock(0)).toBe("0:00");
    expect(formatClock(83)).toBe("1:23");
    expect(formatClock(3_725)).toBe("1:02:05");
  });
});
