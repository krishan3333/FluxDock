import { create } from "zustand";
import { dock, on } from "../services/dock";
import type { DockApp, DockPreferences } from "../types/ipc";

export type Menu =
  | { kind: "app"; appId: string; anchor: number }
  | { kind: "dock"; anchor: number };

interface DockStore {
  loaded: boolean;
  apps: DockApp[];
  preferences: DockPreferences;
  nativeBackdrop: boolean;
  menu: Menu | null;
  openMenu: (menu: Menu) => void;
  closeMenu: () => void;
  reorderPins: (ids: string[]) => void;
  setPreferences: (change: Partial<DockPreferences>) => void;
}

export const useDockStore = create<DockStore>()((set, get) => ({
  loaded: false,
  apps: [],
  preferences: { alwaysOnTop: true, magnification: true, timerMinutes: 25 },
  nativeBackdrop: false,
  menu: null,

  openMenu: (menu) => set({ menu }),
  closeMenu: () => {
    if (get().menu) set({ menu: null });
  },

  // Applied immediately so a dropped icon settles without waiting for the
  // round trip; the next snapshot confirms or corrects it.
  reorderPins: (ids) => {
    const previous = get().apps;
    const pinned = ids.flatMap((id) => previous.find((app) => app.id === id) ?? []);
    set({ apps: [...pinned, ...previous.filter((app) => !ids.includes(app.id))] });
    dock.reorderPins(ids).catch((error: unknown) => {
      console.error("Could not save the new order", error);
      set({ apps: previous });
    });
  },

  setPreferences: (change) => {
    const previous = get().preferences;
    const preferences = { ...previous, ...change };
    set({ preferences });
    dock.setPreferences(preferences).catch((error: unknown) => {
      console.error("Could not save preferences", error);
      set({ preferences: previous });
    });
  },
}));

/** Subscribes before reading the initial state so no change can be missed. */
export async function connectDock(): Promise<void> {
  const { setState } = useDockStore;
  await Promise.all([
    on("dock:snapshot", ({ apps }) => setState({ apps })),
    on("dock:preferences", (preferences) => setState({ preferences })),
    on("dock:backdrop", (nativeBackdrop) => setState({ nativeBackdrop })),
    on("dock:pressed-outside", () => useDockStore.getState().closeMenu()),
  ]);
  const { snapshot, preferences, nativeBackdrop } = await dock.state();
  setState({ loaded: true, apps: snapshot.apps, preferences, nativeBackdrop });
}
