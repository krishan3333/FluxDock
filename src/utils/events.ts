import type { CalendarEvent } from "../types/ipc";
import { formatTime, type TimeFormat } from "./clock";

const DAY = 24 * 60;

/** The colours a calendar can have. Each theme gives them its own lightness. */
const HUES = [
  { name: "Blue", hue: 250 },
  { name: "Green", hue: 150 },
  { name: "Orange", hue: 55 },
  { name: "Pink", hue: 350 },
  { name: "Purple", hue: 300 },
  { name: "Teal", hue: 195 },
  { name: "Yellow", hue: 95 },
  { name: "Red", hue: 25 },
] as const;

export const COLOUR_NAMES = HUES.map(({ name }) => name);

export const colourOf = (index: number) =>
  `oklch(from var(--color-accent) l 0.15 ${HUES[index % HUES.length]!.hue})`;

/** Days since 1970 on the user's calendar. */
export const dayNumber = (date: Date) => Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) / 86_400_000;

/** The moment a time from the backend stands for. */
export function dateOf(minutes: number): Date {
  const utc = new Date(minutes * 60_000);
  return new Date(
    utc.getUTCFullYear(),
    utc.getUTCMonth(),
    utc.getUTCDate(),
    utc.getUTCHours(),
    utc.getUTCMinutes(),
  );
}

/** The events of each day from `first` up to `last`, whole days before the others. */
export function eventsByDay(events: readonly CalendarEvent[], first: number, last: number): Map<number, CalendarEvent[]> {
  const days = new Map<number, CalendarEvent[]>();
  for (const event of events) {
    const from = Math.max(first, Math.floor(event.start / DAY));
    // One that ends at midnight is not part of the next day.
    const to = Math.min(last, Math.floor((Math.max(event.end, event.start + 1) - 1) / DAY));
    for (let day = from; day <= to; day++) {
      const list = days.get(day);
      if (list) list.push(event);
      else days.set(day, [event]);
    }
  }
  for (const list of days.values()) {
    list.sort((a, b) => Number(b.allDay) - Number(a.allDay) || a.start - b.start || a.title.localeCompare(b.title));
  }
  return days;
}

/** When an event is on a given day, such as "9:30 – 10:00". */
export function describeTime(event: CalendarEvent, day: number, region: TimeFormat | null): string {
  const starts = event.start >= day * DAY;
  const ends = event.end <= (day + 1) * DAY;
  if (event.allDay || (!starts && !ends)) return "All day";
  const time = (minutes: number) => formatTime(dateOf(minutes), region);
  if (!starts) return `Until ${time(event.end)}`;
  if (!ends) return `From ${time(event.start)}`;
  return event.end > event.start ? `${time(event.start)} – ${time(event.end)}` : time(event.start);
}

export const isOver = (event: CalendarEvent, now: Date) => dateOf(Math.max(event.end, event.start)) <= now;

/** Such as "In 10 min · 14:30". */
export function describeSoon(start: number, now: Date, region: TimeFormat | null): string {
  const date = dateOf(start);
  const minutes = Math.ceil((date.getTime() - now.getTime()) / 60_000);
  return `${minutes > 0 ? `In ${minutes} min` : "Now"} · ${formatTime(date, region)}`;
}
