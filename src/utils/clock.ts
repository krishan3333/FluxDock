import type { ClockFormat } from "../types/ipc";

/** The part of it that matters for dates and times. */
export type TimeFormat = Pick<ClockFormat, "locale" | "hour24">;

export function formatTime(date: Date, region: TimeFormat | null): string {
  return date.toLocaleTimeString(region?.locale, {
    hour: "numeric",
    minute: "2-digit",
    ...(region?.hour24 ? { hourCycle: "h23" } : { hour12: true }),
  });
}
