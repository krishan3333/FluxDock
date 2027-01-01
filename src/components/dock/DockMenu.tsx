import {
  Activity,
  ChartNoAxesColumn,
  ChevronUp,
  ClipboardList,
  Coffee,
  EyeOff,
  Layers2,
  LayoutDashboard,
  Monitor,
  MonitorDown,
  Move,
  Pin,
  PinOff,
  Plus,
  Power,
  RotateCw,
  Settings2,
  Trash2,
  X,
  ZoomIn,
} from "lucide-react";
import { useEffect } from "react";
import { dock } from "../../services/dock";
import { system } from "../../services/system";
import { useIslandStore } from "../../stores/islandStore";
import { openHub, openLauncher } from "../../stores/launcherStore";
import { type Menu as MenuState, useDockStore } from "../../stores/dockStore";
import type { DockApp, DockPreferences, TrayApp } from "../../types/ipc";
import { applicationId } from "../../utils/apps";
import { isShown, showPiece } from "../../utils/places";
import { WIDGETS } from "../../utils/widgets";
import { EndTask, JumpList } from "./AppExtras";
import { BinItems } from "./BinMenu";
import { Menu, MenuHeading, MenuItem, MenuSeparator } from "../common/Menu";

interface DockMenuProps {
  menu: Exclude<MenuState, { kind: "card" }>;
  viewport: number;
}

function run(action: Promise<void>) {
  action.catch((error: unknown) => console.error("Dock action failed", error));
}

export function DockMenu({ menu, viewport }: DockMenuProps) {
  const app = useDockStore((state) =>
    menu.kind === "app" ? state.apps.find(({ id }) => id === menu.appId) : undefined,
  );
  const closeMenu = useDockStore((state) => state.closeMenu);
  const orphaned = menu.kind === "app" && !app;

  // The application quit while its menu was open.
  useEffect(() => {
    if (orphaned) closeMenu();
  }, [orphaned, closeMenu]);

  if (orphaned) return null;
  return (
    <Menu label={menu.kind === "tray" ? menu.app.name : menu.kind === "bin" ? "Recycle Bin" : (app?.name ?? "FluxDock")} anchor={menu.anchor} viewport={viewport}>
      {app && <AppItems app={app} close={closeMenu} />}
      {menu.kind === "tray" && <TrayItems app={menu.app} close={closeMenu} />}
      {menu.kind === "bin" && <BinItems close={closeMenu} />}
      {menu.kind === "dock" && <DockItems close={closeMenu} />}
      {menu.kind === "widgets" && <WidgetItems />}
    </Menu>
  );
}

function AppItems({ app, close }: { app: DockApp; close: () => void }) {
  const select = (action: () => Promise<void>) => () => {
    close();
    run(action());
  };
  const count = app.windows.length;
  // With one icon per window, only one of them is the pin itself.
  const id = applicationId(app.id);
  const pinned = useDockStore((state) => state.apps.some((other) => other.pinned && other.id === id));

  return (
    // The recent items give way when there is not enough room for everything.
    <div className="flex max-h-[calc(100vh_-_var(--dock-top)_-_36px)] flex-col *:shrink-0">
      <MenuHeading>{app.name}</MenuHeading>
      <JumpList appId={app.id} close={close} />
      {count > 0 && (
        <>
          <div className="menu-scroll max-h-48 overflow-y-auto">
            {app.windows.map((window) => (
              <div key={window.handle} className="group/window relative">
                <MenuItem onSelect={select(() => dock.focusWindow(window.handle))}>
                  <span className={window.minimized ? "text-ink-muted" : ""}>{window.title}</span>
                </MenuItem>
                <button
                  type="button"
                  aria-label={`Close ${window.title}`}
                  className="text-ink-muted hover:text-ink absolute top-1 right-1 grid size-6 place-items-center rounded-md bg-raised opacity-0 group-hover/window:opacity-100 hover:bg-raised-strong focus-visible:opacity-100"
                  onClick={() => run(dock.closeWindow(window.handle))}
                >
                  <X size={13} />
                </button>
              </div>
            ))}
          </div>
          <MenuSeparator />
        </>
      )}
      <MenuItem icon={Plus} onSelect={select(() => dock.launch(app.id))}>
        {count > 0 ? "Open another" : "Open"}
      </MenuItem>
      <MenuItem
        icon={pinned ? PinOff : Pin}
        onSelect={select(() => dock.setPinned(id, !pinned))}
      >
        {pinned ? "Unpin from dock" : "Pin to dock"}
      </MenuItem>
      <MenuItem icon={EyeOff} onSelect={select(() => dock.setExcluded(id, true))}>
        Hide from dock
      </MenuItem>
      {count > 0 && (
        <MenuItem icon={X} onSelect={select(() => dock.closeAll(app.id))}>
          {count > 1 ? `Close ${count} windows` : "Close window"}
        </MenuItem>
      )}
      {count > 0 && <EndTask appId={app.id} close={close} />}
    </div>
  );
}

