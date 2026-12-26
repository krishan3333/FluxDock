import { useEffect } from "react";
import { dock, on } from "../services/dock";
import { useDockStore } from "../stores/dockStore";
import { dismissPreview, keepPreview, leavePreview, showPreview } from "../stores/previewStore";

/** Long enough to cross the dock without bringing everything forward. */
const DELAY = 500;

function bringForward(handle: number) {
  dismissPreview();
  dock.focusWindow(handle).catch((error: unknown) => {
    console.error("Could not switch to the window", error);
  });
}

function open(target: HTMLElement) {
  if (target.dataset.window) return bringForward(Number(target.dataset.window));
  const app = useDockStore.getState().apps.find(({ id }) => id === target.dataset.app);
  if (!app || app.windows.length === 0) return;
  if (app.windows.length === 1) return bringForward(app.windows[0]!.handle);
  const box = target.getBoundingClientRect();
  showPreview(app.id, box.left + box.width / 2);
}

/**
 * Holding a file over an icon or a preview brings that window forward, so that the
 * file can be dropped there. The dock itself takes nothing.
 */
export function useDragSwitch() {
  useEffect(() => {
    let current: HTMLElement | null = null;
    let timer: ReturnType<typeof setTimeout> | undefined;
    // These events never pause, and asking again would postpone the closing.
    let kept = false;

    const aim = (target: HTMLElement | null) => {
      if (target === current) return;
      current = target;
      clearTimeout(timer);
      if (target) timer = setTimeout(open, DELAY, target);
    };
    const keep = (keeping: boolean) => {
      if (keeping === kept) return;
      kept = keeping;
      if (keeping) keepPreview();
      else leavePreview();
    };
    const leave = () => {
      aim(null);
      keep(false);
    };
    const stops = [
      on("tauri://drag-over", ({ position }) => {
        const scale = window.devicePixelRatio;
        const under = document.elementFromPoint(position.x / scale, position.y / scale);
        aim(under?.closest<HTMLElement>("[data-app], [data-window]") ?? null);
        keep(!!current || !!under?.closest("[data-previews]"));
      }),
      on("tauri://drag-leave", leave),
      on("tauri://drag-drop", leave),
    ];
    return () => {
      clearTimeout(timer);
      for (const stop of stops) void stop.then((unlisten) => unlisten());
    };
  }, []);
}
