import { type ReactNode, useEffect } from "react";
import { useDockStore } from "../../stores/dockStore";
import { useLauncherStore } from "../../stores/launcherStore";
import { Guard } from "../common/Guard";

const FIRST_MS = 300;
const LONGEST_MS = 30_000;
/** After this long without trouble, the next failure counts as the first. */
const CALM_MS = 60_000;

let wait = FIRST_MS;
let failedAt = -Infinity;

/** The taskbar is hidden, so the dock has to come back by itself whatever happens. */
export function Recovery({ children }: { children: ReactNode }) {
  return (
    <Guard
      fallback={(retry) => <Waiting retry={retry} />}
      onError={() => {
        const now = performance.now();
        wait = now - failedAt > CALM_MS ? FIRST_MS : Math.min(wait * 2, LONGEST_MS);
        failedAt = now;
        // Most likely it was something that had just been opened.
        useLauncherStore.setState({ open: false, view: "search" });
        useDockStore.getState().closeMenu();
        useDockStore.getState().setEditing(false);
      }}
    >
      {children}
    </Guard>
  );
}

function Waiting({ retry }: { retry: () => void }) {
  useEffect(() => {
    const timer = setTimeout(retry, wait);
    return () => clearTimeout(timer);
  }, [retry]);
  return null;
}
