import type { Due, LocalTime, Todo, When } from "../types/ipc";
import { firstWeekday, formatDuration, sameDay } from "./calendar";
import { formatTime, type TimeFormat } from "./clock";
import type { Row } from "./palette";

/** Same as in `todos/list.rs`. */
export const MAX_TEXT = 200;
const MAX_YEARS = 5;
/** For reminders with a day but no time. */
const USUAL_HOUR = 9;

const NEEDS_TIME = "What time today? Add one, such as “at 18:30”";
const TOO_FAR = "That is more than five years away";
const NO_REPEATS = "Reminders cannot repeat yet. Set one for a single time";

export interface Reading {
  text: string;
  when: When | null;
  /** Why the time cannot be used, in words for the user. */
  problem?: string;
  /** Something about the time they might not expect. */
  note?: string;
}

interface Context {
  now: Date;
  region: TimeFormat | null;
}

/** What has been understood of a time so far. */
interface Parts {
  /** Seconds from now. */
  after?: number;
  /** Midnights of the days it could be, earliest first. */
  days?: Date[];
  /** Today was named, rather than being the first day that fits. */
  today?: boolean;
  /** Only a weekday was named, and it is that day today. */
  thisWeekday?: boolean;
  part?: DayPart;
  time?: ClockTime;
  problem?: string;
}

type DayPart = "morning" | "afternoon" | "evening" | "night";

interface ClockTime {
  hour: number;
  minute: number;
  /** `6` can be in the morning or in the evening, `06:00` and `6 am` cannot. */
  open: boolean;
  /** Midnight ends the day that was named. */
  endOfDay?: boolean;
  /** `in 2 days` is about the day, so `at 9` replaces the time of now. */
  guess?: boolean;
}

const PART_HOURS: Record<DayPart, number> = { morning: 9, afternoon: 15, evening: 19, night: 20 };

const NUMBERS: Record<string, number> = {
  a: 1, an: 1, one: 1, two: 2, three: 3, four: 4, five: 5, six: 6, seven: 7, eight: 8, nine: 9, ten: 10,
  fifteen: 15, twenty: 20, thirty: 30, forty: 40, fifty: 50,
};
const NUMBER = `\\d+(?:\\.\\d+)?|${Object.keys(NUMBERS).sort((a, b) => b.length - a.length).join("|")}`;
const UNIT =
  "seconds?|secs?|s|minutes?|mins?|months?|m|hours?|hrs?|h|days?|d|weeks?|w|years?";
const MONTHS = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
const MONTH =
  "jan(?:uary)?|feb(?:ruary)?|mar(?:ch)?|apr(?:il)?|may|june?|july?|aug(?:ust)?|sept?(?:ember)?|oct(?:ober)?|nov(?:ember)?|dec(?:ember)?";
const WEEKDAYS = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
const WEEKDAY = "sunday|monday|tuesday|wednesday|thursday|friday|saturday";
const SHORT_WEEKDAY = "sun|mon|tues?|wed|thu(?:rs?)?|fri|sat";

/** Matches at the beginning only, and only whole words. */
const pattern = (source: string) => new RegExp(`^(?:${source})(?=[\\s,]|$)`, "i");

const HALF_HOUR = pattern("(?:in|after)\\s+half\\s+an?\\s+hour");
const FIRST_AMOUNT = pattern(`(?:in|after)\\s+(${NUMBER})\\s*(${UNIT})(\\s+and\\s+a\\s+half)?`);
/** `1h30m` has no space in between. */
const JOINED_AMOUNT = /^(?:in|after)\s+(\d+)\s*h(?:ours?|rs?)?\s*(\d+)\s*(?:m(?:in(?:ute)?s?)?)?(?=[\s,]|$)/i;
const NEXT_AMOUNT = pattern(`\\s*(?:,\\s*)?(?:and\\s+)?(\\d+(?:\\.\\d+)?)\\s*(${UNIT})`);

