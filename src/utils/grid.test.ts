import { expect, it } from "vitest";
import { moveSelection } from "./grid";

// 0 1 2 | 3 4  |  5 6 7 / 8
const sections = [3, 2, 4].map((count) => ({ count, columns: 3 }));
const go = (from: number, key: "Up" | "Down" | "Left" | "Right") =>
  moveSelection(sections, from, `Arrow${key}`);

it("moves along and between sections", () => {
  expect(go(0, "Right")).toBe(1);
  expect(go(2, "Right")).toBe(3);
  expect(go(1, "Down")).toBe(4);
  expect(go(2, "Down")).toBe(4); // The next row is shorter.
  expect(go(4, "Down")).toBe(6);
  expect(go(7, "Down")).toBe(8);
  expect(go(8, "Up")).toBe(5);
  expect(go(5, "Up")).toBe(3);
});

it("stops at the ends and starts from nothing", () => {
  expect(go(0, "Left")).toBe(0);
  expect(go(0, "Up")).toBe(0);
  expect(go(8, "Right")).toBe(8);
  expect(go(8, "Down")).toBe(8);
  expect(go(-1, "Down")).toBe(0);
  expect(moveSelection([], -1, "ArrowDown")).toBe(-1);
});

it("walks through lists between grids", () => {
  // 0 | 1 2 3 | 4 / 5
  const mixed = [
    { count: 1, columns: 1 },
    { count: 3, columns: 3 },
    { count: 2, columns: 1 },
  ];
  expect(moveSelection(mixed, 0, "ArrowDown")).toBe(1);
  expect(moveSelection(mixed, 3, "ArrowDown")).toBe(4);
  expect(moveSelection(mixed, 4, "ArrowDown")).toBe(5);
  expect(moveSelection(mixed, 4, "ArrowUp")).toBe(1);
});
