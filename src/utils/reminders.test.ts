import { describe, expect, it } from "vitest";
import type { Due, Todo } from "../types/ipc";
import { countByDay, dateOfDue, describeWhen, formatDue, isOver, readTodo, sortTodos, todoRows } from "./reminders";

declare const process: { env: Record<string, string | undefined> };
// One with daylight saving, wherever the tests run.
process.env.TZ = "America/New_York";

const american = { locale: "en-US", hour24: false };
const british = { locale: "en-GB", hour24: true };
/** A Monday. */
const MONDAY = new Date(2026, 11, 28, 14, 15, 30);

const pad = (value: number) => String(value).padStart(2, "0");

/** Writes what was understood as `text | 2026-12-28 18:30`, or as the problem. */
function read(text: string, { now = MONDAY, region = american, remind = true, chosen = undefined as Date | undefined } = {}): string {
  const { text: left, when, problem } = readTodo(text, { now, region }, remind, chosen);
  if (problem) return `! ${problem}`;
  if (!when) return left;
  if (when.kind === "after") return `${left} | +${when.seconds}`;
  const day = `${when.year}-${pad(when.month)}-${pad(when.day)}`;
  return `${left} | ${when.kind === "day" ? day : `${day} ${pad(when.hour)}:${pad(when.minute)}`}`;
}
const todo = (text: string, more = {}) => read(text, { ...more, remind: false });

