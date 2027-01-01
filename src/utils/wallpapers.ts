import type { Wallpaper, WallpaperSection, WallpapersView } from "../types/ipc";

export const WALLPAPER_SECTIONS: readonly { value: WallpaperSection; name: string; about: string }[] = [
  { value: "calm", name: "Calm", about: "Quiet, painted landscapes" },
  { value: "nature", name: "Nature", about: "Mountains, forests and water" },
  { value: "space", name: "Space", about: "Stars, planets and nebulae" },
  { value: "city", name: "City", about: "Skylines and streets" },
  { value: "minimal", name: "Minimal", about: "Little to distract you" },
  { value: "anime", name: "Anime", about: "Drawn scenery" },
  { value: "today", name: "Bing today", about: "Bing's picture of the day" },
  { value: "photos", name: "Photos", about: "Photographs from Unsplash" },
];

export const sectionName = (section: WallpaperSection) =>
  WALLPAPER_SECTIONS.find(({ value }) => value === section)?.name ?? section;

const SERVICES = { bing: "Bing", wallhaven: "Wallhaven", picsum: "Unsplash" };

/** The heading of a picture. Few services give one. */
export function wallpaperTitle({ title, author, service }: Wallpaper): string {
  if (title) return title;
  if (service === "picsum" && author) return `Photo by ${author}`;
  return service ? `A picture from ${SERVICES[service]}` : "Your own picture";
}

export interface Credit {
  text: string;
  /** Opened in the browser. */
  address?: string;
}

/** Who made it, and where it comes from. */
export function credits({ service, author, page, original }: Wallpaper): Credit[] {
  if (!service) return [{ text: "From this computer" }];
  const name = SERVICES[service];
  const source: Credit = page ? { text: `See it on ${name}`, address: page } : { text: name };
  const found: Credit[] = [];
  if (author) found.push({ text: `© ${author}` });
  found.push(source);
  if (original) found.push({ text: `Original at ${host(original)}`, address: original });
  return found;
}

function host(address: string): string {
  return /^https:\/\/(?:www\.)?([^/?#:]+)/.exec(address)?.[1] ?? "its source";
}

export const wallpaperSize = ({ width, height }: Wallpaper) => (width && height ? `${width} × ${height}` : "");

/** Where it is now: nowhere, on some displays, or on all of them. */
export function shownOn(view: WallpapersView | null, id: string): "none" | "some" | "all" {
  const displays = view?.displays ?? [];
  const count = displays.filter(({ picture }) => picture === id).length;
  if (count === 0) return "none";
  return count === displays.length ? "all" : "some";
}

/** The one before or after it, going round at the ends. */
export function neighbour(list: readonly Wallpaper[], id: string, by: 1 | -1): Wallpaper | undefined {
  const index = list.findIndex((picture) => picture.id === id);
  return index < 0 ? undefined : list[(index + by + list.length) % list.length];
}

/**
 * Every ninth is four times as large, on alternate sides. In three columns, it
 * and the eight after it fill four rows.
 */
export function largeSide(index: number, count: number): "left" | "right" | null {
  if (index % 9 !== 0 || count - index < 3) return null; // The last rows would have holes.
  return index % 18 === 0 ? "left" : "right";
}
