import type { DockApp, FoundFile, HubTab, LauncherApp, Place, PowerAction, Screenshot, SystemPage, WebPlace, When } from "../types/ipc";
import { calculate, formatNumber, tidy } from "./calculate";
import { convert } from "./convert";
import { shortFolder } from "./files";
import { score, search } from "./fuzzy";
import { todoRows } from "./reminders";

/** What choosing a row does. `stores/launcherActions.ts` carries it out. */
export type Action =
  | { kind: "copy"; text: string }
  | { kind: "window"; handle: number }
  | { kind: "timer"; minutes: number }
  | { kind: "volume"; level: number }
  | { kind: "brightness"; level: number }
  | { kind: "mute"; muted: boolean }
  | { kind: "awake"; on: boolean }
  | { kind: "power"; action: PowerAction }
  | { kind: "file"; id: number }
  | { kind: "page"; page: SystemPage }
  | { kind: "place"; place: Place; text: string }
  | { kind: "clipboard" }
  | { kind: "todo"; text: string; when: When | null }
  | { kind: "todoList" }
  /** Only says why something cannot be done. */
  | { kind: "explain"; text: string }
  | { kind: "shelf" }
  | { kind: "screenshot"; what: Screenshot }
  | { kind: "showDesktop" }
  | { kind: "editDock" }
  | { kind: "hub"; tab: HubTab }
  | { kind: "settings" };

export interface Row {
  id: string;
  title: string;
  detail?: string;
  /** What Enter does, in a word or two. */
  hint: string;
  /** Shows the icon of this application instead of one for the action. */
  appId?: string;
  action: Action;
  /** Asks once more, because it cannot be undone. */
  confirm?: boolean;
}

export type Section =
  | { kind: "apps"; title: string; apps: LauncherApp[] }
  | { kind: "rows"; title: string; rows: Row[] };

export interface PaletteInputs {
  query: string;
  apps: readonly LauncherApp[];
  docked: readonly DockApp[];
  muted: boolean;
  awake: boolean;
  webSearch: "off" | WebPlace;
  locale?: string;
  hour24?: boolean;
  now?: Date;
}

const MAX_WINDOWS = 5;
const MAX_COMMANDS = 5;
/** Up to 60 only scattered letters match, which is too vague for a command. */
const WHOLE = 61;
/** From here on the match begins a word; long texts lose a point or so. */
const WORD_START = 190;
/** Same as in `island/timer.rs`. */
const MAX_MINUTES = 180;

interface Command {
  name: string;
  /** Other words people might look for. */
  also?: string;
  hint?: string;
  action: Action;
  confirm?: boolean;
}

const page = (name: string, page: SystemPage, also?: string): Command => ({
  name,
  also,
  hint: "Windows settings",
  action: { kind: "page", page },
});

export const fileRow = (file: FoundFile): Row => ({
  id: `file-${file.id}`,
  title: file.name,
  detail: shortFolder(file.folder),
  hint: "Open",
  appId: `found:${file.id}`,
  action: { kind: "file", id: file.id },
});

/** Names an entry. An application can be in several sections. */
export function keyAt(sections: readonly Section[], index: number): string | null {
  for (const section of sections) {
    const entries: readonly { id: string }[] = section.kind === "apps" ? section.apps : section.rows;
    const entry = entries[index];
    if (entry) return `${section.title}/${entry.id}`;
    index -= entries.length;
  }
  return null;
}

/** Where that entry is now, or -1. */
export function indexOfKey(sections: readonly Section[], key: string): number {
  let before = 0;
  for (const section of sections) {
    const entries: readonly { id: string }[] = section.kind === "apps" ? section.apps : section.rows;
    const index = entries.findIndex(({ id }) => `${section.title}/${id}` === key);
    if (index >= 0) return before + index;
    before += entries.length;
  }
  return -1;
}

