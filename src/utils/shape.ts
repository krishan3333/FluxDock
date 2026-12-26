import type { DockPreferences } from "../types/ipc";

/** The dock's proportions in logical pixels, derived from the preferences. */
export interface Shape {
  /** Of every capsule. */
  height: number;
  radius: number;
  icon: number;
  /** An icon and the space around it. */
  slot: number;
  /** Between the dock and the bottom of the screen. */
  margin: number;
  /** Of the icon under the pointer. */
  maxScale: number;
}

/** Smallest space kept above and below an icon, with room for its indicator. */
const ICON_MARGIN = 8;

type ShapePreferences = Pick<
  DockPreferences,
  "dockSize" | "cornerRadius" | "iconSize" | "iconSpacing" | "bottomMargin" | "magnification" | "magnificationScale"
>;

export function shapeOf(preferences: ShapePreferences): Shape {
  const height = preferences.dockSize;
  const icon = Math.min(preferences.iconSize, height - ICON_MARGIN * 2);
  return {
    height,
    radius: Math.min(preferences.cornerRadius, height / 2),
    icon,
    slot: icon + preferences.iconSpacing,
    margin: preferences.bottomMargin,
    maxScale: preferences.magnification ? preferences.magnificationScale / 100 : 1,
  };
}
