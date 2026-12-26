import { type MouseEvent, useEffect, useState } from "react";
import { system } from "../../services/system";
import { useDockStore } from "../../stores/dockStore";
import { useTrayStore, watchTray } from "../../stores/trayStore";
import type { TrayApp, TrayClick } from "../../types/ipc";
import { AppImage } from "../common/AppImage";

/** How long a second click may take; some programs only open on two. */
const DOUBLE_CLICK = 450;

const attempt = (app: TrayApp, action: Promise<void>) =>
  void action.catch((error: unknown) => console.error("The app tray could not reach", app.name, error));

/** Clicks go to the program itself, which answers as it would in the taskbar. */
function useTrayClicks() {
  const closeMenu = useDockStore((state) => state.closeMenu);
  const [clicked, setClicked] = useState(false);

  // Stays open for a moment, or there would be nothing to click again.
  useEffect(() => {
    if (!clicked) return;
    const timer = setTimeout(closeMenu, DOUBLE_CLICK);
    return () => clearTimeout(timer);
  }, [clicked, closeMenu]);

  const send = (app: TrayApp, click: TrayClick) => attempt(app, system.clickTrayIcon(app.id, click));

  const onClick = (app: TrayApp, event: MouseEvent) => {
    if (!app.live) {
      closeMenu();
      return attempt(app, system.openTrayApp(app.id));
    }
    const again = event.detail === 2;
    if (again) closeMenu();
    else setClicked(true);
    send(app, again ? "double" : "left");
  };

  const onContextMenu = (app: TrayApp) => {
    if (app.live) {
      closeMenu();
      return send(app, "right");
    }
    const { menu, openMenu } = useDockStore.getState();
    if (app.running && menu) openMenu({ kind: "tray", app, anchor: menu.anchor });
  };

  return { onClick, onContextMenu };
}

export function TrayCard() {
  const apps = useTrayStore((state) => state.apps);
  const [all, setAll] = useState(false);
  useEffect(watchTray, []);
  const running = apps.filter((app) => app.running);
  const others = apps.filter((app) => !app.running);
  return (
    <div className="menu-scroll -mx-2 max-h-[min(420px,calc(100vh_-_var(--dock-top)_-_72px))] overflow-y-auto px-2">
      <h2 className="mb-1.5 flex items-center justify-between text-[13px] font-semibold">
        Open now
        <span className="text-ink-muted font-normal">{running.length}</span>
      </h2>
      {running.length > 0 ? (
        <TrayGrid apps={running} />
      ) : (
        <div className="text-ink-muted py-2">Nothing runs in the background</div>
      )}
      {others.length > 0 && (
        <button
          type="button"
          aria-expanded={all}
          className="text-ink-muted hover:text-ink border-line mt-2 flex h-9 w-full items-center justify-between border-t pt-1 transition-colors duration-100"
          onClick={() => setAll(!all)}
        >
          Not open
          <span>{all ? "Hide" : `Show ${others.length}`}</span>
        </button>
      )}
      {all && <TrayGrid apps={others} />}
    </div>
  );
}

function TrayGrid({ apps }: { apps: TrayApp[] }) {
  const { onClick, onContextMenu } = useTrayClicks();
  return (
    <ul className="-mx-1 grid grid-cols-4 gap-1">
      {apps.map((app) => (
        <li key={app.id} className="min-w-0">
          <button
            type="button"
            title={app.tip || app.name}
            aria-label={`${app.name}, ${app.running ? "open" : "not open"}`}
            className="flex w-full flex-col items-center gap-1 rounded-lg px-1 pt-2 pb-1.5 transition duration-100 hover:bg-tint/8 active:scale-95"
            onClick={(event) => onClick(app, event)}
            onContextMenu={() => onContextMenu(app)}
          >
            <span className={app.running ? "" : "opacity-45 grayscale"}>
              <AppImage id={app.icon} size={24} />
            </span>
            <span className={`w-full truncate text-center text-[11px] ${app.running ? "" : "text-ink-muted"}`}>
              {app.name}
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}
