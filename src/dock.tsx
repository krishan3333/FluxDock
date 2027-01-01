import { Dock } from "./components/dock/Dock";
import { Root } from "./Root";
import { connectClipboard } from "./stores/clipboardStore";
import { connectDock } from "./stores/dockStore";
import { connectIsland } from "./stores/islandStore";
import { connectLauncher } from "./stores/launcherStore";
import { connectNews } from "./stores/newsStore";
import { connectPreviews } from "./stores/previewStore";
import { connectShelf } from "./stores/shelfStore";
import { connectSystem } from "./stores/systemStore";
import { connectTodos } from "./stores/todoStore";
import { connectWeather } from "./stores/weatherStore";

export function connect() {
  const parts = [
    connectDock,
    connectIsland,
    connectNews,
    connectSystem,
    connectWeather,
    connectLauncher,
    connectClipboard,
    connectTodos,
    connectPreviews,
    connectShelf,
  ];
  for (const part of parts) {
    part().catch((error: unknown) => console.error(`${part.name} failed`, error));
  }
}

export const view = (
  <Root>
    <Dock />
  </Root>
);
