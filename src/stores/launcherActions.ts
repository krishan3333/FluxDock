import { dock } from "../services/dock";
import { system } from "../services/system";
import type { Action, Row } from "../utils/palette";
import { useDockStore } from "./dockStore";
import { useIslandStore } from "./islandStore";
import { closeLauncher, openLauncher, useLauncherStore } from "./launcherStore";

/** What the user can do by themselves when it did not work. */
const PROBLEMS: Partial<Record<Action["kind"], string>> = {
  copy: "Another program is using the clipboard. Try again",
  window: "That window could not be opened",
  power: "Windows did not allow that",
  place: "That could not be opened",
  brightness: "The brightness of this screen cannot be changed",
};

/** Carries out a row of the launcher and closes it, or says why it could not. */
export async function runRow({ action, title }: Row): Promise<void> {
  const island = useIslandStore.getState();
  try {
    switch (action.kind) {
      case "clipboard":
        return openLauncher("clipboard");
      case "copy":
        await dock.copyText(action.text);
        return closeLauncher();
      // While FluxDock still has the keyboard, so that Windows lets the other
      // window take it over.
      case "window":
        await dock.focusWindow(action.handle);
        return closeLauncher(false);
      case "page":
        await dock.openPage(action.page);
        return closeLauncher(false);
      case "place":
        await dock.openPlace(action.place, action.text);
        return closeLauncher(false);
      case "settings":
        await dock.openSettings();
        return closeLauncher(false);
      case "power":
        await dock.power(action.action);
        return closeLauncher(false);
      case "showDesktop":
        closeLauncher(false);
        return await dock.showDesktop();
      case "editDock":
        closeLauncher();
        return useDockStore.getState().setEditing(true);
      case "timer":
        island.controlTimer({ kind: "start", minutes: action.minutes });
        return closeLauncher();
      case "volume":
        island.setVolume(action.level);
        return closeLauncher();
      case "brightness":
        await system.setBrightness(action.level);
        return closeLauncher();
      case "mute":
        island.setMuted(action.muted);
        return closeLauncher();
      case "awake":
        island.keepAwake(action.on);
        return closeLauncher();
    }
  } catch (error) {
    console.error("Launcher command failed", title, error);
    useLauncherStore.setState({ problem: PROBLEMS[action.kind] ?? "That did not work" });
  }
}