/** For programs that did not hand in their icon, so that their own menu is out of reach. */
function TrayItems({ app, close }: { app: TrayApp; close: () => void }) {
  const select = (action: () => Promise<void>) => () => {
    close();
    run(action());
  };
  return (
    <>
      <MenuHeading>{app.name}</MenuHeading>
      <MenuItem icon={Plus} onSelect={select(() => system.openTrayApp(app.id))}>
        Open
      </MenuItem>
      <MenuItem icon={X} onSelect={select(() => system.endTrayApp(app.id))}>
        End task
      </MenuItem>
    </>
  );
}

function usePreferences() {
  const preferences = useDockStore((state) => state.preferences);
  const setPreferences = useDockStore((state) => state.setPreferences);
  return [preferences, (change: Partial<DockPreferences>) => run(setPreferences(change))] as const;
}

function WidgetItems() {
  const [preferences, change] = usePreferences();
  return (
    <>
      <MenuHeading>Widgets</MenuHeading>
      {WIDGETS.map(({ widget, name, icon }) => (
        <MenuItem
          key={widget}
          icon={icon}
          checked={isShown(preferences, widget)}
          onSelect={() => change(showPiece(preferences, widget, !isShown(preferences, widget)))}
        >
          {name}
        </MenuItem>
      ))}
      <MenuItem
        icon={ChevronUp}
        checked={preferences.tray}
        onSelect={() => change(showPiece(preferences, "tray", !preferences.tray))}
      >
        App tray
      </MenuItem>
      <MenuItem
        icon={Trash2}
        checked={!!preferences.bin}
        onSelect={() => change(showPiece(preferences, "bin", !preferences.bin))}
      >
        Recycle Bin
      </MenuItem>
      <MenuSeparator />
      <EditItem />
    </>
  );
}

function EditItem() {
  const setEditing = useDockStore((state) => state.setEditing);
  return (
    <MenuItem icon={Move} onSelect={() => setEditing(true)}>
      Edit dock…
    </MenuItem>
  );
}

function DockItems({ close }: { close: () => void }) {
  const [preferences, setPreferences] = usePreferences();
  const displays = useDockStore((state) => state.displays);
  const openMenu = useDockStore((state) => state.openMenu);
  const awake = useIslandStore((state) => state.awake);
  const keepAwake = useIslandStore((state) => state.keepAwake);
  const anchor = useDockStore((state) => state.menu?.anchor ?? 0);
  return (
    <>
      <MenuItem
        icon={Settings2}
        onSelect={() => {
          close();
          run(dock.openSettings());
        }}
      >
        Settings…
      </MenuItem>
      <EditItem />
      <MenuItem icon={LayoutDashboard} onSelect={() => openHub()}>
        Hub
      </MenuItem>
      <MenuItem icon={ClipboardList} onSelect={() => openLauncher("clipboard")}>
        Clipboard history
      </MenuItem>
      <MenuSeparator />
      <MenuItem
        icon={MonitorDown}
        onSelect={() => {
          close();
          run(dock.showDesktop());
        }}
      >
        Show desktop
      </MenuItem>
      <MenuItem
        icon={ChartNoAxesColumn}
        onSelect={() => {
          close();
          run(dock.openPage("taskManager"));
        }}
      >
        Task Manager
      </MenuItem>
      <MenuSeparator />
      <MenuItem icon={Coffee} checked={awake} onSelect={() => keepAwake(!awake)}>
        Keep awake
      </MenuItem>
      <MenuItem
        icon={Layers2}
        checked={preferences.alwaysOnTop}
        onSelect={() => setPreferences({ alwaysOnTop: !preferences.alwaysOnTop })}
      >
        Always on top
      </MenuItem>
      <MenuItem
        icon={ZoomIn}
        checked={preferences.magnification}
        onSelect={() => setPreferences({ magnification: !preferences.magnification })}
      >
        Magnify icons
      </MenuItem>
      <MenuItem icon={Activity} onSelect={() => openMenu({ kind: "widgets", anchor })}>
        Widgets…
      </MenuItem>
      {displays.length > 1 && (
        <>
          <MenuSeparator />
          {displays.map((display) => (
            <MenuItem
              key={display.id}
              icon={Monitor}
              checked={display.current}
              onSelect={() => {
                close();
                setPreferences({ display: display.primary ? null : display.id });
              }}
            >
              {`Display ${display.number} (${display.width} × ${display.height})`}
            </MenuItem>
          ))}
        </>
      )}
      <MenuSeparator />
      <MenuItem icon={RotateCw} onSelect={() => run(dock.restart())}>
        Restart FluxDock
      </MenuItem>
      <MenuItem
        icon={Power}
        onSelect={() => {
          close();
          run(dock.quit());
        }}
      >
        Quit FluxDock
      </MenuItem>
    </>
  );
}
