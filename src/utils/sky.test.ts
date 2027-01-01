import { describe, expect, it } from "vitest";
import { greeting, skyAt } from "./sky";

const at = (hour: number, minute = 0) => new Date(2026, 5, 15, hour, minute);

describe("sky", () => {
  it("has the sun highest at the middle of the day", () => {
    const [morning, noon, evening] = [skyAt(at(7)), skyAt(at(13)), skyAt(at(19))];
    expect(noon.y).toBeLessThan(morning.y);
    expect(noon.y).toBeLessThan(evening.y);
    expect(morning.x).toBeLessThan(evening.x);
    expect(noon.night).toBe(false);
  });

  it("carries the moon over midnight", () => {
    expect(skyAt(at(20)).night).toBe(true);
    expect(skyAt(at(23, 59)).x).toBeLessThanOrEqual(skyAt(at(0)).x);
    expect(skyAt(at(5, 59)).night).toBe(true);
    expect(skyAt(at(6)).night).toBe(false);
  });

  it("greets", () => {
    expect([2, 8, 14, 21].map((hour) => greeting(at(hour)))).toEqual([
      "Good night",
      "Good morning",
      "Good afternoon",
      "Good evening",
    ]);
  });
});
