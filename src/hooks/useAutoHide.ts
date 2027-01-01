import { useEffect, useState } from "react";
import { on } from "../services/dock";
import { setAutoHide } from "../services/regions";
import { useDockStore } from "../stores/dockStore";
import { useIslandStore } from "../stores/islandStore";
import { useLauncherStore } from "../stores/launcherStore";
import { usePreviewStore } from "../stores/previewStore";
import { useShelfStore } from "../stores/shelfStore";
import { ringingTodo, useTodoStore } from "../stores/todoStore";

/** Long enough to come back after overshooting the dock. */
const HIDE_DELAY = 600;

/** Whether an auto-hiding dock is out of sight. Also kept in the dock store. */
export function useAutoHide(): boolean {
  const enabled = useDockStore((state) => state.preferences.autoHide);
  const menuOpen = useDockStore((state) => state.menu !== null || state.editing);
  const launcherOpen = useLauncherStore((state) => state.open || state.dockFocused);
  const previewOpen = usePreviewStore((state) => state.preview !== null);
  const attention = useDockStore((state) => state.apps.some((app) => app.attention));
  const reminding = useTodoStore((state) => ringingTodo(state) !== undefined);
  const expanded = useIslandStore((state) => state.expanded);
  const noticed = useIslandStore((state) => state.glances.includes("notifications") || state.glances.includes("event"));
  const receiving = useShelfStore((state) => state.receiving);
  const tucked = useDockStore((state) => state.tucked);
  const [near, setNear] = useState(false);

  useEffect(() => {
    const stop = on("dock:near", setNear);
    return () => void stop.then((unlisten) => unlisten());
  }, []);

  const wanted =
    !enabled ||
    near ||
    menuOpen ||
    launcherOpen ||
    previewOpen ||
    expanded ||
    attention ||
    noticed ||
    reminding ||
    receiving;
  useEffect(() => {
    const set = (tucked: boolean) => useDockStore.setState({ tucked });
    if (wanted) return set(false);
    const timer = setTimeout(set, HIDE_DELAY, true);
    return () => clearTimeout(timer);
  }, [wanted]);

  useEffect(() => setAutoHide(!enabled ? "off" : tucked ? "tucked" : "out"), [enabled, tucked]);
  return tucked;
}

/** Whether anyone can see the dock, for work that is only worth doing then. */
export function useOnScreen(): boolean {
  const visible = useIslandStore((state) => state.visible);
  const tucked = useDockStore((state) => state.tucked);
  return visible && !tucked;
}
