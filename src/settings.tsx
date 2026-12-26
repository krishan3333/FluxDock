import { Settings } from "./components/settings/Settings";
import { Root } from "./Root";
import { connectDock } from "./stores/dockStore";
import { connectSettings } from "./stores/settingsStore";

export function connect() {
  for (const part of [connectDock, connectSettings]) {
    part().catch((error: unknown) => console.error(`${part.name} failed`, error));
  }
}

export const view = (
  <Root>
    <Settings />
  </Root>
);
