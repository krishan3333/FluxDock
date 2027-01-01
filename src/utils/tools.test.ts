import { describe, expect, it } from "vitest";
import { countKind, describeOutcome, offerName, shotTime } from "./tools";

const outcome = { made: [], folder: "", failed: [], why: null, stopped: false };

describe("converting", () => {
  it("names what will come out", () => {
    expect(offerName("picture", 3, "pdf")).toBe("One PDF");
    expect(offerName("picture", 1, "pdf")).toBe("PDF");
    expect(offerName("video", 1, "mp3")).toBe("Sound only, MP3");
    expect(offerName("sound", 1, "mp3")).toBe("MP3");
    expect(offerName("pdf", 1, "png")).toBe("Pages as PNG");
    expect(countKind("pdf", 2)).toBe("2 PDFs");
  });

  it("says how it went", () => {
    const text = (change: Partial<typeof outcome> | object) => describeOutcome({ ...outcome, ...change });
    expect(text({ made: ["a.jpg"], folder: "Trip" })).toEqual({ title: "Done", detail: "a.jpg is ready in Trip" });
    expect(text({ made: ["a.jpg", "b.jpg"], folder: "Trip", failed: ["c.png"], why: "It is damaged" }).detail).toBe(
      "2 files are ready in Trip. Not c.png: It is damaged",
    );
    expect(text({ failed: ["a"], why: "It is locked" })).toEqual({ title: "That did not work", detail: "It is locked" });
    expect(text({ stopped: true }).detail).toBe("Nothing was changed");
  });
});

describe("screenshots", () => {
  it("say when they were taken", () => {
    const now = new Date(2027, 0, 5, 15, 0).getTime();
    expect(shotTime(now - 20_000, now)).toBe("Just now");
    expect(shotTime(now - 5 * 60_000, now)).toBe("5 min ago");
    expect(shotTime(new Date(2027, 0, 5, 9, 5).getTime(), now, "en-GB")).toBe("09:05");
    expect(shotTime(new Date(2027, 0, 2, 9, 5).getTime(), now, "en-GB")).toBe("2 Jan");
  });
});