describe("reading a reminder", () => {
  it("understands the examples it gives", () => {
    expect(read("in 20 min to stretch")).toBe("stretch | +1200");
    expect(read("at 18:30 to call home")).toBe("call home | 2026-12-28 18:30");
    expect(read("tomorrow at 9 to pay rent")).toBe("pay rent | 2026-12-29 09:00");
    expect(todo("buy milk")).toBe("buy milk");
  });

  it("reads lengths of time", () => {
    const lengths: [string, number][] = [
      ["in 1h 30m", 5400], ["in 1h30m", 5400], ["in 1h30", 5400], ["in an hour", 3600], ["in half an hour", 1800],
      ["in an hour and a half", 5400], ["in 2 hours and 5 minutes", 7500], ["in 1.5 hours", 5400], ["after five mins", 300],
      ["in 90 seconds", 90], ["in 48 hours", 172_800], ["IN 5 M", 300],
    ];
    for (const [text, seconds] of lengths) expect(read(`${text} to x`), text).toBe(`x | +${seconds}`);
    expect(read("in 20 min stretch")).toBe("stretch | +1200");
    expect(read("in 20 min")).toBe(" | +1200");
  });

  it("counts days, weeks and months on the calendar", () => {
    expect(read("in 2 days to x")).toBe("x | 2026-12-30 14:15");
    expect(read("in 2 days at 9 to x")).toBe("x | 2026-12-30 09:00");
    expect(read("in a week to x")).toBe("x | 2027-01-04 14:15");
    expect(read("in 1 day 2 hours to x")).toBe("x | 2026-12-29 16:15");
    // There is no 31 February to land on.
    expect(read("in 1 month to x", { now: new Date(2027, 0, 31, 10) })).toBe("x | 2027-02-28 10:00");
    expect(todo("x in 3 days")).toBe("x | 2026-12-31");
  });

  it("finds the time before or after the text, and in two parts", () => {
    expect(read("to call home at 18:30")).toBe("call home | 2026-12-28 18:30");
    expect(read("tomorrow to call home at 9pm")).toBe("call home | 2026-12-29 21:00");
    expect(read("at 9 am to call home tomorrow")).toBe("call home | 2026-12-29 09:00");
    expect(read("at 9 on friday to call home")).toBe("call home | 2027-01-01 09:00");
    expect(read("to call home tomorrow, at 9:05")).toBe("call home | 2026-12-29 09:05");
    expect(read("about the 5 pm train at 16:00")).toBe("the 5 pm train | 2026-12-28 16:00");
  });

  it("moves a time that is past today to tomorrow", () => {
    expect(read("at 08:00 to x")).toBe("x | 2026-12-29 08:00");
    expect(read("at 14:15 to x")).toBe("x | 2026-12-29 14:15");
    expect(read("at 14:16 to x")).toBe("x | 2026-12-28 14:16");
    expect(read("at 9 am to x")).toBe("x | 2026-12-29 09:00");
    expect(read("at noon to x")).toBe("x | 2026-12-29 12:00");
    expect(read("at midnight to x")).toBe("x | 2026-12-29 00:00");
    expect(read("in the morning to x")).toBe("x | 2026-12-29 09:00");
  });

  it("does not move it when today was named", () => {
    expect(read("today at 08:00 to x")).toBe("! 8:00 AM has already passed today");
    expect(read("today at 9 am to x")).toBe("! 9:00 AM has already passed today");
    expect(read("this morning to x")).toMatch(/^! What time today/);
    expect(read("today to x")).toMatch(/^! What time today/);
    expect(read("on 28 december to x")).toMatch(/^! What time today/);
    expect(read("today at midnight to x")).toBe("x | 2026-12-29 00:00");
  });

  it("takes the next of two half days, unless the clock has 24 hours", () => {
    expect(read("at 6 to x")).toBe("x | 2026-12-28 18:00");
    expect(read("at 1 to x")).toBe("x | 2026-12-29 01:00");
    expect(read("today at 8 to x")).toBe("x | 2026-12-28 20:00");
    expect(read("at 6 to x", { region: british })).toBe("x | 2026-12-29 06:00");
    expect(read("at 06:00 to x")).toBe("x | 2026-12-29 06:00");
    expect(read("at 12 to x")).toBe("x | 2026-12-29 12:00");
    // On another day, few mean the small hours.
    expect(read("tomorrow at 3 to x")).toBe("x | 2026-12-29 15:00");
    expect(read("tomorrow at 3 to x", { region: british })).toBe("x | 2026-12-29 03:00");
  });

  it("knows the parts of a day", () => {
    expect(read("tonight to x")).toBe("x | 2026-12-28 20:00");
    expect(read("tonight at 11 to x")).toBe("x | 2026-12-28 23:00");
    expect(read("tonight at 1 to x")).toBe("x | 2026-12-29 01:00");
    expect(read("tomorrow morning to x")).toBe("x | 2026-12-29 09:00");
    expect(read("tomorrow evening at 8 to x", { region: british })).toBe("x | 2026-12-29 20:00");
    expect(read("this evening to x")).toBe("x | 2026-12-28 19:00");
    expect(read("at 8 in the morning to x")).toBe("x | 2026-12-29 08:00");
  });

  it("reads hours with am and pm", () => {
    for (const [text, time] of [["12 am", "00:00"], ["12pm", "12:00"], ["12:30 am", "00:30"], ["9.45pm", "21:45"], ["7 p.m.", "19:00"], ["at 7 o'clock", "07:00"]]) {
      expect(read(`tomorrow ${text} to x`), text).toBe(`x | 2026-12-29 ${time}`);
    }
  });

  it("knows weekdays", () => {
    expect(read("on friday to x")).toBe("x | 2027-01-01 09:00");
    expect(read("fri at 10 to x")).toBe("x | 2027-01-01 10:00");
    expect(read("next monday to x")).toBe("x | 2027-01-04 09:00");
    expect(read("on monday at 18:00 to x")).toBe("x | 2026-12-28 18:00");
    expect(read("on monday at 08:00 to x")).toBe("x | 2027-01-04 08:00");
    expect(read("on monday to x")).toBe("x | 2027-01-04 09:00");
    expect(todo("x on monday")).toBe("x | 2027-01-04");
    expect(read("next week to x")).toBe("x | 2027-01-04 09:00");
  });

  it("knows dates", () => {
    for (const text of ["on 5 january", "january 5th", "on the 5th of jan", "5 Jan 2027", "jan 5, 2027", "2027-01-05", "on the 5th", "1/5", "on 1/5/27"]) {
      expect(read(`${text} at 10:00 to x`), text).toBe("x | 2027-01-05 10:00");
    }
    expect(read("on 5/1 at 10:00 to x", { region: british })).toBe("x | 2027-01-05 10:00");
    expect(read("on 27 december to x")).toBe("x | 2027-12-27 09:00");
    expect(todo("x on 28 december")).toBe("x | 2026-12-28");
    expect(todo("x today")).toBe("x | 2026-12-28");
    expect(read("the day after tomorrow to x")).toBe("x | 2026-12-30 09:00");
  });

  it("says so when a date or time does not exist", () => {
    expect(read("on 31 april to x")).toBe("! There is no 31 April");
    expect(read("on 30 feb at 9 to x")).toBe("! There is no 30 February");
    expect(read("on 29 feb 2027 to x")).toBe("! There is no 29 February 2027");
    expect(read("2027-02-30 to x")).toBe("! There is no 30 February 2027");
    expect(read("2027-13-01 to x")).toBe("! There is no month 13");
    expect(read("on the 32nd to x")).toBe("! No month has a day 32");
    expect(read("on 0 may to x")).toBe("! There is no 0 May");
    expect(read("at 25:00 to x")).toBe("! There is no such time as 25:00");
    expect(read("tomorrow at 9:75 to x")).toBe("! There is no such time as 9:75");
    expect(read("tomorrow at 13 pm to x")).toBe("! There is no such time as 13 pm");
    expect(read("at 24:00 to x")).toBe("! There is no such time as 24:00");
    // A leap day exists, only not every year.
    expect(read("on 29 february to x")).toBe("x | 2028-02-29 09:00");
    expect(read("on the 31st to x", { now: new Date(2027, 1, 3, 9) })).toBe("x | 2027-03-31 09:00");
  });

  it("refuses the past and the far future", () => {
    expect(read("on 1 january 2020 to x")).toBe("! That has already passed");
    expect(todo("x on 1 january 2020")).toBe("! That day has already passed");
    expect(read("on 1 january 2040 to x")).toMatch(/five years/);
    expect(read("in 9999999999 hours to x")).toMatch(/five years/);
    expect(read("in 99999999999999999999 days to x")).toMatch(/five years/);
    expect(read("in 0 min to x")).toMatch(/That is now/);
    expect(read("in 1.5 days to x")).toMatch(/whole days/);
  });

  it("lets a night go on after midnight", () => {
    for (const region of [american, british]) {
      expect(read("tonight at 12:30 am to x", { region })).toBe("x | 2026-12-29 00:30");
      expect(read("tonight at 1 am to x", { region })).toBe("x | 2026-12-29 01:00");
      expect(read("tonight at 12 to x", { region })).toBe("x | 2026-12-29 00:00");
      expect(read("friday night at 1 am to x", { region })).toBe("x | 2027-01-02 01:00");
      expect(read("friday night at midnight to x", { region })).toBe("x | 2027-01-02 00:00");
    }
    // It may already have done so.
    expect(read("tonight at 1 to x", { now: new Date(2026, 11, 29, 0, 30) })).toBe("x | 2026-12-29 01:00");
  });

  it("reads a weekday with its date", () => {
    for (const text of ["friday, january 1 at 3pm", "on fri 1 jan at 3pm", "on friday the 1st at 3pm", "on friday 1/1 at 3pm"]) {
      expect(read(`${text} to x`), text).toBe("x | 2027-01-01 15:00");
    }
    expect(todo("x on friday, january 1 at 3pm")).toBe("x | 2027-01-01 15:00");
    expect(read("friday 2 january at 9 to x")).toBe("! January 2, 2027 is a Saturday");
    expect(read("on friday 1/2 price tickets are sold")).toBe("1/2 price tickets are sold | 2027-01-01 09:00");
    expect(todo("see friday the 13th")).toBe("see friday the 13th");
    expect(read("next week on tuesday to x")).toBe("x | 2027-01-05 09:00");
    expect(read("tuesday next week at 10 to x")).toBe("x | 2027-01-05 10:00");
  });

  it("uses every part of a time", () => {
    expect(read("at 9 in 3 days to x")).toBe("x | 2026-12-31 09:00");
    expect(todo("x at 18:30 in 3 days")).toBe("x | 2026-12-31 18:30");
    expect(read("in 3h 5m 10s to x")).toBe("x | +11110");
    expect(read("in 99999999h1 to x")).toMatch(/five years/);
    // Rather than tomorrow at 9.
    expect(todo("pay on 31 april at 9")).toBe("! There is no 31 April");
    expect(read("to pay on 31 april at 9")).toBe("! There is no 31 April");
    expect(todo("sell at 30 tomorrow")).toBe("sell at 30 | 2026-12-29");
    expect(read("to call home at 18:30.")).toBe("call home | 2026-12-28 18:30");
    expect(todo("Call home!")).toBe("Call home!");
  });

  it("does not promise to repeat", () => {
    expect(read("every day at 9 to x")).toMatch(/cannot repeat/);
    expect(read("to x every monday at 9")).toMatch(/cannot repeat/);
    expect(todo("water the plants every day")).toBe("water the plants every day");
  });

  it("leaves numbers and names in a to-do alone", () => {
    for (const text of ["buy 2 eggs", "read chapter 5", "buy sun cream", "get 1/2 a melon", "read the sun", "call may", "see 3.50", "fix 99:99", "order 12", "meet at 5 main street"]) {
      expect(todo(text), text).toBe(text);
    }
    expect(todo("call home at 18:30")).toBe("call home | 2026-12-28 18:30");
    expect(todo("tomorrow")).toBe("tomorrow");
  });

  it("uses the day chosen on the calendar", () => {
    const chosen = new Date(2027, 0, 8);
    expect(todo("x", { chosen })).toBe("x | 2027-01-08");
    expect(todo("x at 18:30", { chosen })).toBe("x | 2027-01-08 18:30");
    expect(todo("x tomorrow", { chosen })).toBe("x | 2026-12-29");
    expect(todo("x in 5 min", { chosen })).toBe("x | +300");
    expect(todo("x at 08:00", { chosen: new Date(2026, 11, 28) })).toBe("! 8:00 AM has already passed today");
  });
});

