import { expect, test } from "vitest";
import { arrange, ASSISTANTS, moveTo, nearest } from "./assistants";

test("moved ones come first and new ones are not lost", () => {
  const ids = arrange(["kimi", "claude"]).map(({ id }) => id);
  expect(ids.slice(0, 3)).toEqual(["kimi", "claude", "chatGpt"]);
  expect(new Set(ids).size).toBe(ASSISTANTS.length);
});

test("one that is dropped takes the place of the other", () => {
  const order = ["chatGpt", "claude", "gemini"] as const;
  expect(moveTo(order, "chatGpt", "gemini")).toEqual(["claude", "gemini", "chatGpt"]);
  expect(moveTo(order, "gemini", "chatGpt")).toEqual(["gemini", "chatGpt", "claude"]);
  expect(moveTo(order, "claude", "claude")).toEqual(order);
});

test("the nearest tile is the one whose middle is closest", () => {
  const boxes = [0, 100, 200].map((left) => ({ left, top: 0, width: 90, height: 90 }));
  expect([nearest(boxes, 10, 10), nearest(boxes, 110, 300), nearest([], 0, 0)]).toEqual([0, 1, -1]);
});
