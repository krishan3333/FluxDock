import type { FocusTimer, IslandPreferences, Media } from "../types/ipc";

/** Short-lived news, most important first. */
export const GLANCES = ["volume", "microphone", "battery"] as const;
export type Glance = (typeof GLANCES)[number];

export type IslandMode = "expanded" | Glance | "finished" | "media" | "timer" | "idle";

export interface IslandInputs {
  expanded: boolean;
  /** News that has not timed out yet. */
  glances: readonly Glance[];
  timer: FocusTimer;
  media: Media | null;
  /** Music is playing, or was a moment ago. */
  listening: boolean;
  /** What the user wants to see here. */
  shows: IslandPreferences;
}

export function timerIsActive({ phase }: FocusTimer): boolean {
  return phase === "running" || phase === "paused";
}

/**
 * Decides what the island shows. News covers ongoing activities without
 * replacing them: nothing is remembered here, so when the news times out the
 * activity underneath is simply what remains.
 */
export function islandMode({ expanded, glances, timer, media, listening, shows }: IslandInputs): IslandMode {
  if (expanded) return "expanded";
  const glance = GLANCES.find((kind) => glances.includes(kind) && shows[kind]);
  if (glance) return glance;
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

const WIDTHS: Record<Exclude<IslandMode, "idle" | "media" | "expanded">, number> = {
  volume: 236,
  microphone: 188,
  battery: 172,
  finished: 164,
  timer: 124,
};

export interface IslandSize {
  width: number;
  height: number;
}

export function islandSize(
  mode: IslandMode,
  { timer, media }: Pick<IslandInputs, "timer" | "media">,
  { hasVolume, microphoneMuted, height }: { hasVolume: boolean; microphoneMuted: boolean; height: number },
): IslandSize {
  switch (mode) {
    case "expanded": {
      const rows = [TIMER_HEIGHT];
      if (hasVolume) rows.push(VOLUME_HEIGHT);
      if (media) rows.push(TRACK_HEIGHT, TRANSPORT_HEIGHT);
      if (media?.durationMs) rows.push(PROGRESS_HEIGHT);
      const content = rows.reduce((total, row) => total + row, SECTION_GAP * (rows.length - 1));
      return { width: EXPANDED_WIDTH, height: content + EXPANDED_PADDING * 2 };
    }
    case "idle":
      return { width: (hasVolume ? 92 : height) + (microphoneMuted ? 24 : 0), height };
    case "media":
      return { width: timerIsActive(timer) ? 308 : 244, height };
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