describe("daylight saving", () => {
  it("is what this test runs with", () => {
    expect(new Date(2027, 0, 1).getTimezoneOffset()).toBe(300);
    expect(new Date(2027, 6, 1).getTimezoneOffset()).toBe(240);
  });

  it("says when the clocks skip a time", () => {
    const now = new Date(2027, 2, 13, 12);
    const context = { now, region: american };
    const reading = readTodo("tomorrow at 2:30 am to x", context, true);
    expect(reading.when).toEqual({ kind: "time", year: 2027, month: 3, day: 14, hour: 3, minute: 30 });
    expect(reading.note).toBe("the clocks skip 2:30 AM that day");
    expect(readTodo("tomorrow at 3:30 am to x", context, true).note).toBeUndefined();
  });

  it("keeps the time of day over a change, and counts hours exactly", () => {
    const now = new Date(2027, 2, 13, 12);
    expect(read("in 1 day to x", { now })).toBe("x | 2027-03-14 12:00");
    expect(read("in 24 hours to x", { now })).toBe("x | +86400");
    expect(describeWhen({ kind: "after", seconds: 86_400 }, { now, region: american })).toBe("in 24 h, tomorrow at 1:00 PM");
    const autumn = new Date(2027, 10, 6, 12);
    expect(read("tomorrow at 1:30 am to x", { now: autumn })).toBe("x | 2027-11-07 01:30");
    expect(describeWhen({ kind: "after", seconds: 86_400 }, { now: autumn, region: american })).toBe("in 24 h, tomorrow at 11:00 AM");
  });
});