/** Files arrive a moment later, so they go below what is there already. */
export function withFiles(sections: readonly Section[], found: readonly FoundFile[]): Section[] {
  if (found.length === 0) return [...sections];
  const files: Section = { kind: "rows", title: "Files", rows: found.map(fileRow) };
  return [...sections.slice(0, -1), files, ...sections.slice(-1)];
}

const COMMANDS: readonly Command[] = [
  { name: "Clipboard history", also: "paste copied", action: { kind: "clipboard" } },
  { name: "To-do list", also: "todo list tasks reminders calendar", action: { kind: "todoList" } },
  { name: "File shelf", also: "shelf dropped files", action: { kind: "shelf" } },
  { name: "Screenshot", also: "snip screen capture snipping tool print screen", hint: "Snipping Tool", action: { kind: "screenshot", what: "area" } },
  { name: "Screenshot of a window", also: "snip window capture snipping tool", hint: "Snipping Tool", action: { kind: "screenshot", what: "window" } },
  { name: "Lock", also: "lock screen", action: { kind: "power", action: "lock" } },
  { name: "Sleep", also: "suspend standby", action: { kind: "power", action: "sleep" } },
  { name: "Hibernate", also: "suspend", action: { kind: "power", action: "hibernate" } },
  { name: "Sign out", also: "log off logout", action: { kind: "power", action: "signOut" }, confirm: true },
  { name: "Restart the computer", also: "reboot", action: { kind: "power", action: "restart" }, confirm: true },
  { name: "Shut down the computer", also: "power off turn off", action: { kind: "power", action: "shutDown" }, confirm: true },
  { name: "Show desktop", also: "minimise minimize everything", action: { kind: "showDesktop" } },
  { name: "Task Manager", also: "processes", action: { kind: "page", page: "taskManager" } },
  { name: "Notifications", also: "action center", action: { kind: "page", page: "notifications" } },
  { name: "Quick settings", also: "control center", action: { kind: "page", page: "quickSettings" } },
  { name: "Quick controls", also: "hub night light dark mode do not disturb", action: { kind: "hub", tab: "controls" } },
  { name: "Music and lyrics", also: "hub song player lyrics", action: { kind: "hub", tab: "music" } },
  { name: "Notes", also: "hub note write scratchpad", action: { kind: "hub", tab: "notes" } },
  { name: "Screen time", also: "hub app usage hours", action: { kind: "hub", tab: "screenTime" } },
  { name: "Activity", also: "hub processes kill memory disk usage", action: { kind: "hub", tab: "activity" } },
  { name: "Wallpapers", also: "hub background picture daily", action: { kind: "hub", tab: "wallpapers" } },
  { name: "Tools", also: "hub convert files colour picker", action: { kind: "hub", tab: "tools" } },
  { name: "AI assistants", also: "hub chatgpt claude gemini copilot", action: { kind: "hub", tab: "ai" } },
  { name: "Edit dock", also: "arrange move widgets", action: { kind: "editDock" } },
  { name: "FluxDock settings", also: "dock preferences", action: { kind: "settings" } },
  page("Display", "display", "screen resolution brightness scale monitor"),
  page("Night light", "nightLight", "blue light"),
  page("Sound", "sound", "audio speaker headphones"),
  page("Bluetooth and devices", "bluetooth"),
  page("Network and internet", "network", "wifi ethernet"),
  page("VPN", "vpn"),
  page("Windows Update", "update"),
  page("Installed apps", "apps", "uninstall remove programs"),
  page("Default apps", "defaultApps", "browser file types"),
  page("Startup apps", "startupApps", "autostart"),
  page("Storage", "storage", "disk space cleanup"),
  page("Power and battery", "battery"),
  page("Wallpaper", "wallpaper", "background personalisation"),
  page("Colours", "colors", "colors dark mode light mode theme accent"),
  page("Mouse and touchpad", "mouse", "pointer cursor"),
  page("Typing", "keyboard", "keyboard"),
  page("Language and region", "language"),
  page("Date and time", "dateTime", "clock time zone"),
  page("Printers and scanners", "printers"),
  page("Privacy and security", "privacy"),
  page("Microphone privacy", "microphone"),
  page("Camera privacy", "camera", "webcam"),
  page("About this computer", "about", "system specs name version"),
];

