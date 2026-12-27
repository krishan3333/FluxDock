import { describe, expect, it } from "vitest";
import { countFiles, describeItem } from "./shelf";

describe("the file shelf", () => {
  it("counts in words", () => {
    expect([1, 3].map(countFiles)).toEqual(["1 file was", "3 files were"]);
  });

  it("describes what is on it", () => {
    const item = { id: 1, name: "Report.pdf", folder: "C:\\Docs", kind: "file" } as const;
    expect(describeItem(item)).toBe("Report.pdf, file, in C:\\Docs");
    expect(describeItem({ ...item, kind: "missing" })).toBe("Report.pdf, missing, in C:\\Docs");
    expect(describeItem({ ...item, name: "D:\\", folder: "", kind: "folder" })).toBe("D:\\, folder");
  });
});