describe("showing to-dos", () => {
  const context = { now: MONDAY, region: american };
  const item = (id: number, due: Due | null, done = false): Todo => ({ id, text: `${id}`, due, done, ringing: false });
  const day = (day: number, month = 12): Due => ({ kind: "day", year: 2026, month, day });

  it("writes times in full words", () => {
    // Newer versions put a narrow space before AM.
    const plain = (text: string) => text.replace(/\u202f/g, " ");
    expect(plain(describeWhen({ kind: "after", seconds: 1200 }, context))).toBe("in 20 min, at 2:35 PM");
    expect(plain(describeWhen({ kind: "after", seconds: 90 }, context))).toBe("in 1 min 30 s, at 2:17 PM");
    expect(describeWhen({ kind: "time", year: 2027, month: 1, day: 1, hour: 9, minute: 0 }, { now: MONDAY, region: british })).toMatch(
      /^on Friday,? 1 January 2027 at 0?9:00$/,
    );
    expect(plain(formatDue({ kind: "time", year: 2026, month: 12, day: 27, hour: 18, minute: 30 }, context))).toBe("Yesterday at 6:30 PM");
    expect(formatDue(day(29), context)).toBe("Tomorrow");
    expect(formatDue(day(31), context)).toBe("Thu, Dec 31");
  });

  it("knows what is over", () => {
    expect([day(27), day(28), day(29)].map((due) => isOver(due, MONDAY))).toEqual([true, false, false]);
    expect(isOver({ kind: "moment", at: MONDAY.getTime() }, MONDAY)).toBe(true);
    expect(dateOfDue({ kind: "moment", at: 5 }).getTime()).toBe(5);
  });

  it("puts first what comes first and last what is done", () => {
    const todos = [item(1, null), item(2, day(30)), item(3, day(29), true), item(4, day(29)), item(5, null)];
    expect(sortTodos(todos).map(({ id }) => id)).toEqual([4, 2, 1, 5, 3]);
    expect([...countByDay([...todos, item(6, day(30))]).values()]).toEqual([2, 1]);
  });
});

