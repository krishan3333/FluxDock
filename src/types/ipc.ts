/** Mirrors the serialised Rust types in `src-tauri/src`. Keep both in step. */

export interface WindowInfo {
  handle: number;
  title: string;
  minimized: boolean;
  active: boolean;
}

export interface DockApp {
  id: string;
  name: string;
  pinned: boolean;
  active: boolean;
  windows: WindowInfo[];
}

export interface DockSnapshot {
  apps: DockApp[];
}

export interface DockPreferences {
  alwaysOnTop: boolean;
  magnification: boolean;
  /** The last duration chosen for the focus timer. */
  timerMinutes: number;
}

export interface DockState {
  snapshot: DockSnapshot;
  preferences: DockPreferences;
  /** False when the desktop behind the dock cannot be blurred natively. */
  nativeBackdrop: boolean;
}

/** A shape the dock occupies, in physical pixels relative to its window. */
export interface Region {
  x: number;
  y: number;
  width: number;
  height: number;
  radius: number;
  /** Whether the native blur should be drawn behind this shape. */
  blur: boolean;
}

export interface Volume {
  /** Percent, as Windows shows it. */
  level: number;
  muted: boolean;
}

export interface Media {
  title: string;
  artist: string;
  /** Changes whenever the picture does; `null` without one. */
  artwork: number | null;
  playing: boolean;
  canToggle: boolean;
  canNext: boolean;
  canPrevious: boolean;
  /** Correct at the moment it was sent. */
  positionMs: number;
  /** `null` for live streams and players that do not report it. */
  durationMs: number | null;
  rate: number;
}

export type MediaAction = "toggle" | "next" | "previous";

export interface FocusTimer {
  phase: "idle" | "running" | "paused" | "finished";
  durationMs: number;
  /** Correct at the moment it was sent. */
  remainingMs: number;
}

export type TimerAction =
  | { kind: "start"; minutes: number }
  | { kind: "pause" }
  | { kind: "resume" }
  | { kind: "reset" };

export interface Battery {
  percent: number;
  pluggedIn: boolean;
}

export interface IslandState {
  /** `null` when there is no such device. */
  volume: Volume | null;
  microphoneMuted: boolean | null;
  media: Media | null;
  timer: FocusTimer;
}
