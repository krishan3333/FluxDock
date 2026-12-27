import { describe, expect, it } from "vitest";
import type { ClockFormat, Forecast } from "../types/ipc";
import {
  ago,
  comingDays,
  comingHours,
  conditionName,
  dayName,
  degrees,
  hourName,
  isOld,
  isToday,
  skyOf,
  untilNext,
  usesFahrenheit,
  windSpeed,
} from "./weather";

const american: ClockFormat = { locale: "en-US", hour24: false, fahrenheit: true };
const british: ClockFormat = { locale: "en-GB", hour24: true, fahrenheit: false };

/** Sunday 27 December 2026, 18:00 UTC. */
const EVENING = 1_798_394_400;
/** Midnight at the beginning of Monday in Tokyo. */
const TOKYO_MONDAY = 1_798_383_600;
const TOKYO = 9 * 3600;

const forecast: Forecast = {
  utcOffset: TOKYO,
  timeZone: "Asia/Tokyo",
  temperature: 8,
  feelsLike: null,
  humidity: null,
  wind: null,
  code: 3,
  day: true,
  hours: Array.from({ length: 24 }, (_, hour) => ({
    at: EVENING + hour * 3600,
    temperature: hour,
    code: 0,
    day: true,
    rain: null,
  })),
  days: Array.from({ length: 6 }, (_, day) => ({
    at: TOKYO_MONDAY + day * 86_400,
    high: day,
    low: 0,
    code: 0,
    rain: null,
  })),
};

describe("weather", () => {
  it("writes temperatures in either unit", () => {
    expect(degrees(21.4, false)).toBe("21°");
    expect(degrees(21.4, true)).toBe("71°");
    expect(degrees(-0.4, false)).toBe("0°");
    expect(degrees(-12.6, false)).toBe("−13°");
    expect(windSpeed(16.1, true)).toBe("10 mph");
    expect(windSpeed(16.1, false)).toBe("16 km/h");
  });

  it("follows the region unless told otherwise", () => {
    expect(usesFahrenheit("region", american)).toBe(true);
    expect(usesFahrenheit("region", british)).toBe(false);
    expect(usesFahrenheit("region", null)).toBe(false);
    expect(usesFahrenheit("celsius", american)).toBe(false);
    expect(usesFahrenheit("fahrenheit", british)).toBe(true);
  });

  it("has a name and a picture for every code of the service", () => {
    const codes = [
      0, 1, 2, 3, 45, 48, 51, 53, 55, 56, 57, 61, 63, 65, 66, 67, 71, 73, 75, 77, 80, 81, 82, 85, 86, 95, 96, 97, 99,
    ];
    for (const code of codes) {
      expect(conditionName(code)).not.toBe("Unknown");
      expect(skyOf(code)).not.toBe("unknown");
    }
    expect([1, 2, 3, 48, 57, 63, 65, 77, 81, 82, 86, 95].map(skyOf)).toEqual([
      "clear",
      "partly",
      "cloudy",
      "fog",
      "drizzle",
      "rain",
      "downpour",
      "snow",
      "rain",
      "downpour",
      "snow",
      "thunder",
    ]);
    expect([conditionName(42), skyOf(42)]).toEqual(["Unknown", "unknown"]);
  });

  it("says how old something is", () => {
    const minute = 60_000;
    expect(ago(-5)).toBe("just now");
    expect(ago(minute)).toBe("1 minute ago");
    expect(ago(59 * minute)).toBe("59 minutes ago");
    expect(ago(119 * minute)).toBe("1 hour ago");
    expect(ago(47 * 60 * minute)).toBe("47 hours ago");
    expect(ago(49 * 60 * minute)).toBe("2 days ago");
    expect(isOld(0, 31 * minute)).toBe(false);
    expect(isOld(0, 46 * minute)).toBe(true);
  });

  it("waits for the next forecast, but not after the clock was put back", () => {
    expect(untilNext(5_000, 2_000)).toBe(3_000);
    expect(untilNext(0, 2_000)).toBe(0);
    expect(untilNext(86_400_000, 2_000)).toBe(0);
  });

  it("leaves out what is over", () => {
    const now = (EVENING + 5 * 3600 + 60) * 1000;
    expect(comingHours(forecast, now, 7).map(({ temperature }) => temperature)).toEqual([5, 6, 7, 8, 9, 10, 11]);
    expect(comingHours(forecast, now + 40 * 3600_000, 7)).toEqual([]);
    const tuesday = (TOKYO_MONDAY + 86_400) * 1000;
    const days = comingDays(forecast, tuesday);
    expect(days.map(({ high }) => high)).toEqual([1, 2, 3, 4, 5]);
    expect(days.map((day) => isToday(day, tuesday))).toEqual([true, false, false, false, false]);
  });

  it("knows when the clocks change at the place", () => {
    // The night of 28 March 2027 in London, forecast while it is still winter there.
    const london = { utcOffset: 0, timeZone: "Europe/London" };
    const midnight = 1_806_192_000;
    const names = [0, 1, 2].map((hour) => hourName(midnight + hour * 3600, london, british));
    expect(names).toEqual(["0:00", "2:00", "3:00"]);
  });

  it("uses the clock and the calendar of the place", () => {
    const newYork = { utcOffset: -5 * 3600, timeZone: null };
    expect(hourName(EVENING, forecast, british)).toBe("3:00");
    expect(hourName(EVENING, forecast, american).replace(/\s/g, " ")).toBe("3 AM");
    expect(hourName(EVENING, newYork, american).replace(/\s/g, " ")).toBe("1 PM");
    expect(hourName(EVENING, { ...newYork, timeZone: "Mars/Base" }, british)).toBe("13:00");
    expect(dayName(TOKYO_MONDAY, TOKYO, british)).toBe("Monday");
  });
});
