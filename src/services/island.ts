import { invoke } from "@tauri-apps/api/core";
import type { IslandState, MediaAction, Notices, TimerAction } from "../types/ipc";

/** Typed wrappers around the Dynamic Island's commands. */
export const island = {
  state: () => invoke<IslandState>("island_state"),
  artwork: () => invoke<ArrayBuffer>("media_artwork"),
  controlMedia: (action: MediaAction) => invoke<void>("control_media", { action }),
  setVolume: (level: number) => invoke<void>("set_volume", { level }),
  setMuted: (muted: boolean) => invoke<void>("set_muted", { muted }),
  /** Keeps the computer and its screen on. */
  keepAwake: (on: boolean) => invoke<void>("keep_awake", { on }),
  notices: () => invoke<Notices>("notifications"),
  /** Shows the application it came from. */
  openNotice: (id: string) => invoke<void>("open_notification", { id }),
  /** Windows keeps its own list. */
  clearNotices: () => invoke<void>("clear_notifications"),
  controlTimer: (action: TimerAction) => invoke<void>("control_timer", { action }),
};

let meters = 0;

function setMetering(on: boolean) {
  invoke<void>("set_metering", { on }).catch((error: unknown) =>
    console.error("Could not change level metering", error),
  );
}

/** Asks for `island:level` events until the returned function is called. */
export function startMeter(): () => void {
  if (meters++ === 0) setMetering(true);
  return () => {
    if (--meters === 0) setMetering(false);
  };
}
