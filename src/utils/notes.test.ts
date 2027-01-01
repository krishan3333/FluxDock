import { expect, test } from "vitest";
import { formatChanged, searchNotes, snippetOf, titleOf } from "./notes";

test("a note is called after its first line with something in it", () => {
  expect(titleOf("\n  \n  Shopping \nmilk\n\nbread")).toBe("Shopping");
  expect(snippetOf("\nShopping\n\n milk \nbread")).toBe("milk");
  expect([titleOf(" \n"), snippetOf("Only a title")]).toEqual(["New note", ""]);
});

test("the line that was searched for is shown", () => {
  expect(snippetOf("Shopping\nmilk\nBread", "bread")).toBe("Bread");
  expect(snippetOf("Shopping\nmilk", "shopping")).toBe("milk");
  const long = `Title\n${"a".repeat(50)}needle`;
  expect(snippetOf(long, "needle")).toBe(`…${"a".repeat(16)}needle`);
});

test("every word must be found, in any order", () => {
  const notes = ["Buy milk and bread", "Milk", "Call Ada"].map((text, id) => ({ id, text, changedAt: 0 }));
  const found = (query: string) => searchNotes(notes, query).map(({ id }) => id);
  expect(found("bread MILK")).toEqual([0]);
  expect(found("milk")).toEqual([0, 1]);
  expect(found("  ")).toEqual([0, 1, 2]);
});

test("today is told by the time, and another year by its number", () => {
  const now = new Date(2027, 0, 1, 12);
  const region = { locale: "en-GB", hour24: true };
  const at = (...date: [number, number, number, number, number]) => formatChanged(new Date(...date).getTime(), now, region);
  expect(at(2027, 0, 1, 9, 5)).toMatch(/^0?9:05$/);
  expect(at(2026, 11, 31, 9, 5)).toBe("31 Dec 2026");
  expect(formatChanged(new Date(2027, 0, 1).getTime(), new Date(2027, 5, 1), region)).toBe("1 Jan");
});
