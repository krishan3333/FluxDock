import { dock } from "../services/dock";
import { files } from "../services/files";
import { system } from "../services/system";
import { todos } from "../services/todos";
import type { Action, Row } from "../utils/palette";
import { useDockStore } from "./dockStore";
import { useIslandStore } from "./islandStore";
import { closeLauncher, focusDock, openHub, openLauncher, useLauncherStore } from "./launcherStore";
import { openShelf } from "./shelfStore";

/** By then the launcher has faded away. */
const OUT_OF_SIGHT = 300;

/** What the user can do by themselves when it did not work. */
const PROBLEMS: Partial<Record<Action["kind"], string>> = {
  copy: "Another program is using the clipboard. Try again",
  window: "That window could not be opened",
  power: "Windows did not allow that",
  place: "That could not be opened",
  screenshot: "The Snipping Tool could not be opened",
  brightness: "The brightness of this screen cannot be changed",
};

/** Carries out a row of the launcher and closes it, or says why it could not. */
export async function runRow({ action, title }: Row): Promise<void> {
  const island = useIslandStore.getState();
  try {
    switch (action.kind) {
      case "clipboard":
        return openLauncher("clipboard");
      case "todo":
        await todos.change({ kind: "add", text: action.text, when: action.when });
        return closeLauncher();
      case "todoList":
        focusDock();
        // Once the dock has the keyboard, which the card then takes from it.
        return void setTimeout(() => {
          useDockStore.getState().openMenu({ kind: "card", card: "clock", anchor: window.innerWidth / 2 });
          requestAnimationFrame(() => document.querySelector<HTMLElement>("[data-add-todo]")?.focus());
        });
      case "explain":
        return useLauncherStore.setState({ problem: action.text });
      case "shelf":
        return openShelf();
      // Out of the picture first.
      case "screenshot":
        closeLauncher(false);
        await new Promise((resolve) => setTimeout(resolve, OUT_OF_SIGHT));
        return await dock.screenshot(action.what);
      case "copy":
        await dock.copyText(action.text);
        return closeLauncher();
      // While FluxDock still has the keyboard, so that Windows lets the other
      // window take it over.
      case "window":
        await dock.focusWindow(action.handle);
        return closeLauncher(false);
      case "file":
        await files.open(action.id);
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
      case "hub":
        return openHub(action.tab);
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
    // It has closed already, and would not be seen saying why.
    if (action.kind === "screenshot") openLauncher();
    // The list says itself what is wrong, such as that it is full.
    const problem = action.kind === "todo" || action.kind === "file" ? String(error) : (PROBLEMS[action.kind] ?? "That did not work");
    useLauncherStore.setState({ problem });
  }
}

/** Opens its folder in File Explorer, with it selected. */
export async function showFile(id: number): Promise<void> {
  try {
    await files.show(id);
    closeLauncher(false);
  } catch (error) {
    useLauncherStore.setState({ problem: String(error) });
  }
}
