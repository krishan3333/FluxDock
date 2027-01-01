import type { FocusTimer, InUse, IslandPreferences, Media, Notice } from "../types/ipc";

/** Short-lived news, most important first. */
export const GLANCES = [
  "volume",
  "brightness",
  "capsLock",
  "inUse",
  "microphone",
  "battery",
  "event",
  "bluetooth",
  "bluetoothGone",
  "wifi",
  "notifications",
] as const;
export type Glance = (typeof GLANCES)[number];

export type IslandMode = "expanded" | Glance | "reminder" | "finished" | "media" | "timer" | "idle";

export interface IslandInputs {
  expanded: boolean;
  /** News that has not timed out yet. */
  glances: readonly Glance[];
  /** A reminder is due and waits for an answer. */
  reminding?: boolean;
  timer: FocusTimer;
  media: Media | null;
  /** Music is playing, or was a moment ago. */
  listening: boolean;
  /** What the user wants to see here. */
  shows: IslandPreferences;
}

/** Programs that use the microphone or camera now and did not before. */
export function newlyInUse(now: InUse, before: InUse): boolean {
  const added = (now: string[], before: string[]) => now.some((name) => !before.includes(name));
  return added(now.microphone, before.microphone) || added(now.camera, before.camera);
}

/** `null` while neither is in use. */
export function describeUse({ microphone, camera }: InUse): string | null {
  const names = [...new Set([...camera, ...microphone])];
  if (names.length === 0) return null;
  const device = camera.length && microphone.length ? "camera and microphone" : camera.length ? "camera" : "microphone";
  const who = names.length > 2 ? `${names[0]} and ${names.length - 1} others` : names.join(" and ");
  return `${who} ${names.length > 1 ? "use" : "uses"} the ${device}`;
}

/** What a click on it does, for those who cannot see it. */
export function describeNotice({ app, name, title, text }: Notice): string {
  const content = [title, text].filter(Boolean).join(", ");
  const who = name || "Notification";
  return `${content ? `${who}: ${content}` : who}. ${app ? "Open the app" : "Show all notifications"}`;
}

export function timerIsActive({ phase }: FocusTimer): boolean {
  return phase === "running" || phase === "paused";
}

/**
 * Decides what the island shows. News covers ongoing activities without
 * replacing them: nothing is remembered here, so when the news times out the
 * activity underneath is simply what remains. With the island turned off, only
 * reminders are shown, and nothing may cover those that wait for an answer.
 */
export function islandMode({ expanded, glances, reminding, timer, media, listening, shows }: IslandInputs): IslandMode {
  // An event has a switch of its own, among the calendars.
  const about = glances.includes("event");
  if (!shows.enabled) return reminding ? "reminder" : about ? "event" : "idle";
  if (expanded) return "expanded";
  const glance = GLANCES.find((kind) => glances.includes(kind) && (kind === "event" || shows[kind]));
  if (glance) return glance;
  if (reminding) return "reminder";
  if (timer.phase === "finished") return "finished";
  if (media?.playing && shows.media) return "media";
  if (timerIsActive(timer)) return "timer";
  if (media && listening && shows.media) return "media";
  return "idle";
}

export const EXPANDED_WIDTH = 344;
export const EXPANDED_PADDING = 14;
export const SECTION_GAP = 10;
export const TRACK_HEIGHT = 52;
export const PROGRESS_HEIGHT = 16;
export const TRANSPORT_HEIGHT = 36;
export const VOLUME_HEIGHT = 36;
export const TIMER_HEIGHT = 40;
export const IN_USE_HEIGHT = 20;
export const NOTICES_TITLE_HEIGHT = 22;
export const NOTICE_HEIGHT = 44;
export const REMINDER_HEIGHT = 48;

const WIDTHS: Record<Exclude<IslandMode, "idle" | "media" | "expanded">, number> = {
  volume: 236,
  brightness: 236,
  capsLock: 158,
  bluetooth: 264,
  bluetoothGone: 264,
  wifi: 248,
  inUse: 288,
  microphone: 188,
  battery: 172,
  notifications: 320,
  event: 300,
  reminder: 400,
  finished: 164,
  timer: 124,
};

export interface IslandSize {
  width: number;
  height: number;
}

interface Devices {
  hasVolume: boolean;
  microphoneMuted: boolean;
  awake: boolean;
  /** Something uses the microphone or the camera. */
  inUse: boolean;
  /** How many notifications are listed. */
  notices: number;
  reminding?: boolean;
  /** The words of the song may be shown, which need more room than its name. */
  lyrics?: boolean;
  height: number;
}

export function islandSize(
  mode: IslandMode,
  { timer, media }: Pick<IslandInputs, "timer" | "media">,
  { hasVolume, microphoneMuted, awake, inUse, notices, reminding, lyrics, height }: Devices,
): IslandSize {
  switch (mode) {
    case "expanded": {
      const rows = [TIMER_HEIGHT];
      if (hasVolume) rows.push(VOLUME_HEIGHT);
      if (media) rows.push(TRACK_HEIGHT, TRANSPORT_HEIGHT);
      if (media?.durationMs) rows.push(PROGRESS_HEIGHT);
      if (inUse) rows.push(IN_USE_HEIGHT);
      if (notices) rows.push(NOTICES_TITLE_HEIGHT + notices * NOTICE_HEIGHT);
      if (reminding) rows.push(REMINDER_HEIGHT);
      const content = rows.reduce((total, row) => total + row, SECTION_GAP * (rows.length - 1));
      return { width: EXPANDED_WIDTH, height: content + EXPANDED_PADDING * 2 };
    }
    case "idle":
      return { width: (hasVolume ? 92 : height) + (microphoneMuted ? 24 : 0) + (awake ? 24 : 0), height };
    case "media":
      return { width: (timerIsActive(timer) ? 308 : 244) + (lyrics ? 56 : 0), height };
    default:
      return { width: WIDTHS[mode], height };
  }
}

export function positionAt(media: Media, elapsedMs: number): number {
  const position = media.positionMs + (media.playing ? elapsedMs * media.rate : 0);
  return Math.max(0, Math.min(media.durationMs ?? Infinity, position));
}

export function remainingAt(timer: FocusTimer, elapsedMs: number): number {
  return Math.max(0, timer.remainingMs - (timer.phase === "running" ? elapsedMs : 0));
}

/** `83000` becomes `1:23`; hours appear only when needed. */
export function formatClock(totalSeconds: number): string {
  const pad = (value: number) => String(value).padStart(2, "0");
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = pad(Math.floor(totalSeconds % 60));
  return hours > 0 ? `${hours}:${pad(minutes)}:${seconds}` : `${minutes}:${seconds}`;
}
