import { invoke } from "@tauri-apps/api/core";
import type { DaySpan, ScreenTime } from "../types/ipc";

/** Typed wrappers around the commands of screen time. */
export const screenTime = {
  /** What was counted in `span`, and the sums of other ones. */
  read: ([from, to]: DaySpan, totals: DaySpan[]) => invoke<ScreenTime>("screen_time", { from, to, totals }),
  deleteAll: () => invoke<void>("delete_screen_time"),
};
