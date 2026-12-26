import { describe, expect, it } from "vitest";
import { score, search } from "./fuzzy";

const APPS = [
  "Calculator",
  "Event Viewer",
  "Microsoft Edge",
  "Notepad",
  "OneNote",
  "PostgreSQL 18",
  "Task Scheduler",
  "Visual Studio 2022",
  "Visual Studio Code",
  "Éditeur",
].map((name) => ({ name }));
const names = (query: string) => search(query, APPS).map(({ name }) => name);

describe("fuzzy search", () => {
  it("prefers the start of a name, then the start of a word, then the middle", () => {
    expect(names("note").slice(0, 2)).toEqual(["Notepad", "OneNote"]);
    expect(names("edge")).toEqual(["Microsoft Edge"]);
    expect(names("code")[0]).toBe("Visual Studio Code");
  });

  it("finds initials and runs across words", () => {
    expect(names("vsc")[0]).toBe("Visual Studio Code");
    expect(names("vs code")[0]).toBe("Visual Studio Code");
    expect(names("tasksch")[0]).toBe("Task Scheduler");
  });

  it("forgives a missing letter but not a coincidence", () => {
    expect(names("calcultor")).toEqual(["Calculator"]);
    expect(names("notpad")[0]).toBe("Notepad");
    expect(names("xyz")).toEqual([]);
    expect(score("mde", "Command Prompt for Developers")).toBeNull();
  });

  it("ignores case and accents", () => {
    expect(names("EDITEUR")).toEqual(["Éditeur"]);
    expect(names("éditeur")).toEqual(["Éditeur"]);
  });

  it("matches everything, in order, when nothing was typed", () => {
    expect(names("  ")).toEqual(APPS.map(({ name }) => name));
  });
});
