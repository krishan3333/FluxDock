import { useEffect } from "react";
import { useDockStore } from "../stores/dockStore";
import { useIslandStore } from "../stores/islandStore";
import { move } from "../utils/layout";
import { leaveDock, openLauncher, useLauncherStore } from "../stores/launcherStore";

const STEPS: Record<string, (index: number, count: number) => number> = {
  ArrowLeft: (index, count) => (index - 1 + count) % count,
  ArrowRight: (index, count) => (index + 1) % count,
  Home: () => 0,
  End: (_, count) => count - 1,
};

/** The dock's own buttons, not those of menus and panels above it. */
const buttons = () => [...document.querySelectorAll<HTMLElement>(".dock-row section.capsule button:not(:disabled)")];

/** Moves the application's icon that has the keyboard, and keeps it there. */
function moveIcon(id: string, by: number) {
  const { apps, reorderApps } = useDockStore.getState();
  const ids = apps.map((app) => app.id);
  const from = ids.indexOf(id);
  const to = from + by;
  if (from < 0 || to < 0 || to >= ids.length) return;
  reorderApps(move(ids, from, to));
  requestAnimationFrame(() =>
    document.querySelector<HTMLElement>(`[data-app="${CSS.escape(id)}"]`)?.focus(),
  );
}

/** Moves between the dock's buttons. Works while the dock has the keyboard. */
export function useDockKeys() {
  const focused = useLauncherStore((state) => state.dockFocused);

  useEffect(() => {
    if (!focused) return;
    const all = buttons();
    (all.find((button) => button.closest('[aria-label$=" applications"]')) ?? all[0])?.focus();

    const onKey = (event: KeyboardEvent) => {
      if (event.defaultPrevented) return;
      const { menu, closeMenu, editing, setEditing } = useDockStore.getState();
      const { expanded, setExpanded } = useIslandStore.getState();
      const step = STEPS[event.key];
      const icon = (document.activeElement as HTMLElement | null)?.dataset.app;
      if (event.key === "Escape") {
        if (menu) closeMenu();
        else if (editing) setEditing(false);
        else if (expanded) setExpanded(false);
        else leaveDock();
      } else if (event.key === "F6") {
        event.preventDefault();
        openLauncher();
      } else if (event.altKey && event.shiftKey && icon && !menu) {
        const by = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
        if (!by) return;
        event.preventDefault();
        moveIcon(icon, by);
      } else if (step && !menu && !expanded && !editing) {
        const current = buttons();
        const index = current.indexOf(document.activeElement as HTMLElement);
        event.preventDefault();
        current[index < 0 ? 0 : step(index, current.length)]?.focus();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [focused]);
}