const NAMED_DAY = pattern("(?:by\\s+)?(?:(?:the\\s+)?day\\s+after\\s+tomorrow|today|tonight|tomorrow|tmrw|tmr)");
const NEXT_WEEK = pattern(`next\\s+week(?:,?\\s+(?:on\\s+)?(${WEEKDAY}))?`);
const WEEKDAY_NEXT_WEEK = pattern(`(?:(?:on|by)\\s+)?(${WEEKDAY})(?:,|\\s+of)?\\s+next\\s+week`);
const WEEKDAY_WITH = pattern(`((?:(?:on|by|this|next)\\s+)+)(${WEEKDAY}|${SHORT_WEEKDAY})`);
const WEEKDAY_ALONE = pattern(`()(${WEEKDAY})`);
const WEEKDAY_SHORT = pattern(`()(${SHORT_WEEKDAY})`);
const DAY_MONTH = pattern(`(?:(?:on|by)\\s+)?(?:the\\s+)?(\\d{1,2})(?:st|nd|rd|th)?\\s+(?:of\\s+)?(${MONTH})(?:,?\\s+(\\d{4}))?`);
const MONTH_DAY = pattern(`(?:(?:on|by)\\s+)?(${MONTH})\\s+(?:the\\s+)?(\\d{1,2})(?:st|nd|rd|th)?(?:,?\\s+(\\d{4}))?`);
const ISO_DAY = pattern("(?:(?:on|by)\\s+)?(\\d{4})-(\\d{1,2})-(\\d{1,2})");
/** Without a word before it, this is a fraction as often as a date. */
const SLASH_DAY = pattern("(?:on|by)\\s+(\\d{1,2})/(\\d{1,2})(?:/(\\d{4}|\\d{2}))?");
const SLASH_ALONE = pattern("(\\d{1,2})/(\\d{1,2})(?:/(\\d{4}|\\d{2}))?");
const DAY_ONLY = pattern("(?:on|by)\\s+the\\s+(\\d{1,2})(?:st|nd|rd|th)");
/** After a weekday, as in `on friday the 1st`. */
const DAY_ONLY_ALONE = pattern("(?:the\\s+)?(\\d{1,2})(?:st|nd|rd|th)");

const PART = pattern("(this|in\\s+the|at)\\s+(morning|afternoon|evening|night)");
const PART_ALONE = pattern("()(morning|afternoon|evening|night)");
const NOON = pattern("(?:(?:at|by)\\s+)?(noon|midday|midnight)");
const TIME = pattern("(at\\s+|by\\s+|@\\s*)?(\\d{1,2})(?:([:.])(\\d{2}))?(?:\\s*o['’]?clock|\\s*(am|pm|a\\.m\\.?|p\\.m\\.?))?");

const midnight = (date: Date, days = 0) => new Date(date.getFullYear(), date.getMonth(), date.getDate() + days);

/** `null` when the month has no such day. */
function dateOf(year: number, month: number, day: number): Date | null {
  const date = new Date(year, month, day);
  return date.getFullYear() === year && date.getMonth() === month && date.getDate() === day ? date : null;
}

const longDate = (date: Date) => date.toLocaleDateString("en", { day: "numeric", month: "long", year: "numeric" });

const weekdayIndex = (name: string) => WEEKDAYS.indexOf(name.slice(0, 3).toLowerCase());
const monthIndex = (name: string) => MONTHS.indexOf(name.slice(0, 3).toLowerCase());

function calendarDay(day: number, month: number, year: string | undefined, today: Date): Partial<Parts> {
  // No day is left to look for, but a time that follows is part of it.
  const fail = (problem: string) => ({ days: [], problem });
  if (month < 0 || month > 11) return fail(`There is no month ${month + 1}`);
  const name = new Date(2000, month, 1).toLocaleDateString("en", { month: "long" });
  if (year) {
    const date = dateOf(Number(year.length === 2 ? `20${year}` : year), month, day);
    return date ? { days: [date] } : fail(`There is no ${day} ${name} ${year}`);
  }
  // Long enough to find the next leap year.
  const years = Array.from({ length: 9 }, (_, index) => today.getFullYear() + index);
  const days = years.flatMap((year) => dateOf(year, month, day) ?? []);
  return days.length ? { days } : fail(`There is no ${day} ${name}`);
}

