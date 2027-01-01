import { AppWindow, ChevronUp, LayoutGrid, type LucideIcon, SlidersHorizontal, Sparkles, Trash2 } from "lucide-react";
import type { DockPreferences, Piece, Places, Widget } from "../types/ipc";
import { groupWidgets, type WidgetGroup, WIDGETS } from "./widgets";

export type Zone = keyof Places;
export const ZONES: readonly Zone[] = ["left", "center", "right"];

export const PIECES: Record<Piece, { name: string; icon: LucideIcon }> = {
  ...(Object.fromEntries(WIDGETS.map(({ widget, name, icon }) => [widget, { name, icon }])) as Record<
    Widget,
    { name: string; icon: LucideIcon }
  >),
  cpu: { name: "CPU", icon: WIDGETS.find(({ widget }) => widget === "cpu")!.icon },
  clock: { name: "Time", icon: WIDGETS.find(({ widget }) => widget === "clock")!.icon },
  speed: { name: "Speed", icon: WIDGETS.find(({ widget }) => widget === "speed")!.icon },
  language: { name: "Language", icon: WIDGETS.find(({ widget }) => widget === "language")!.icon },
  island: { name: "Island", icon: Sparkles },
  launcher: { name: "Launcher", icon: LayoutGrid },
  apps: { name: "Apps", icon: AppWindow },
  tray: { name: "App tray", icon: ChevronUp },
  bin: { name: "Recycle Bin", icon: Trash2 },
  controls: { name: "Options", icon: SlidersHorizontal },
};

/** Mirrors `Places::default` in the backend. */
export const DEFAULT_PLACES: Places = {
  left: [],
  center: [
    "cpu",
    "memory",
    "network",
    "speed",
    "volume",
    "microphone",
    "battery",
    "language",
    "clock",
    "weather",
    "island",
    "launcher",
    "apps",
    "tray",
    "bin",
    "controls",
  ],
  right: [],
};

const isWidget = (piece: Piece): piece is Widget => WIDGETS.some(({ widget }) => widget === piece);

type Shown = Pick<DockPreferences, "widgets" | "island" | "launcherButton" | "tray" | "bin">;

export function isShown(preferences: Shown, piece: Piece): boolean {
  if (isWidget(piece)) return preferences.widgets.includes(piece);
  if (piece === "island") return preferences.island.enabled;
  if (piece === "launcher") return preferences.launcherButton;
  if (piece === "tray") return preferences.tray;
  if (piece === "bin") return preferences.bin;
  return true;
}

/** Without the options button there would be no way back. */
export const canHide = (piece: Piece) => piece !== "apps" && piece !== "controls";

/** The change that shows or hides a part, leaving its place alone. */
export function showPiece(
  preferences: Shown & Pick<DockPreferences, "places">,
  piece: Piece,
  shown: boolean,
): Partial<DockPreferences> {
  if (isWidget(piece)) {
    const order = ZONES.flatMap((zone) => preferences.places[zone]).filter(isWidget);
    return {
      widgets: order.filter((widget) => (widget === piece ? shown : preferences.widgets.includes(widget))),
    };
  }
  if (piece === "island") return { island: { ...preferences.island, enabled: shown } };
  if (piece === "launcher") return { launcherButton: shown };
  if (piece === "bin") return { bin: shown };
  return piece === "tray" ? { tray: shown } : {};
}

/** Takes a part out and puts it before another one, or last in its new zone. */
export function placePiece(places: Places, piece: Piece, zone: Zone, before: Piece | null): Places {
  if (piece === before) return places;
  const without = Object.fromEntries(
    ZONES.map((name) => [name, places[name].filter((other) => other !== piece)]),
  ) as unknown as Places;
  const index = before ? without[zone].indexOf(before) : -1;
  return {
    ...without,
    [zone]: index < 0 ? [...without[zone], piece] : without[zone].toSpliced(index, 0, piece),
  };
}

/** One step along the parts that can be seen, on into the next zone at the end. */
export function stepPiece(places: Places, piece: Piece, by: -1 | 1, shown: (piece: Piece) => boolean): Places {
  const zone = ZONES.find((name) => places[name].includes(piece))!;
  const seen = places[zone].filter(shown);
  const index = seen.indexOf(piece);
  const next = seen[index + by];
  if (next) return placePiece(places, piece, zone, by < 0 ? next : (seen[index + 2] ?? null));
  const other = ZONES[ZONES.indexOf(zone) + by];
  if (!other) return places;
  return placePiece(places, piece, other, by > 0 ? (places[other].filter(shown)[0] ?? null) : null);
}

/** Whether anything is at the edges of the screen, which makes the row as wide. */
export const isSpread = (places: Places, shown: (piece: Piece) => boolean) =>
  places.left.some(shown) || places.right.some(shown);

export type Block = WidgetGroup | { kind: Exclude<Piece, Widget> };

/** What to draw in a zone: neighbouring widgets of a kind share a capsule. */
export function blocksOf(pieces: readonly Piece[]): Block[] {
  const blocks: Block[] = [];
  let widgets: Widget[] = [];
  const flush = () => {
    blocks.push(...groupWidgets(widgets));
    widgets = [];
  };
  for (const piece of pieces) {
    if (isWidget(piece)) {
      widgets.push(piece);
    } else {
      flush();
      blocks.push({ kind: piece });
    }
  }
  flush();
  return blocks;
}
