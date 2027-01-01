import { usePreferences } from "../../stores/settingsStore";
import { Card, Row, Segmented, SwitchRow } from "./controls";

/** For a dock that hides, under the switch for that. */
export function AttentionRow() {
  const [{ autoHide, onAttention }, change] = usePreferences();
  if (!autoHide) return null;
  return (
    <Row title="When an app asks for you" hint="What the hidden dock does then">
      <Segmented
        label="When an app asks for you"
        value={onAttention}
        options={[
          { value: "briefly", name: "Show briefly" },
          { value: "untilSeen", name: "Until you look" },
          { value: "stayHidden", name: "Stay hidden" },
        ]}
        onChange={(onAttention) => change({ onAttention })}
      />
    </Row>
  );
}

export function ShelfSettings() {
  const [{ shelfDrag, rememberShelf }, change] = usePreferences();
  return (
    <Card title="File shelf">
      <Row
        title="Dragging a file out"
        hint={shelfDrag === "move" ? "Folders take the file itself, other apps a copy" : "The file stays where it is"}
      >
        <Segmented
          label="Dragging a file out of the shelf"
          value={shelfDrag}
          options={[
            { value: "copy", name: "Copies it" },
            { value: "move", name: "Moves it" },
          ]}
          onChange={(shelfDrag) => change({ shelfDrag })}
        />
      </Row>
      <SwitchRow
        title="Remember the shelf after a restart"
        hint="Stores where the files are, encrypted for your Windows account. Turning this off deletes the list from the disk"
        checked={rememberShelf}
        onChange={(rememberShelf) => change({ rememberShelf })}
      />
    </Card>
  );
}

/** Parts of the dock that are off at first. */
export function PartRows() {
  const [{ bin, desktopCorner }, change] = usePreferences();
  return (
    <>
      <SwitchRow
        title="Recycle Bin"
        hint="Opens it, and deletes files you drop on it. Right-click to empty it"
        checked={bin}
        onChange={(bin) => change({ bin })}
      />
      <SwitchRow
        title="Show desktop corner"
        hint="A thin button at the very end of the dock"
        checked={desktopCorner}
        onChange={(desktopCorner) => change({ desktopCorner })}
      />
    </>
  );
}

export function IconSettings() {
  const [{ badges, island, middleClick, jumpLists }, change] = usePreferences();
  const readable = island.enabled && island.notifications;
  return (
    <Card title="Icons">
      <SwitchRow
        title="Unread badges"
        hint={
          readable
            ? "Counts an app's notifications until you open it"
            : "Turn on Windows notifications under Widgets to use this"
        }
        checked={badges && readable}
        disabled={!readable}
        onChange={(badges) => change({ badges })}
      />
      <SwitchRow
        title="Recent items and tasks"
        hint="In the menu of each app, as Windows itself lists them"
        checked={jumpLists}
        onChange={(jumpLists) => change({ jumpLists })}
      />
      <Row title="Middle-click">
        <Segmented
          label="Middle-click"
          value={middleClick}
          options={[
            { value: "newWindow", name: "Opens another window" },
            { value: "close", name: "Closes the app" },
          ]}
          onChange={(middleClick) => change({ middleClick })}
        />
      </Row>
    </Card>
  );
}
