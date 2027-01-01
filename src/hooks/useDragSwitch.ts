import { useEffect } from "react";
import { dock, on } from "../services/dock";
import { useDockStore } from "../stores/dockStore";
import { aimAt, land, landingAt } from "../stores/dropStore";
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
 * file can be dropped there. Dropped on the icon, it opens with that application;
 * on the Recycle Bin it is deleted, and anywhere else it goes to the shelf.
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
    const under = (x: number, y: number) => {
      const scale = window.devicePixelRatio;
      return document.elementFromPoint(x / scale, y / scale);
    };
    const leave = () => {
      aim(null);
      aimAt(null);
      keep(false);
    };
    const stops = [
      on("dock:files-over", ({ x, y }) => {
        const element = under(x, y);
        aim(element?.closest<HTMLElement>("[data-app], [data-window]") ?? null);
        aimAt(landingAt(element));
        keep(!!current || !!element?.closest("[data-previews]"));
      }),
      on("dock:files-dropped", ({ ticket, x, y }) => void land(ticket, landingAt(under(x, y)))),
      on("dock:files-left", leave),
    ];
    return () => {
      clearTimeout(timer);
      for (const stop of stops) void stop.then((unlisten) => unlisten());
    };
  }, []);
}
