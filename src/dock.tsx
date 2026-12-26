import { Dock } from "./components/dock/Dock";
import { Root } from "./Root";
import { connectDock } from "./stores/dockStore";
import { connectIsland } from "./stores/islandStore";
import { connectLauncher } from "./stores/launcherStore";
import { connectPreviews } from "./stores/previewStore";
import { connectSystem } from "./stores/systemStore";

export function connect() {
  for (const part of [connectDock, connectIsland, connectSystem, connectLauncher, connectPreviews]) {
    part().catch((error: unknown) => console.error(`${part.name} failed`, error));
  }
}

export const view = (
  <Root>
    <Dock />
  </Root>
);