/** Whether `1/2` is in January or in February. */
function dayComesFirst(locale: string | undefined): boolean {
  const parts = new Intl.DateTimeFormat(locale, { day: "numeric", month: "numeric" }).formatToParts();
  return parts.find(({ type }) => type === "day" || type === "month")?.type === "day";
}

type Match = { length: number; parts: Partial<Parts> };

/** `in 20 min`, `in 1h 30m`, `in 2 weeks`. */
function matchAmount(text: string, now: Date): Match | null {
  const half = HALF_HOUR.exec(text);
  if (half) return { length: half[0].length, parts: { after: 1800 } };
  const joined = JOINED_AMOUNT.exec(text);
  const first = joined ?? FIRST_AMOUNT.exec(text);
  if (!first) return null;
  let length = first[0].length;
  const fail = (problem: string) => ({ length, parts: { days: [], problem } });
  let [seconds, days, months] = [0, 0, 0];
  const add = (amount: number, unit: string) => {
    const name = unit.toLowerCase();
    if (/^mo/.test(name)) months += amount;
    else if (/^y/.test(name)) months += amount * 12;
    else if (/^w/.test(name)) days += amount * 7;
    else if (/^d/.test(name)) days += amount;
    else seconds += amount * (/^h/.test(name) ? 3600 : /^m/.test(name) ? 60 : 1);
  };
  if (joined) seconds = Number(joined[1]) * 3600 + Number(joined[2]) * 60;
  else add((NUMBERS[first[1]!.toLowerCase()] ?? Number(first[1])) + (first[3] ? 0.5 : 0), first[2]!);
  for (let more; (more = NEXT_AMOUNT.exec(text.slice(length))); length += more[0].length) add(Number(more[1]), more[2]!);

  if (!days && !months) {
    const after = Math.round(seconds);
    if (after < 1) return fail("That is now. Choose a time that is still to come");
    return after > MAX_YEARS * 366 * 86_400 ? fail(TOO_FAR) : { length, parts: { after } };
  }
  // Days are counted on the calendar: they are not always 24 hours long.
  if (days % 1 || months % 1) return fail("Use whole days, weeks and months");
  if (months > MAX_YEARS * 12 || days > MAX_YEARS * 366) return fail(TOO_FAR);
  const last = new Date(now.getFullYear(), now.getMonth() + months + 1, 0).getDate();
  const day = Math.min(now.getDate(), last) + days;
  const at = new Date(now.getFullYear(), now.getMonth() + months, day, now.getHours(), now.getMinutes(), seconds);
  const time = { hour: at.getHours(), minute: at.getMinutes(), open: false, guess: seconds === 0 };
  return { length, parts: { days: [midnight(at)], time } };
}

const found = (match: RegExpExecArray, parts: Partial<Parts>): Match => ({ length: match[0].length, parts });

function matchDay(text: string, context: Context, loose: boolean): Match | null {
  const { now, region } = context;
  const today = midnight(now);

  const named = NAMED_DAY.exec(text);
  if (named) {
    const name = named[0].toLowerCase();
    if (name.includes("after")) return found(named, { days: [midnight(now, 2)] });
    if (/tm|tomorrow/.test(name)) return found(named, { days: [midnight(now, 1)] });
    return found(named, { days: [today], today: true, ...(name.includes("tonight") ? { part: "night" } : {}) });
  }
  const nextWeek = NEXT_WEEK.exec(text);
  const inNextWeek = WEEKDAY_NEXT_WEEK.exec(text) ?? (nextWeek?.[1] ? nextWeek : null);
  if (inNextWeek) {
    const first = firstWeekday(region?.locale);
    const since = (day: number) => (day - first + 7) % 7;
    return found(inNextWeek, { days: [midnight(now, 7 - since(now.getDay()) + since(weekdayIndex(inNextWeek[1]!)))] });
  }
  if (nextWeek) return found(nextWeek, { days: [midnight(now, 7)] });

  const weekday = WEEKDAY_WITH.exec(text) ?? WEEKDAY_ALONE.exec(text) ?? (loose ? WEEKDAY_SHORT.exec(text) : null);
  if (weekday) {
    const index = weekdayIndex(weekday[2]!);
    const dated = matchDateOf(index, text.slice(weekday[0].length), context, loose || weekday[1] !== "");
    if (dated) return { ...dated, length: weekday[0].length + dated.length };
    const ahead = (index - now.getDay() + 7) % 7;
    const days = [midnight(now, ahead), midnight(now, ahead + 7)];
    if (ahead === 0 && /next/i.test(weekday[1]!)) days.shift();
    return found(weekday, { days, thisWeekday: ahead === 0 && days.length > 1 });
  }
  return matchDate(text, context, loose);
}

