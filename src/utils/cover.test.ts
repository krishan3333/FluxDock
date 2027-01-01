import { expect, it } from "vitest";
import { coverColour } from "./cover";

const picture = (...parts: [colour: [number, number, number], count: number][]) =>
  parts.flatMap(([colour, count]) => Array.from({ length: count }, () => [...colour, 255]).flat());

it("takes the colour that stands out, not the largest area", () => {
  expect(coverColour(picture([[30, 30, 34], 900], [[240, 90, 40], 100]))).toBe("rgb(240 90 40)");
});

it("mixes shades on both sides of a border between hues", () => {
  const colour = coverColour(picture([[250, 60, 10], 50], [[250, 70, 10], 50], [[40, 90, 200], 30]))!;
  const [red, green, blue] = colour.match(/\d+/g)!.map(Number);
  expect(red).toBe(250);
  expect(green).toBeGreaterThanOrEqual(60);
  expect(green).toBeLessThanOrEqual(70);
  expect(blue).toBe(10);
});

it("leaves grey and empty pictures alone", () => {
  expect(coverColour(picture([[0, 0, 0], 500], [[200, 200, 205], 500]))).toBeNull();
  expect(coverColour([])).toBeNull();
  // Nothing of it can be seen.
  expect(coverColour([255, 0, 0, 0])).toBeNull();
});
