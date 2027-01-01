import { Dock } from "./components/dock/Dock";
import { Recovery } from "./components/dock/Recovery";
import { Root } from "./Root";
import { connectBadges } from "./stores/badgeStore";
import { connectBin } from "./stores/binStore";
import { connectClipboard } from "./stores/clipboardStore";
import { connectDock } from "./stores/dockStore";
import { connectGauges } from "./stores/gaugeStore";
import { connectIsland } from "./stores/islandStore";
import { connectLauncher } from "./stores/launcherStore";
import { connectNews } from "./stores/newsStore";
import { connectPreviews } from "./stores/previewStore";
import { connectFilePreview } from "./stores/filePreviewStore";
import { connectShelf } from "./stores/shelfStore";
import { connectSwitcher } from "./stores/switcherStore";
import { connectSystem } from "./stores/systemStore";
import { connectTodos } from "./stores/todoStore";
import { connectWeather } from "./stores/weatherStore";

export function connect() {
  const parts = [
    connectBin, // Before the dock, whose preferences it waits for.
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
    connectFilePreview,
    connectSwitcher,
    connectBadges,
    connectGauges,
  ];
  for (const part of parts) {
    part().catch((error: unknown) => console.error(`${part.name} failed`, error));
  }
}

export const view = (
  <Root>
    <Recovery>
      <Dock />
    </Recovery>
  </Root>
);