describe("to-dos in the launcher", () => {
  const rows = (query: string) =>
    todoRows(query, { now: MONDAY, region: british }).map(({ title, detail, action }) => ({ title, detail, kind: action.kind }));

  it("shows how the time was understood", () => {
    expect(rows("remind me in 20 min to stretch")).toEqual([
      { title: "Remind me in 20 min, at 14:35", detail: "stretch", kind: "todo" },
    ]);
    expect(rows("remind me at 08:00 to call home")[0]!.title).toMatch(/^Remind me tomorrow at 0?8:00$/);
    expect(rows("remind me in 5 min")[0]!.detail).toBe("Reminder");
  });

  it("offers to keep what looked like a date in a to-do", () => {
    expect(rows("todo buy milk")).toEqual([{ title: "Add to the to-do list", detail: "buy milk", kind: "todo" }]);
    const [dated, plain] = rows("to-do watch black friday");
    expect(dated!.title).toMatch(/^Add a to-do for Friday,? 1 January 2027$/);
    expect(dated!.detail).toBe("watch black");
    expect(plain).toEqual({ title: "Add to the to-do list", detail: "watch black friday · Without a date", kind: "todo" });
  });

  it("explains what is missing or wrong", () => {
    expect(rows("remind me")[0]).toMatchObject({ kind: "explain", title: "Say when and what for" });
    expect(rows("remind me on 31 april to x")[0]).toMatchObject({ kind: "explain", title: "There is no 31 April" });
    expect(rows("remind me to stretch")[0]).toMatchObject({ kind: "todo", detail: "stretch · No time was given" });
    expect(rows(`todo ${"x".repeat(201)}`)[0]!.kind).toBe("explain");
  });

  it("stays out of other searches", () => {
    for (const query of ["todo", "todo list", "remind", "reminder app", "reminders", "remind", "today", "todoist"]) {
      expect(rows(query), query).toEqual([]);
    }
  });
});
