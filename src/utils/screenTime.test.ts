import { describe, expect, it } from "vitest";
import type { ScreenTime } from "../types/ipc";
import {
  byMonth,
  canMove,
  compare,
  compared,
  dateOf,
  heat,
  moved,
  type Period,
  periodName,
  scaled,
  scaleFor,
  spanOf,
  timeText,
} from "./screenTime";

const day = (text: string) => Date.parse(text) / 86_400_000;
const text = (number: number) => dateOf(number).toISOString().slice(0, 10);
const today = day("2027-03-10");
const at = (scale: Period["scale"], date = "2027-03-10"): Period => ({ scale, at: day(date) });
const min = 60_000;

const data = (change: Partial<ScreenTime>): ScreenTime => ({
  today,
  minute: 12 * 60 + 30,
  first: day("2026-01-01"),
  days: [],
  hours: [],
  hoursBefore: [],
  apps: [],
  totals: [],
  incomplete: false,
  ...change,
});

describe("periods", () => {
  it("know their days", () => {
    expect(spanOf(at("week")).map(text)).toEqual(["2027-03-04", "2027-03-10"]);
    expect(spanOf(at("month", "2028-02-10")).map(text)).toEqual(["2028-02-01", "2028-02-29"]);
    expect(spanOf(at("year")).map(text)).toEqual(["2027-01-01", "2027-12-31"]);
  });

  it("move by their own length and never past today", () => {
    expect(text(moved(at("day"), -1, today).at)).toBe("2027-03-09");
    expect(spanOf(moved(at("week"), -1, today)).map(text)).toEqual(["2027-02-25", "2027-03-03"]);
    expect(moved(moved(at("week"), -1, today), 1, today).at).toBe(today);
    expect(text(moved(at("month", "2027-01-31"), -1, today).at)).toBe("2026-12-31");
    expect(text(moved(at("month", "2027-01-31"), 1, today).at)).toBe("2027-02-01");
    expect(moved(at("year", "2026-05-01"), 1, today).at).toBe(day("2027-01-01"));
  });

  it("stop at the first day that is kept and at today", () => {
    const first = day("2027-03-01");
    expect(canMove(at("day"), 1, first, today)).toBe(false);
    expect(canMove(at("day"), -1, first, today)).toBe(true);
    expect(canMove(at("day", "2027-03-01"), -1, first, today)).toBe(false);
    expect(canMove(at("month"), -1, first, today)).toBe(false);
    expect(canMove(at("month", "2027-02-01"), 1, first, today)).toBe(true);
    expect(canMove(at("week"), -1, null, today)).toBe(false);
  });

  it("keep their place when their length changes", () => {
    expect(text(scaled(at("month", "2027-02-03"), "week", today).at)).toBe("2027-02-28");
    expect(scaled(at("year"), "day", today).at).toBe(today);
  });

  it("have names", () => {
    expect(periodName(at("day"), today, "en-GB")).toBe("Today");
    expect(periodName(at("day", "2027-03-09"), today, "en-GB")).toBe("Yesterday");
    expect(periodName(at("day", "2027-03-05"), today, "en-GB")).toBe("Fri 5 Mar");
    expect(periodName(at("week", "2027-03-03"), today, "en-GB")).toBe("25 Feb – 3 Mar");
    expect(periodName(at("month"), today, "en-GB")).toBe("March 2027");
  });
});

describe("comparisons", () => {
  const spans = (period: Period) => {
    const both = compared(period, today);
    return both && [both.these.map(text), both.before.map(text)];
  };

  it("are between as many days, without today", () => {
    expect(spans(at("day"))).toBeNull();
    expect(spans(at("week"))).toEqual([
      ["2027-03-04", "2027-03-09"],
      ["2027-02-26", "2027-03-03"],
    ]);
    expect(spans(at("month"))).toEqual([
      ["2027-03-01", "2027-03-09"],
      ["2027-02-01", "2027-02-09"],
    ]);
    // A month that is over is compared with the whole one before it.
    expect(spans(at("month", "2027-02-01"))).toEqual([
      ["2027-02-01", "2027-02-28"],
      ["2027-01-01", "2027-01-31"],
    ]);
    expect(compared({ scale: "month", at: day("2027-04-01") }, day("2027-04-01"))).toBeNull();
  });

  it("are told in words", () => {
    expect(compare(at("week"), data({ totals: [120, 100] }))?.text).toBe("20% more than in the days before");
    expect(compare(at("month"), data({ totals: [50, 100] }))?.trend).toBe("less");
    expect(compare(at("year"), data({ totals: [101, 100] }))?.trend).toBe("same");
  });

  it("are left out when nothing was counted back then", () => {
    expect(compare(at("week"), data({ totals: [120, 0] }))).toBeNull();
    expect(compare(at("week"), data({ totals: [120, 100], first: today - 8 }))).toBeNull();
    expect(compare(at("day"), data({ first: today }))).toBeNull();
  });

  it("take yesterday only up to now", () => {
    const hours = Array.from({ length: 24 }, (_, hour) => ({ time: hour === 9 ? 50 * min : 0, app: null }));
    const hoursBefore = Array.from({ length: 24 }, (_, hour) => (hour === 12 || hour === 20 ? 60 * min : 0));
    expect(compare(at("day"), data({ hours, hoursBefore }))?.text).toBe("20 min more than yesterday by this time");
    const past = compare(at("day", "2027-03-08"), data({ hours, hoursBefore }));
    expect(past?.text).toBe("1 h 10 min less than the day before");
  });
});

describe("times", () => {
  it("are short", () => {
    expect([0, 1, min, 60 * min, 125 * min, 6001 * min].map(timeText)).toEqual([
      "0 min",
      "Under 1 min",
      "1 min",
      "1 h",
      "2 h 5 min",
      "100 h",
    ]);
  });

  it("get round lines", () => {
    expect(scaleFor(50 * min)).toEqual([30 * min, 60 * min]);
    expect(scaleFor(0)).toEqual([15 * min]);
    expect(scaleFor(7 * 60 * min).map(timeText)).toEqual(["3 h", "6 h", "9 h"]);
    for (const hours of [0.3, 1, 5, 23, 140, 700]) {
      const lines = scaleFor(hours * 60 * min);
      expect(lines.length).toBeLessThanOrEqual(3);
      expect(lines.at(-1)).toBeGreaterThanOrEqual(hours * 60 * min);
    }
  });

  it("are coloured by their share of the longest", () => {
    expect([0, min, 30 * min, 60 * min].map((time) => heat(time, 60 * min))).toEqual([0, 1, 2, 4]);
  });

  it("add up by month", () => {
    const months = byMonth(today, [
      { day: day("2027-01-31"), time: 5, app: null },
      { day: day("2027-01-02"), time: 5, app: null },
      { day: day("2026-12-31"), time: 9, app: null },
    ]);
    expect(months).toHaveLength(12);
    expect(months[0]).toEqual({ day: day("2027-01-01"), time: 10, days: 2 });
  });
});
