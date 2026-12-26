import type { ClockFormat } from "../types/ipc";

export function formatTime(date: Date, region: ClockFormat | null): string {
  return date.toLocaleTimeString(region?.locale, {
    hour: "numeric",
    minute: "2-digit",
    ...(region?.hour24 ? { hourCycle: "h23" } : { hour12: true }),
  });
}
