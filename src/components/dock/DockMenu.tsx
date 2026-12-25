import { Layers2, Pin, PinOff, Plus, Power, RotateCw, X, ZoomIn } from "lucide-react";
import { useEffect } from "react";
import { dock } from "../../services/dock";
import { type Menu as MenuState, useDockStore } from "../../stores/dockStore";
import type { DockApp } from "../../types/ipc";
import { Menu, MenuHeading, MenuItem, MenuSeparator } from "../common/Menu";

interface DockMenuProps {
  menu: MenuState;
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
    <Menu label={app?.name ?? "FluxDock"} anchor={menu.anchor} viewport={viewport}>
      {app ? <AppItems app={app} close={closeMenu} /> : <DockItems close={closeMenu} />}
    </Menu>
  );
}

function AppItems({ app, close }: { app: DockApp; close: () => void }) {
  const select = (action: () => Promise<void>) => () => {
    close();
    run(action());
  };
  const count = app.windows.length;

  return (
    <>
      <MenuHeading>{app.name}</MenuHeading>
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
                  className="text-ink-muted hover:text-ink absolute top-1 right-1 grid size-6 place-items-center rounded-md bg-[#26252f] opacity-0 group-hover/window:opacity-100 hover:bg-[#3a3947] focus-visible:opacity-100"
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
        icon={app.pinned ? PinOff : Pin}
        onSelect={select(() => dock.setPinned(app.id, !app.pinned))}
      >
        {app.pinned ? "Unpin from dock" : "Pin to dock"}
      </MenuItem>
      {count > 0 && (
        <MenuItem icon={X} onSelect={select(() => dock.closeAll(app.id))}>
          {count > 1 ? `Close ${count} windows` : "Close window"}
        </MenuItem>
      )}
    </>
  );
}

function DockItems({ close }: { close: () => void }) {
  const preferences = useDockStore((state) => state.preferences);
  const setPreferences = useDockStore((state) => state.setPreferences);
  return (
    <>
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
