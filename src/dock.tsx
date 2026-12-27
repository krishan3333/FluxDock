import { Dock } from "./components/dock/Dock";
import { Root } from "./Root";
import { connectClipboard } from "./stores/clipboardStore";
import { connectDock } from "./stores/dockStore";
import { connectIsland } from "./stores/islandStore";
import { connectLauncher } from "./stores/launcherStore";
import { connectPreviews } from "./stores/previewStore";
import { connectShelf } from "./stores/shelfStore";
import { connectSystem } from "./stores/systemStore";

export function connect() {
  for (const part of [connectDock, connectIsland, connectSystem, connectLauncher, connectClipboard, connectPreviews, connectShelf]) {
    part().catch((error: unknown) => console.error(`${part.name} failed`, error));
  }
}

export const view = (
  <Root>
    <Dock />
  </Root>
);