/** The date after a weekday, as in `friday, 1 january`. */
function matchDateOf(weekday: number, text: string, context: Context, loose: boolean): Match | null {
  const gap = /^[\s,]*/.exec(text)![0].length;
  const rest = text.slice(gap);
  const only = loose ? DAY_ONLY_ALONE.exec(rest) : null;
  const date = matchDate(rest, context, loose) ?? (only && found(only, dayOfMonth(Number(only[1]), context.now)));
  if (!date) return null;
  const length = gap + date.length;
  const days = date.parts.days ?? [];
  if (!days.length) return { length, parts: date.parts };
  const isRight = (day: Date) => day.getDay() === weekday;
  if (only) {
    const right = days.filter(isRight);
    if (right.length) return { length, parts: { days: right } };
  }
  // Rather than in the year in which they happen to agree.
  const day = days.find((day) => day >= midnight(context.now)) ?? days.at(-1)!;
  if (isRight(day)) return { length, parts: { days: [day] } };
  // `friday 1/2` may go on with `price`.
  if (SLASH_ALONE.test(rest)) return null;
  const name = day.toLocaleDateString("en", { weekday: "long" });
  return { length, parts: { days: [], problem: `${longDate(day)} is a ${name}` } };
}

/** That day of this month and the coming ones. */
function dayOfMonth(day: number, now: Date): Partial<Parts> {
  const months = Array.from({ length: 13 }, (_, index) => new Date(now.getFullYear(), now.getMonth() + index, 1));
  const days = months.flatMap((month) => dateOf(month.getFullYear(), month.getMonth(), day) ?? []);
  return { days, ...(days.length ? {} : { problem: `No month has a day ${day}` }) };
}

function matchDate(text: string, { now, region }: Context, loose: boolean): Match | null {
  const today = midnight(now);
  const dayMonth = DAY_MONTH.exec(text);
  if (dayMonth) return found(dayMonth, calendarDay(Number(dayMonth[1]), monthIndex(dayMonth[2]!), dayMonth[3], today));
  const monthDay = MONTH_DAY.exec(text);
  if (monthDay) return found(monthDay, calendarDay(Number(monthDay[2]), monthIndex(monthDay[1]!), monthDay[3], today));
  const iso = ISO_DAY.exec(text);
  if (iso) return found(iso, calendarDay(Number(iso[3]), Number(iso[2]) - 1, iso[1], today));
  const slash = SLASH_DAY.exec(text) ?? (loose ? SLASH_ALONE.exec(text) : null);
  if (slash) {
    const [day, month] = dayComesFirst(region?.locale) ? [slash[1], slash[2]] : [slash[2], slash[1]];
    return found(slash, calendarDay(Number(day), Number(month) - 1, slash[3], today));
  }
  const only = DAY_ONLY.exec(text);
  return only ? found(only, dayOfMonth(Number(only[1]), now)) : null;
}

function matchTime(text: string): Match | null {
  const noon = NOON.exec(text);
  if (noon) {
    const night = noon[1]!.toLowerCase() === "midnight";
    return { length: noon[0].length, parts: { time: { hour: night ? 0 : 12, minute: 0, open: false, endOfDay: night } } };
  }
  const match = TIME.exec(text);
  if (!match) return null;
  const [all, before, hours, separator, minutes = "0", half] = match;
  // A number by itself is not a time, and neither is `3.50`.
  if (!before && !half && separator !== ":") return null;
  const [written, minute] = [Number(hours), Number(minutes)];
  const impossible = minute > 59 || (half ? written < 1 || written > 12 : written > 23);
  if (impossible) {
    if (!before) return null;
    return { length: all.length, parts: { problem: `There is no such time as ${all.slice(before.length).trim()}` } };
  }
  const hour = half ? (written % 12) + (/^p/i.test(half) ? 12 : 0) : written;
  const open = !half && !hours!.startsWith("0") && written >= 1 && written <= 11;
  return { length: all.length, parts: { time: { hour, minute, open } } };
}

