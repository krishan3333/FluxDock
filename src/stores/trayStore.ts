import { create } from "zustand";
import { system } from "../services/system";
import type { TrayApp } from "../types/ipc";

/** Programs change their icons at any time, for example for a new message. */
const INTERVAL = 1_000;

export const useTrayStore = create<{ apps: TrayApp[] }>()(() => ({ apps: [] }));

async function refresh() {
  try {
    const apps = await system.trayApps();
    const known = useTrayStore.getState().apps;
    if (JSON.stringify(apps) !== JSON.stringify(known)) useTrayStore.setState({ apps });
  } catch (error) {
    console.warn("Could not list the background applications", error);
  }
}

/** Keeps the list current until the returned function is called. */
export function watchTray(): () => void {
  let timer: ReturnType<typeof setTimeout>;
  let stopped = false;
  const next = async () => {
    await refresh();
    if (!stopped) timer = setTimeout(next, INTERVAL);
  };
  void next();
  return () => {
    stopped = true;
    clearTimeout(timer);
  };
}
