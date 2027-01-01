import { expect, test } from "vitest";
import { lineAt, untilNextLine } from "./lyrics";

const lines = [1000, 2000, 2000, 5000].map((at) => ({ at, text: String(at) }));

test("the line is the last one that has begun", () => {
  expect([0, 999, 1000, 1999, 2000, 4999, 9000].map((at) => lineAt(lines, at))).toEqual([-1, -1, 0, 0, 2, 2, 3]);
  expect(lineAt([], 5)).toBe(-1);
});

test("the wait for the next line follows the speed", () => {
  expect(untilNextLine(lines, 0, 1)).toBe(1000);
  expect(untilNextLine(lines, 3000, 2)).toBe(1000);
  expect(untilNextLine(lines, 5000, 1)).toBeNull();
  expect(untilNextLine(lines, 0, 0)).toBeNull();
});