/** Reads as much of a time as there is at the beginning of a text. */
function scan(text: string, context: Context, loose: boolean, known: Parts = {}): { length: number; parts: Parts } | null {
  let parts: Parts = { ...known };
  let length = 0;
  for (;;) {
    const gap = /^[\s,]*/.exec(text.slice(length))![0].length;
    const rest = text.slice(length + gap);
    const timed = parts.after !== undefined || (parts.time !== undefined && !parts.time.guess);
    let match: Match | null = null;
    if (!parts.days && !timed && !parts.part) match = matchAmount(rest, context.now);
    if (!match && !parts.days && parts.after === undefined) match = matchDay(rest, context, loose);
    if (!match && !parts.days && parts.after === undefined) {
      // `at 9 in 2 days`: only the day is still unknown.
      const { length = 0, parts: { days, problem, time } = {} } = matchAmount(rest, context.now) ?? {};
      if (days && (problem || time?.guess)) match = { length, parts: { days, problem } };
    }
    if (!match && !timed) match = matchTime(rest);
    if (!match && !parts.part && parts.after === undefined) {
      const part = PART.exec(rest) ?? (parts.days ? PART_ALONE.exec(rest) : null);
      if (part) {
        const today = /this|at/i.test(part[1]!) && !parts.days;
        const name = part[2]!.toLowerCase() as DayPart;
        match = { length: part[0].length, parts: { part: name, ...(today ? { days: [midnight(context.now)], today } : {}) } };
      }
    }
    if (!match) break;
    parts = { ...parts, ...match.parts, problem: parts.problem ?? match.parts.problem };
    length += gap + match.length;
    if (parts.problem && !parts.days) break;
  }
  return length > 0 ? { length, parts } : null;
}

/** The hours a time could mean on some day, most likely first. Hours above 23 are the next day. */
function hoursOf(time: ClockTime, { part, today, days }: Parts, hour24: boolean): number[] {
  const { hour, open, endOfDay } = time;
  if (endOfDay) return today || part === "night" ? [24] : [0];
  if (part === "night" && (hour < 5 || hour === 12)) {
    // A night goes on into the next day, and may already have done so.
    const small = hour % 12;
    return !days || today ? [small, small + 24] : [small + 24];
  }
  if (!open) return [hour];
  if (part === "night") return [hour + 12];
  if (part) return part === "morning" ? [hour] : [hour + 12];
  if (hour24) return [hour];
  // Whichever comes next, unless a later day was named. Few mean the small hours.
  if (!days || today) return [hour, hour + 12];
  return hour <= 5 ? [hour + 12] : [hour];
}

const local = (date: Date): LocalTime => ({
  year: date.getFullYear(),
  month: date.getMonth() + 1,
  day: date.getDate(),
  hour: date.getHours(),
  minute: date.getMinutes(),
});

const wholeDay = (date: Date): When => {
  const { year, month, day } = local(date);
  return { kind: "day", year, month, day };
};

