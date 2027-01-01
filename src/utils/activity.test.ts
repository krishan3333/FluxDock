import { describe, expect, it } from "vitest";
import type { Program } from "../types/ipc";
import { bytes, findPrograms, inOrder, sortPrograms, topOf } from "./activity";

const program = (name: string, processor: number, memory: number): Program => ({
  id: `${name.toLowerCase()}.exe`,
  name,
  icon: null,
  processes: 1,
  processor,
  memory,
  transferred: 0,
  canEnd: true,
});

const names = (programs: Program[]) => programs.map(({ name }) => name).join(" ");

describe("activity", () => {
  it("writes sizes with few digits", () => {
    expect([0, 1536, 5.25 * 1024 ** 2, 340 * 1024 ** 2, 1023 * 1024 ** 2, 1.8 * 1024 ** 4].map(bytes)).toEqual([
      "0 KB",
      "2 KB",
      "5.3 MB",
      "340 MB",
      "1.0 GB",
      "1.8 TB",
    ]);
  });

  const list = [program("Mail", 0, 30), program("Browser", 5, 20), program("Editor", 0, 90)];

  it("sorts, with memory telling idle programs apart", () => {
    expect(names(sortPrograms(list, { key: "processor", reversed: false }))).toBe("Browser Editor Mail");
    expect(names(sortPrograms(list, { key: "memory", reversed: true }))).toBe("Browser Mail Editor");
    expect(names(sortPrograms(list, { key: "name", reversed: false }))).toBe("Browser Editor Mail");
    expect(names(list)).toBe("Mail Browser Editor");
  });

  it("finds by name and by file", () => {
    expect(names(findPrograms(list, " ED"))).toBe("Editor");
    expect(names(findPrograms(list, "mail.exe"))).toBe("Mail");
    expect(findPrograms(list, "")).toHaveLength(3);
  });

  it("keeps an order and puts new ones last", () => {
    expect(names(inOrder(list, ["editor.exe", "gone.exe", "mail.exe"]))).toBe("Editor Mail Browser");
  });

  it("leaves some room above the highest value", () => {
    expect(topOf([null, 50], 10)).toBeCloseTo(55);
    expect(topOf([], 10)).toBeCloseTo(11);
  });
});
