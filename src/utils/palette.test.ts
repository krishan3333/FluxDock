import { describe, expect, it } from "vitest";
import type { DockApp } from "../types/ipc";
import { findAll, isSite, type PaletteInputs, readDuration, type Row } from "./palette";

const app = (name: string) => ({ id: `exe:${name}`, name });
const docked: DockApp[] = [
  {
    ...app("Google Chrome"),
    pinned: true,
    active: true,
    attention: false,
    windows: [
      { handle: 1, title: "Budget 2027 - Sheets", minimized: false, active: true, attention: false },
      { handle: 2, title: "Inbox", minimized: false, active: false, attention: false },
    ],
  },
];
const find = (query: string, more: Partial<PaletteInputs> = {}) =>
  findAll({
    query,
    apps: ["Clock", "Google Chrome", "Notepad", "Timer Pro", "Volume Mixer"].map(app),
    docked,
    muted: false,
    awake: false,
    webSearch: "google",
    locale: "en-US",
    ...more,
  });
const titles = (query: string) => find(query).map(({ title }) => title);
const rows = (query: string, more?: Partial<PaletteInputs>): Row[] =>
  find(query, more).flatMap((section) => (section.kind === "rows" ? section.rows : []));

describe("the launcher's search", () => {
  it("answers sums and conversions first, and copies the bare number", () => {
    expect(rows("1200*3")[0]).toMatchObject({ title: "3,600", action: { kind: "copy", text: "3600" } });
    expect(rows("5 km in miles")[0]).toMatchObject({ title: "3.10686 mi", action: { text: "3.10686" } });
  });

  it("understands commands with a number", () => {
    expect(rows("timer 1h 30m")[0]?.action).toEqual({ kind: "timer", minutes: 90 });
    expect(rows("vol 40%")[0]?.action).toEqual({ kind: "volume", level: 40 });
    expect(rows("brightness 70")[0]?.action).toEqual({ kind: "brightness", level: 70 });
    expect(rows("brightness 101").some((row) => row.id === "brightness")).toBe(false);
    expect(rows("brightness")[0]?.action).toEqual({ kind: "page", page: "display" });
    expect(titles("timer")[0]).toBe("Applications");
    expect(rows("volume 400").some((row) => row.id === "volume")).toBe(false);
  });

  it("adds to-dos and reminders, and finds their list", () => {
    const now = new Date(2026, 11, 28, 14, 15);
    expect(rows("remind me at 18:30 to call home", { now, hour24: true })[0]).toMatchObject({
      title: "Remind me today at 18:30",
      action: { kind: "todo", text: "call home", when: { kind: "time", day: 28, hour: 18, minute: 30 } },
    });
    expect(rows("todo buy milk")[0]?.action).toEqual({ kind: "todo", text: "buy milk", when: null });
    // Not a unit conversion, although it looks like one.
    expect(rows("todo 5 km in miles")[0]?.action.kind).toBe("todo");
    for (const query of ["todo", "todo list", "to-do", "tasks", "remind"]) {
      expect(rows(query)[0]?.action, query).toEqual({ kind: "todoList" });
    }
  });

  it("puts the group with the best match first", () => {
    expect(titles("lock")).toEqual(["Commands", "Applications", "Look elsewhere"]);
    expect(titles("clock")[0]).toBe("Applications");
    expect(titles("chrome").slice(0, 2)).toEqual(["Applications", "Open windows"]);
    expect(titles("budget")[0]).toBe("Open windows");
    expect(rows("budget")[0]?.action).toEqual({ kind: "window", handle: 1 });
  });

  it("offers the opposite of how things are", () => {
    expect(rows("mute", { muted: true })[0]?.action).toEqual({ kind: "mute", muted: false });
    expect(rows("awake", { awake: true })[0]?.title).toBe("Stop keeping awake");
  });

  it("finds the shelf and the screenshots", () => {
    expect(rows("shelf")[0]?.action).toEqual({ kind: "shelf" });
    expect(rows("screenshot").slice(0, 2).map(({ action }) => action)).toEqual([
      { kind: "screenshot", what: "area" },
      { kind: "screenshot", what: "window" },
    ]);
    expect(rows("snip")[0]).toMatchObject({ title: "Screenshot", hint: "Open" });
  });

  it("asks before it restarts or shuts down", () => {
    for (const query of ["reboot", "restart", "shut down", "power off"]) {
      expect(rows(query)[0], query).toMatchObject({ confirm: true });
    }
    expect(rows("uninstall")[0]?.action).toEqual({ kind: "page", page: "apps" });
  });

  it("stays off the web when told to", () => {
    expect(rows("anything").at(-1)?.id).toBe("web");
    expect(rows("anything", { webSearch: "off" }).at(-1)?.id).toBe("files");
    expect(find("  ")).toEqual([]);
  });

  it("tells sites from files", () => {
    for (const text of ["example.com", "https://a.b/c?d", "sub.example.co.uk:8080/x"]) expect(isSite(text), text).toBe(true);
    for (const text of ["notes.txt", "setup.exe", "a.b", "example", "file:///c:/x", "a b.com"]) {
      expect(isSite(text), text).toBe(false);
    }
  });

  it("reads durations", () => {
    expect(["10", "10 min", "1h", "1h30", "2 hours", "1:30"].map(readDuration)).toEqual([10, 10, 60, 90, 120, 90]);
    for (const text of ["", "0", "181", "4h", "soon", "10 km"]) expect(readDuration(text), text).toBeNull();
  });
});
