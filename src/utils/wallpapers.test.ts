import { describe, expect, it } from "vitest";
import type { Wallpaper, WallpapersView } from "../types/ipc";
import { credits, largeSide, neighbour, shownOn, wallpaperTitle } from "./wallpapers";

const picture = (change: Partial<Wallpaper>): Wallpaper => ({
  id: "a",
  service: null,
  title: "",
  about: "",
  author: "",
  page: "",
  original: "",
  width: 0,
  height: 0,
  color: null,
  ...change,
});

describe("wallpapers", () => {
  it("credit whoever made them", () => {
    const bing = picture({ service: "bing", author: "Ada/Agency", page: "https://www.bing.com/search" });
    expect(credits(bing)).toEqual([
      { text: "© Ada/Agency" },
      { text: "See it on Bing", address: "https://www.bing.com/search" },
    ]);
    const found = credits(picture({ service: "wallhaven", page: "https://wallhaven.cc/w/a", original: "https://www.art.example/x?y" }));
    expect(found.map(({ text }) => text)).toEqual(["See it on Wallhaven", "Original at art.example"]);
    expect(credits(picture({}))).toEqual([{ text: "From this computer" }]);
  });

  it("always have a heading", () => {
    expect(wallpaperTitle(picture({ title: "An old town", service: "bing" }))).toBe("An old town");
    expect(wallpaperTitle(picture({ service: "picsum", author: "Ada" }))).toBe("Photo by Ada");
    expect(wallpaperTitle(picture({}))).toBe("Your own picture");
  });

  it("know where they are", () => {
    const view = (...pictures: (string | null)[]): WallpapersView => ({
      displays: pictures.map((picture, number) => ({ id: `${number}`, number, width: 1, height: 1, picture })),
      recent: [],
      original: false,
      slideshow: false,
    });
    expect(shownOn(view("a", null), "a")).toBe("some");
    expect(shownOn(view("a", "a"), "a")).toBe("all");
    expect(shownOn(view(null), "a")).toBe("none");
    expect(shownOn(null, "a")).toBe("none");
  });

  it("go round at the ends", () => {
    const list = ["a", "b", "c"].map((id) => picture({ id }));
    expect(neighbour(list, "c", 1)?.id).toBe("a");
    expect(neighbour(list, "a", -1)?.id).toBe("c");
    expect(neighbour(list, "x", 1)).toBeUndefined();
  });

  it("fill whole rows of three, large ones included", () => {
    for (const count of [9, 15, 18, 24]) {
      const large = Array.from({ length: count }, (_, index) => largeSide(index, count)).filter(Boolean).length;
      expect((count + large * 3) % 3).toBe(0);
    }
    expect([largeSide(0, 24), largeSide(9, 24), largeSide(18, 24), largeSide(1, 24)]).toEqual(["left", "right", "left", null]);
    expect(largeSide(18, 20)).toBeNull();
  });
});