/** Turns what was understood into one time that is still to come. */
function settle(parts: Parts, { now, region }: Context, remind: boolean): Omit<Reading, "text"> {
  const fail = (problem: string) => ({ when: null, problem });
  if (parts.problem) return fail(parts.problem);
  if (parts.after !== undefined) return { when: { kind: "after", seconds: parts.after } };
  const furthest = new Date(now.getFullYear() + MAX_YEARS, now.getMonth(), now.getDate());
  const today = midnight(now);
  const days = parts.days ?? [today, midnight(now, 1)];
  const time = parts.time?.guess && !remind ? undefined : parts.time;

  if (!time && !parts.part && !remind) {
    // On a Friday, `friday` is the next one.
    const day = days.find((day) => day > today || (sameDay(day, today) && !parts.thisWeekday));
    if (!day) return fail("That day has already passed");
    return day > furthest ? fail(TOO_FAR) : { when: wholeDay(day) };
  }
  const usual = { hour: parts.part ? PART_HOURS[parts.part] : USUAL_HOUR, minute: 0, open: false };
  const { hour24 = false } = region ?? {};
  const { minute } = time ?? usual;
  const hours = time ? hoursOf(time, parts, hour24) : [usual.hour];
  for (const day of days) {
    for (const hour of hours) {
      const at = new Date(day.getFullYear(), day.getMonth(), day.getDate(), hour, minute);
      if (at <= now) continue;
      if (at > furthest) return fail(TOO_FAR);
      const skipped = at.getHours() !== hour % 24 || at.getMinutes() !== minute;
      const written = formatTime(new Date(2000, 0, 1, hour, minute), region);
      return {
        when: { kind: "time", ...local(at) },
        ...(skipped ? { note: `the clocks skip ${written} that day` } : {}),
      };
    }
    // Rather than in a week or a year, when today was meant.
    if (!time && sameDay(day, today) && parts.days && !parts.thisWeekday) return fail(NEEDS_TIME);
  }
  if (days.some((day) => sameDay(day, today))) {
    const last = new Date(2000, 0, 1, hours.at(-1)!, minute);
    return fail(`${formatTime(last, region)} has already passed today`);
  }
  return fail("That has already passed");
}

const REPEATS = /\bevery\s+(?:other\s+|\d+\s+)?(?:second|minute|hour|day|week|month|year|morning|afternoon|evening|night|weekday|mon|tue|wed|thu|fri|sat|sun)/i;

/** Finds a time that ends the text, and what stands before it. */
function scanEnd(written: string, context: Context, known?: Parts): { text: string; parts: Parts } | null {
  const text = written.replace(/(?<![.!?])[.!?]+$/, "");
  for (const word of text.matchAll(/\S+/g)) {
    const found = word.index > 0 ? scan(text.slice(word.index), context, false, known) : null;
    if (found && word.index + found.length === text.length) {
      return { text: text.slice(0, word.index).replace(/[\s,]+$/, ""), parts: found.parts };
    }
  }
  return null;
}

/**
 * Reads `buy milk`, `call home tomorrow at 9` and, with `remind`, also
 * `in 20 min to stretch`. A day chosen on the calendar stands in for one that
 * is not named.
 */
export function readTodo(written: string, context: Context, remind = false, chosen?: Date): Reading {
  const whole = written.replace(/\s+/g, " ").trim();
  let text = whole;
  let parts: Parts | null = null;
  if (remind) {
    const start = scan(text, context, true);
    if (start) {
      parts = start.parts;
      text = text.slice(start.length).replace(/^[\s,:-]+/, "");
    }
    text = text.replace(/^(?:to|that|about)(?:\s+|$)/i, "");
  }
  // The day may come first and the time last.
  const complete = parts && (parts.problem || parts.after !== undefined || (parts.days && parts.time && !parts.time.guess));
  if (!complete) {
    const end = scanEnd(text, context, parts ?? undefined);
    if (end) ({ text, parts } = end);
  }
  if ((remind || parts) && REPEATS.test(whole)) return { text, when: null, problem: NO_REPEATS };
  if (!parts) return { text, when: chosen ? wholeDay(chosen) : null };
  if (chosen && !parts.days) parts = { ...parts, days: [midnight(chosen)], today: sameDay(chosen, context.now) };
  return { text, ...settle(parts, context, remind) };
}

// Showing

export function dateOfDue(due: Due): Date {
  if (due.kind === "moment") return new Date(due.at);
  const { year, month, day } = due;
  return due.kind === "day" ? new Date(year, month - 1, day) : new Date(year, month - 1, day, due.hour, due.minute);
}

function nameOf(date: Date, now: Date): string | null {
  const names = [[0, "today"], [1, "tomorrow"], [-1, "yesterday"]] as const;
  return names.find(([days]) => sameDay(date, midnight(now, days)))?.[1] ?? null;
}

const formatDate = (date: Date, { now, region }: Context, style: "long" | "short") =>
  date.toLocaleDateString(region?.locale, {
    weekday: style,
    day: "numeric",
    month: style,
    ...(date.getFullYear() === now.getFullYear() ? {} : { year: "numeric" }),
  });