/** Only names in which the query appears as it is typed. */
function whole(query: string, name: string): number {
  const points = score(query, name) ?? 0;
  return points >= WHOLE ? points : 0;
}

/** Other words count a little less than the name itself. */
function commandScore(query: string, { name, also }: Command): number {
  const others = also ? whole(query, also) : 0;
  // The middle of some other word is a coincidence.
  return Math.max(whole(query, name), others >= WORD_START ? 180 : 0);
}

const clean = (text: string) => text.replace(/\s+/g, " ").trim();

/** Reads `10`, `10 min`, `1h`, `1h 30m` and `1:30` as minutes. */
export function readDuration(text: string): number | null {
  const [, hours, colon, h, minutes] =
    /^(?:(\d+):([0-5]\d)|(?:(\d+)\s*h(?:ours?|rs?)?)?\s*(?:(\d+)\s*(?:m(?:in(?:utes?|s)?)?)?)?)$/i.exec(text.trim()) ?? [];
  if (hours === undefined && h === undefined && minutes === undefined) return null;
  const total = Number(hours ?? h ?? 0) * 60 + Number(colon ?? minutes ?? 0);
  return total >= 1 && total <= MAX_MINUTES ? total : null;
}

/** Answers and commands with a number in them. They are never a coincidence. */
function direct(query: string, locale?: string): Row[] {
  const sum = calculate(query);
  if (sum !== null) {
    const text = String(tidy(sum));
    return [{ id: "sum", title: formatNumber(sum, locale), detail: `${query} =`, hint: "Copy", action: { kind: "copy", text } }];
  }
  const converted = convert(query);
  if (converted) {
    // As many digits as are of use, and more for very small results.
    const value = Number(converted.value.toPrecision(Math.abs(converted.value) < 1000 ? 6 : 10));
    const text = String(value);
    return [{
      id: "conversion",
      title: `${formatNumber(value, locale)} ${converted.symbol}`,
      detail: `${query} =`,
      hint: "Copy",
      action: { kind: "copy", text },
    }];
  }
  const [, word, rest = ""] = /^([a-z]+)\s+(.+)$/i.exec(query) ?? [];
  if (word && /^(?:timer|focus)$/i.test(word)) {
    const minutes = readDuration(rest);
    if (minutes) {
      return [{ id: "timer", title: `Start a timer for ${minutes} min`, hint: "Start", action: { kind: "timer", minutes } }];
    }
  }
  const level = /^\d{1,3}\s*%?$/.test(rest) ? parseInt(rest) : 101;
  if (word && level <= 100) {
    const kind = /^vol(?:ume)?$/i.test(word) ? "volume" : /^bright(?:ness)?$/i.test(word) ? "brightness" : null;
    if (kind) return [{ id: kind, title: `Set the ${kind} to ${level}%`, hint: "Set", action: { kind, level } }];
  }
  return [];
}

function windows(query: string, docked: readonly DockApp[]): { row: Row; points: number }[] {
  return docked.flatMap((app) =>
    app.windows.flatMap(({ handle, title }) => {
      // Just below the application itself, which goes by the same name.
      const points = Math.max(whole(query, title), whole(query, app.name) - 5);
      if (points < WHOLE) return [];
      const row: Row = {
        id: `window-${handle}`,
        title,
        detail: app.name,
        hint: "Switch",
        appId: app.id,
        action: { kind: "window", handle },
      };
      return [{ row, points }];
    }),
  );
}

