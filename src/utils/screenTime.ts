import type { DaySpan, ScreenTime } from "../types/ipc";

// Days are counted from 1 January 1970, as on the native side. In universal time
// every day is as long as the others.
const DAY = 86_400_000;
const MINUTE = 60_000;
const HOUR = 60 * MINUTE;

export type Scale = "day" | "week" | "month" | "year";

/** What is looked at: `at` is one of its days, and the last one of a week. */
export interface Period {
  scale: Scale;
  at: number;
}

/** As a date in universal time. */
export const dateOf = (day: number) => new Date(day * DAY);

const dayOf = (year: number, month: number, date = 1) => Date.UTC(year, month, date) / DAY;

export function spanOf({ scale, at }: Period): DaySpan {
  const date = dateOf(at);
  const year = date.getUTCFullYear();
  const month = date.getUTCMonth();
  switch (scale) {
    case "day":
      return [at, at];
    case "week":
      // Not a calendar's week, which would be empty every Monday.
      return [at - 6, at];
    case "month":
      return [dayOf(year, month), dayOf(year, month + 1) - 1];
    case "year":
      return [dayOf(year, 0), dayOf(year + 1, 0) - 1];
  }
}

/** Forward or back by one. */
export function moved(period: Period, by: 1 | -1, today: number): Period {
  const [from, to] = spanOf(period);
  const at = by > 0 ? to + (period.scale === "week" ? 7 : 1) : from - 1;
  return { ...period, at: Math.min(at, today) };
}

/** Back to the first day that is kept, and forward to today. */
export function canMove(period: Period, by: 1 | -1, first: number | null, today: number): boolean {
  const [from, to] = spanOf(period);
  return by > 0 ? to < today : first !== null && first < from;
}

/** Another length around the same days, or around today if they are the latest. */
export function scaled(period: Period, scale: Scale, today: number): Period {
  return { scale, at: Math.min(spanOf(period)[1], today) };
}

/**
 * Which days to compare with which. Today is not over, so it is left out, and
 * only as many days before count. `null` for a single day, which is compared by
 * the hour.
 */
export function compared(period: Period, today: number): { these: DaySpan; before: DaySpan } | null {
  if (period.scale === "day") return null;
  const [from, to] = spanOf(period);
  const end = Math.min(to, today - 1);
  if (end < from) return null;
  const earlier = period.scale === "week" ? { scale: period.scale, at: from - 1 } : moved(period, -1, today);
  const [first, last] = spanOf(earlier);
  if (period.scale === "week") return { these: [from, end], before: [from - (end - from + 1), from - 1] };
  const whole = end === to;
  return { these: [from, end], before: [first, whole ? last : Math.min(first + end - from, last)] };
}

export interface Comparison {
  trend: "more" | "less" | "same";
  text: string;
}

const SCALE_WORDS = {
  week: "than in the days before",
  month: "than in the month before",
  year: "than in the year before",
};

/** `null` when there is nothing fair to compare with. */
export function compare(period: Period, data: ScreenTime): Comparison | null {
  const { first, today, minute, totals } = data;
  if (first === null) return null;
  if (period.scale !== "day") {
    const spans = compared(period, today);
    const [these = 0, before = 0] = totals;
    if (!spans || first > spans.before[0] || before === 0) return null;
    const percent = Math.round((these / before - 1) * 100);
    if (Math.abs(percent) < 3) return { trend: "same", text: "About as much as before" };
    const trend = percent > 0 ? "more" : "less";
    return { trend, text: `${Math.abs(percent)}% ${trend} ${SCALE_WORDS[period.scale]}` };
  }
  if (first >= period.at) return null;
  const current = period.at === today;
  // Yesterday only up to this time of day.
  const share = (hour: number) => (current ? Math.min(Math.max(minute / 60 - hour, 0), 1) : 1);
  const before = data.hoursBefore.reduce((sum, time, hour) => sum + time * share(hour), 0);
  const now = data.hours.reduce((sum, { time }) => sum + time, 0);
  const words = current ? "yesterday by this time" : "the day before";
  const difference = now - before;
  if (Math.abs(difference) < 5 * MINUTE) return { trend: "same", text: `About as much as ${words}` };
  const trend = difference > 0 ? "more" : "less";
  return { trend, text: `${timeText(Math.abs(difference))} ${trend} than ${words}` };
}

/** Such as "2 h 5 min". */
export function timeText(time: number): string {
  const minutes = Math.floor(time / MINUTE);
  if (minutes === 0) return time > 0 ? "Under 1 min" : "0 min";
  const hours = Math.floor(minutes / 60);
  // Minutes stop to matter at some point.
  if (hours >= 100 || minutes % 60 === 0) return `${hours} h`;
  return hours > 0 ? `${hours} h ${minutes % 60} min` : `${minutes} min`;
}

const format = (day: number, locale: string | undefined, options: Intl.DateTimeFormatOptions) =>
  dateOf(day).toLocaleDateString(locale, { ...options, timeZone: "UTC" });

/** Such as "Friday, 1 January". */
export const dayName = (day: number, locale: string | undefined) =>
  format(day, locale, { weekday: "long", day: "numeric", month: "long" });

export const weekdayName = (day: number, locale: string | undefined) => format(day, locale, { weekday: "short" });

export const monthName = (day: number, locale: string | undefined, length: "long" | "short" = "long") =>
  format(day, locale, { month: length });

export function periodName(period: Period, today: number, locale: string | undefined): string {
  const [from, to] = spanOf(period);
  switch (period.scale) {
    case "day":
      if (from === today) return "Today";
      if (from === today - 1) return "Yesterday";
      return format(from, locale, { weekday: "short", day: "numeric", month: "short" });
    case "week": {
      if (to === today) return "Last 7 days";
      const short = (day: number) => format(day, locale, { day: "numeric", month: "short" });
      return `${short(from)} – ${short(to)}`;
    }
    case "month":
      return format(from, locale, { month: "long", year: "numeric" });
    case "year":
      return format(from, locale, { year: "numeric" });
  }
}

/** The months of a year and what was counted in them. */
export function byMonth(year: number, days: ScreenTime["days"]): { day: number; time: number; days: number }[] {
  const first = dateOf(year).getUTCFullYear();
  const months = Array.from({ length: 12 }, (_, month) => ({ day: dayOf(first, month), time: 0, days: 0 }));
  for (const { day, time } of days) {
    const date = dateOf(day);
    const month = date.getUTCFullYear() === first ? months[date.getUTCMonth()] : undefined;
    if (!month || time === 0) continue;
    month.time += time;
    month.days += 1;
  }
  return months;
}

const STEPS = [15 * MINUTE, 30 * MINUTE, ...[1, 2, 3, 4, 6, 8, 12, 24, 50, 100, 200, 500].map((hours) => hours * HOUR)];

/** Round values for the lines of a chart, from the lowest to above `most`. */
export function scaleFor(most: number): number[] {
  const step = STEPS.find((step) => most <= step * 3) ?? STEPS.at(-1)!;
  const count = Math.max(1, Math.ceil(most / step));
  return Array.from({ length: count }, (_, index) => (index + 1) * step);
}

/** How strong a day is coloured, from 0 for nothing to 4 for the longest ones. */
export function heat(time: number, most: number): 0 | 1 | 2 | 3 | 4 {
  if (time < MINUTE || most <= 0) return 0;
  return Math.min(4, Math.max(1, Math.ceil((time / most) * 4))) as 1 | 2 | 3 | 4;
}