/** Such as `Today at 18:30`. */
export function formatDue(due: Due, context: Context): string {
  const date = dateOfDue(due);
  const name = nameOf(date, context.now);
  const day = name ? name.charAt(0).toUpperCase() + name.slice(1) : formatDate(date, context, "short");
  return due.kind === "day" ? day : `${day} at ${formatTime(date, context.region)}`;
}

function formatLength(seconds: number): string {
  const rest = seconds % 60;
  if (rest === 0 || seconds >= 3600) return formatDuration(seconds);
  return seconds < 60 ? `${rest} s` : `${Math.floor(seconds / 60)} min ${rest} s`;
}

/** Such as `in 20 min, at 18:30`, to go after a verb. */
export function describeWhen(when: When, context: Context): string {
  const { now, region } = context;
  const date = when.kind === "after" ? new Date(now.getTime() + when.seconds * 1000) : dateOfDue(when);
  const name = nameOf(date, now);
  const day = name ?? formatDate(date, context, "long");
  if (when.kind === "day") return day;
  const at = `at ${formatTime(date, region)}`;
  if (when.kind === "after") return `in ${formatLength(when.seconds)}, ${name === "today" ? "" : `${day} `}${at}`;
  return `${name ? "" : "on "}${day} ${at}`;
}

/** Whether the day or time has come and gone. */
export function isOver(due: Due, now: Date): boolean {
  const date = dateOfDue(due);
  return due.kind === "day" ? date < midnight(now) : date <= now;
}

/** What is left to do first, by time; then what has no time; then what is done. */
export function sortTodos(todos: readonly Todo[]): Todo[] {
  const rank = ({ done, due }: Todo) => (done ? 2 : due ? 0 : 1);
  const time = ({ due }: Todo) => (due ? dateOfDue(due).getTime() : 0);
  return [...todos].sort((a, b) => rank(a) - rank(b) || (a.done ? b.id - a.id : time(a) - time(b) || a.id - b.id));
}

/** By `toDateString`, how much there is left to do that day. */
export function countByDay(todos: readonly Todo[]): Map<string, number> {
  const counts = new Map<string, number>();
  for (const { done, due } of todos) {
    if (done || !due) continue;
    const day = dateOfDue(due).toDateString();
    counts.set(day, (counts.get(day) ?? 0) + 1);
  }
  return counts;
}

// In the launcher

const explain = (title: string, detail?: string): Row => ({
  id: "todo-problem",
  title,
  detail,
  hint: "",
  action: { kind: "explain", text: title },
});

/** What `todo …` and `remind me …` would do. */
export function todoRows(query: string, context: Context): Row[] {
  const [, asked, body = ""] = /^(to-?do|remind\s+me|remind|reminder)(?:\s+(.+))?$/i.exec(query) ?? [];
  if (!asked) return [];
  const remind = !/^to/i.test(asked);
  const certain = !remind || /me$/i.test(asked);
  if (!body) {
    return /me$/i.test(asked) ? [explain("Say when and what for", "Such as “remind me in 20 min to stretch”")] : [];
  }
  // That is the card, which is found by its name.
  if (/^list$/i.test(body)) return [];
  const reading = readTodo(body, context, remind);
  const { when, problem, note } = reading;
  const text = reading.text || "Reminder";
  if (!when && !problem && !certain) return [];
  if (text.length > MAX_TEXT) return [explain(`That is too long. Use up to ${MAX_TEXT} characters`)];

  const plain = (text: string, detail: string): Row => ({
    id: "todo-plain",
    title: "Add to the to-do list",
    detail,
    hint: "Add",
    action: { kind: "todo", text, when: null },
  });
  if (!when && !problem) return [plain(text, remind ? `${text} · No time was given` : text)];
  const rows: Row[] = [
    when
      ? {
          id: "todo",
          title: `${when.kind === "day" ? "Add a to-do for" : "Remind me"} ${describeWhen(when, context)}`,
          detail: [text, note].filter(Boolean).join(" · "),
          hint: "Add",
          action: { kind: "todo", text, when },
        }
      : explain(problem!, text),
  ];
  // What looked like a time may be part of the name.
  if (!remind) rows.push(plain(body, `${body} · Without a date`));
  return rows;
}
