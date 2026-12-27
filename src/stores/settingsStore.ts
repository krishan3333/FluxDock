import { create } from "zustand";
import { on } from "../services/dock";
import { launcher } from "../services/launcher";
import { settings } from "../services/settings";
import type { DockPreferences } from "../types/ipc";
import { preferenceSender, useDockStore } from "./dockStore";
import { useLauncherStore } from "./launcherStore";

interface SettingsStore {
  launchOnStartup: boolean;
  version: string;
  /** The last thing that did not work, in words for the user. */
  problem: string | null;
}

export const useSettingsStore = create<SettingsStore>()(() => ({
  launchOnStartup: false,
  version: "",
  problem: null,
}));

const { setState } = useSettingsStore;

/** Runs something the user asked for and tells them if it fails. */
export function attempt(action: Promise<unknown>): Promise<void> {
  setState({ problem: null });
  return action.then(
    () => undefined,
    (error: unknown) => {
      console.error("Settings action failed", error);
      setState({ problem: String(error) });
    },
  );
}

export function usePreferences() {
  const preferences = useDockStore((state) => state.preferences);
  const change = (change: Partial<DockPreferences>) =>
    void attempt(useDockStore.getState().setPreferences(change));
  return [preferences, change] as const;
}

// The registry and preferences are separate writes, but reset affects both.
let startupWrite = Promise.resolve();

export function setLaunchOnStartup(launchOnStartup: boolean) {
  setState({ launchOnStartup });
  startupWrite = attempt(startupWrite.then(() => settings.setLaunchOnStartup(launchOnStartup)));
  refresh();
}

export function resetSettings() {
  const pending = startupWrite;
  startupWrite = attempt(preferenceSender.reset(() => pending.then(settings.reset)));
  refresh();
}

function refresh() {
  const latest = startupWrite;
  attemptQuietly(
    latest.then(async () => {
      if (latest !== startupWrite) return;
      const state = await settings.state();
      if (latest === startupWrite) setState(state);
    }),
  );
}

function attemptQuietly(action: Promise<unknown>) {
  action.catch((error: unknown) => console.error("Could not read the settings", error));
}

export async function connectSettings(): Promise<void> {
  await on("launcher:apps", (apps) => useLauncherStore.setState({ apps }));
  refresh();
  const { apps, shortcutReady, clipboardShortcutReady } = await launcher.state();
  useLauncherStore.setState({ apps, shortcutReady, clipboardShortcutReady });
}
