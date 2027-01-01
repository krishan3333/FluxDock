import { expect, it, vi } from "vitest";
import { createDoubt } from "./confirm";

it("does not take a double click for an answer", () => {
  let now = 1000;
  const doubt = createDoubt(() => now);
  expect(doubt.isTooSoon()).toBe(false);
  doubt.ask();
  now += 200;
  expect(doubt.isTooSoon()).toBe(true);
  now += 300;
  expect(doubt.isTooSoon()).toBe(false);
});

it("ignores a key that is held down", () => {
  const preventDefault = vi.fn();
  const doubt = createDoubt();
  doubt.onKeyDown({ repeat: false, preventDefault });
  expect(preventDefault).not.toHaveBeenCalled();
  doubt.onKeyDown({ repeat: true, preventDefault });
  expect(preventDefault).toHaveBeenCalledOnce();
});
