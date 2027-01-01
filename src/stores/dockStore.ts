import { create } from "zustand";
import { dock, on } from "../services/dock";
import { createPreferenceSender } from "../services/preferences";
import { rearrange } from "../utils/layout";
import { dismissPreview } from "./previewStore";
import type { Display, DockApp, DockPreferences, LauncherApp, Surroundings, TrayApp } from "../types/ipc";

/** The small window above a widget. */
export type CardKind = "performance" | "network" | "volume" | "battery" | "clock" | "weather" | "tray" | "shelf" | "language";

export type Menu =
  | { kind: "card"; card: CardKind; anchor: number }
  | { kind: "app"; appId: string; anchor: number }
  | { kind: "tray"; app: TrayApp; anchor: number }
  | { kind: "dock"; anchor: number }
  | { kind: "bin"; anchor: number }
  | { kind: "widgets"; anchor: number };

interface DockStore {
  loaded: boolean;
  apps: DockApp[];
  /** Applications the user removed from the dock. */
  hidden: LauncherApp[];
  preferences: DockPreferences;
  nativeBackdrop: boolean;
  surroundings: Surroundings;
  /** An auto-hiding dock is out of sight. */
  tucked: boolean;
  displays: Display[];
  menu: Menu | null;
  /** The user is rearranging the dock. */
  editing: boolean;
  openMenu: (menu: Menu) => void;
  closeMenu: () => void;
  setEditing: (editing: boolean) => void;
  /** Moves icons; those not mentioned stay where they are. */
  reorderApps: (ids: string[]) => void;
  /** Rejects when the change was refused, after undoing it. */
  setPreferences: (change: Partial<DockPreferences>) => Promise<void>;
}

export const useDockStore = create<DockStore>()((set, get) => ({
  loaded: false,
  apps: [],
  hidden: [],
  // Nothing is drawn before the real ones arrive.
  preferences: {} as DockPreferences,
  nativeBackdrop: false,
  surroundings: { light: false, wallpaper: null, lightBottom: null },
  tucked: false,
  displays: [],
  menu: null,
  editing: false,

  openMenu: (menu) => {
    dismissPreview();
    set({ menu });
  },
  closeMenu: () => {
    if (get().menu) set({ menu: null });
  },

  setEditing: (editing) => {
    dismissPreview();
    set({ editing, menu: null });
  },

  // Applied immediately so a dropped icon settles without waiting for the
  // round trip; the next snapshot confirms or corrects it.
  reorderApps: (ids) => {
    const previous = get().apps;
    set({ apps: rearrange(previous, ids) });
    dock.reorderApps(ids).catch((error: unknown) => {
      console.error("Could not save the new order", error);
      set({ apps: previous });
    });
  },

  setPreferences: (change) => preferenceSender.change(change),
}));

export const preferenceSender = createPreferenceSender(dock.setPreferences, (preferences) =>
  useDockStore.setState({ preferences }),
);

/** Subscribes before reading the initial state so no change can be missed. */
export async function connectDock(): Promise<void> {
  const { setState } = useDockStore;
  await Promise.all([
    on("dock:snapshot", setState),
    on("dock:preferences", preferenceSender.confirm),
    on("dock:backdrop", (nativeBackdrop) => setState({ nativeBackdrop })),
    on("dock:surroundings", (surroundings) => setState({ surroundings })),
    on("dock:displays", (displays) => setState({ displays })),
    on("dock:pressed-outside", () => useDockStore.getState().closeMenu()),
    on("dock:edit", () => useDockStore.getState().setEditing(true)),
  ]);
  const { snapshot, preferences, revision, resetRevision, ...rest } = await dock.state();
  preferenceSender.confirm({ preferences, revision, resetRevision });
  setState({ loaded: true, ...snapshot, ...rest });
}
