import type { DockPreferences } from "../types/ipc";

export type Background = "appBackground" | "widgetBackground" | "islandBackground" | "controlBackground";
type Look = Pick<
  DockPreferences,
  | Background
  | "dockLayout"
  | "indicatorStyle"
  | "iconShadow"
  | "iconSpacing"
  | "cornerRadius"
  | "dockSize"
  | "iconSize"
  | "bottomMargin"
  | "transparency"
  | "blur"
>;

// Presets change only the dock's appearance. In particular they never replace
// the user's widget list, theme, accent, animation or accessibility preferences.
const classic: Look = {
  dockLayout: "capsules",
  appBackground: true,
  widgetBackground: true,
  islandBackground: true,
  controlBackground: true,
  indicatorStyle: "adaptive",
  iconShadow: false,
  iconSpacing: 12,
  cornerRadius: 26,
  dockSize: 56,
  iconSize: 32,
  bottomMargin: 12,
  transparency: 38,
  blur: true,
};

const floating: Look = {
  ...classic,
  appBackground: false,
  widgetBackground: false,
  islandBackground: false,
  controlBackground: false,
  indicatorStyle: "dots",
  iconShadow: true,
  dockSize: 64,
  iconSize: 48,
};

export const presets = {
  Classic: classic,
  "Floating Icons": floating,
  Glass: {
    ...classic,
    dockLayout: "unified",
    cornerRadius: 20,
    dockSize: 64,
    iconSize: 44,
    indicatorStyle: "dots",
    iconShadow: true,
    transparency: 60,
  },
  Minimal: {
    ...floating,
    iconSize: 28,
    dockSize: 48,
    iconSpacing: 8,
    iconShadow: false,
    indicatorStyle: "none",
  },
  Split: {
    ...classic,
    appBackground: false,
    iconShadow: true,
    cornerRadius: 16,
    iconSize: 40,
  },
  "Edge to edge": {
    ...classic,
    dockLayout: "fullWidth",
    bottomMargin: 0,
    cornerRadius: 0,
    dockSize: 48,
    iconSpacing: 16,
    indicatorStyle: "lines",
    transparency: 18,
  },
} satisfies Record<string, Look>;

export type Preset = keyof typeof presets;
export const presetNames = Object.keys(presets) as Preset[];

// Derive selection so that edits, a reset or a change from another window
// can never leave a stale preset label.
export function matchingPreset(preferences: Look) {
  const keys = Object.keys(classic) as (keyof Look)[];
  return presetNames.find((name) => keys.every((key) => presets[name][key] === preferences[key]));
}

export function hasBackground(look: Look) {
  return (
    look.dockLayout !== "capsules" ||
    look.appBackground ||
    look.widgetBackground ||
    look.islandBackground ||
    look.controlBackground
  );
}

export function surface(look: Look, group: Background, expanded = false) {
  if (expanded) return "panel";
  if (look.dockLayout !== "capsules") return "shared";
  return look[group] ? "panel" : "floating";
}

export function indicatorWidth(style: Look["indicatorStyle"], active: boolean, windows: number) {
  switch (style) {
    case "none":
      return 0;
    case "dots":
      return 4;
    case "lines":
      return active ? 18 : 10;
    case "adaptive":
      return active ? 16 : windows > 1 ? 9 : 4;
  }
}
