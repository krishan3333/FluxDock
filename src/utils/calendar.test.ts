import { describe, expect, it } from "vitest";
import { firstWeekday, formatDuration, monthDays } from "./calendar";

describe("calendar", () => {
  it("begins weeks where the user does", () => {
    expect(firstWeekday("en-US")).toBe(0);
    expect(firstWeekday("de-DE")).toBe(1);
    expect(firstWeekday("not a locale!")).toBe(1);
  });

  it("covers a month in whole weeks", () => {
    for (const first of [0, 1, 6]) {
      const days = monthDays(2026, 1, first);
      expect(days).toHaveLength(42);
      expect(days[0]!.getDay()).toBe(first);
      expect(days.filter((day) => day.getMonth() === 1)).toHaveLength(28);
    }
    expect(monthDays(2026, 12, 1).some((day) => day.getFullYear() === 2027 && day.getMonth() === 0)).toBe(true);
  });

  it("writes durations briefly", () => {
    expect([7500, 7200, 1500, 10].map(formatDuration)).toEqual(["2 h 5 min", "2 h", "25 min", "0 min"]);
  });
});