function commands(query: string, { muted, awake }: PaletteInputs): { row: Row; points: number }[] {
  const all: Command[] = [
    ...COMMANDS,
    { name: muted ? "Unmute" : "Mute", also: "mute sound volume", action: { kind: "mute", muted: !muted } },
    { name: awake ? "Stop keeping awake" : "Keep awake", also: "caffeine awake no sleep", action: { kind: "awake", on: !awake } },
  ];
  return all.flatMap((command) => {
    const points = query.length > 1 ? commandScore(query, command) : 0;
    const { name, hint, action, confirm } = command;
    if (!points) return [];
    return [{ row: { id: `command-${name}`, title: name, detail: hint, hint: hint ? "Open" : "Run", action, confirm }, points }];
  });
}

const SITE = /^(?:https?:\/\/\S+|(?:[a-z0-9](?:[a-z0-9-]*[a-z0-9])?\.)+(?<end>[a-z]{2,})(?::\d+)?(?:\/\S*)?)$/i;
/** Names of files and frameworks far more often than of sites. */
const FILE_ENDINGS = /^(?:exe|txt|pdf|docx?|xlsx?|pptx?|png|jpe?g|gif|mp[34]|zip|js|ts|tsx|json|md|py|rs|dll|ini|log|csv)$/i;

export function isSite(text: string): boolean {
  const match = SITE.exec(text);
  return !!match && !FILE_ENDINGS.test(match.groups?.end ?? "");
}

const WEB_NAMES: Record<WebPlace, string> = { google: "Google", bing: "Bing", duckDuckGo: "DuckDuckGo" };

function elsewhere(query: string, webSearch: "off" | WebPlace): Row[] {
  const rows: Row[] = [
    { id: "files", title: `Find files named “${query}”`, detail: "File Explorer", hint: "Search", action: { kind: "place", place: "files", text: query } },
  ];
  if (webSearch !== "off") {
    rows.push({
      id: "web",
      title: `Search the web for “${query}”`,
      detail: WEB_NAMES[webSearch],
      hint: "Search",
      action: { kind: "place", place: webSearch, text: query },
    });
  }
  return rows;
}

const best = <T extends { points: number }>(found: T[], most: number) =>
  found.sort((a, b) => b.points - a.points).slice(0, most);

/**
 * Everything the launcher finds. The group with the best match comes first, so
 * that `lock` locks the computer rather than opening Clock.
 */
export function findAll(inputs: PaletteInputs): Section[] {
  const query = clean(inputs.query);
  if (!query) return [];
  const region = inputs.locale ? { locale: inputs.locale, hour24: inputs.hour24 ?? false } : null;
  const todos = todoRows(query, { now: inputs.now ?? new Date(), region });
  const answers = todos.length ? todos : direct(query, inputs.locale);
  if (isSite(query)) {
    answers.push({ id: "site", title: `Open ${query}`, detail: "Browser", hint: "Open", action: { kind: "place", place: "site", text: query } });
  }
  const apps = search(query, inputs.apps);
  const open = best(windows(query, inputs.docked), MAX_WINDOWS);
  const run = best(commands(query, inputs), MAX_COMMANDS);
  const groups: { section: Section; points: number }[] = [
    { section: { kind: "apps", title: "Applications", apps }, points: apps[0] ? score(query, apps[0].name)! : 0 },
    { section: { kind: "rows", title: "Open windows", rows: open.map(({ row }) => row) }, points: open[0]?.points ?? 0 },
    { section: { kind: "rows", title: "Commands", rows: run.map(({ row }) => row) }, points: run[0]?.points ?? 0 },
  ];
  groups.sort((a, b) => b.points - a.points);
  const sections: Section[] = [
    { kind: "rows", title: "Answer", rows: answers },
    ...groups.map(({ section }) => section),
    { kind: "rows", title: "Look elsewhere", rows: elsewhere(query, inputs.webSearch) },
  ];
  return sections.filter((section) => countOf(section) > 0);
}

export const countOf = (section: Section) =>
  section.kind === "apps" ? section.apps.length : section.rows.length;
