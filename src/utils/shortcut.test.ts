import { expect, it } from "vitest";
import { shortcutFrom } from "./shortcut";

const press = (code: string, held = "") =>
  shortcutFrom({
    code,
    ctrlKey: held.includes("c"),
    altKey: held.includes("a"),
    shiftKey: held.includes("s"),
    metaKey: held.includes("w"),
  });

it("writes key presses as shortcuts", () => {
  expect(press("Space", "as")).toBe("Alt+Shift+Space");
  expect(press("KeyK", "cw")).toBe("Ctrl+Win+K");
  expect(press("Digit4", "c")).toBe("Ctrl+4");
  expect(press("F9")).toBe("F9");
});

it("waits for a usable combination", () => {
  expect(press("KeyA")).toBeNull();
  expect(press("KeyA", "s")).toBeNull();
  expect(press("ControlLeft", "c")).toBeNull();
  expect(press("Enter", "c")).toBeNull();
});
