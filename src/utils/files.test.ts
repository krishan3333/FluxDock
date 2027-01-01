import { describe, expect, it } from "vitest";
import type { FoundFile } from "../types/ipc";
import { formatSize, shortFolder } from "./files";
import { findAll, indexOfKey, keyAt, withFiles } from "./palette";

describe("files", () => {
  it("shortens long folders in the middle", () => {
    expect(shortFolder("D:\\")).toBe("D:\\");
    expect(shortFolder("D:\\work")).toBe("D:\\work");
    expect(shortFolder("C:\\Users\\me\\Documents\\2026\\tax")).toBe("C:\\…\\2026\\tax");
    expect(shortFolder("")).toBe("");
  });

  it("writes sizes the way people read them", () => {
    expect(formatSize(0, "en")).toBe("0 bytes");
    expect(formatSize(1536, "en")).toBe("1.5 KB");
    expect(formatSize(1023 * 1024, "en")).toBe("1 MB");
    expect(formatSize(25 * 1024 ** 3, "en")).toBe("25 GB");
  });

  it("puts files between the commands and looking elsewhere", () => {
    const file: FoundFile = { id: 4, name: "lock.txt", folder: "D:\\a", isFolder: false };
    const inputs = { query: "lock", apps: [], docked: [], muted: false, awake: false, webSearch: "off" as const };
    const titles = (found: FoundFile[]) => withFiles(findAll(inputs), found).map(({ title }) => title);
    expect(titles([])).toEqual(["Commands", "Look elsewhere"]);
    expect(titles([file])).toEqual(["Commands", "Files", "Look elsewhere"]);
  });

  it("keeps an entry selected when files come before it", () => {
    const file: FoundFile = { id: 4, name: "lock.txt", folder: "D:\\a", isFolder: false };
    const before = findAll({ query: "lock", apps: [], docked: [], muted: false, awake: false, webSearch: "off" });
    const last = before.reduce((sum, section) => sum + (section.kind === "apps" ? section.apps : section.rows).length, -1);
    const key = keyAt(before, last)!;
    expect(indexOfKey(before, key)).toBe(last);
    expect(indexOfKey(withFiles(before, [file]), key)).toBe(last + 1);
    expect(keyAt(before, last + 1)).toBeNull();
    expect(keyAt(before, -1)).toBeNull();
    expect(indexOfKey(before, "gone")).toBe(-1);
  });
});
