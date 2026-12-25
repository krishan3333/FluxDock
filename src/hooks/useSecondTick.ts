import { useEffect, useReducer } from "react";
import { useIslandStore } from "../stores/islandStore";

/**
 * Re-renders once a second while something is running and the dock is on
 * screen. `anchor` is any moment, in `performance.now()` time, at which the
 * displayed clock changes, so digits turn over exactly when they should.
 */
export function useSecondTick(running: boolean, anchor: number) {
  const visible = useIslandStore((state) => state.visible);
  const [, tick] = useReducer((count: number) => count + 1, 0);
  useEffect(() => {
    if (!running || !visible) return;
    tick();
    let timeout: ReturnType<typeof setTimeout>;
    const schedule = () => {
      const past = (((performance.now() - anchor) % 1000) + 1000) % 1000;
      timeout = setTimeout(() => {
        tick();
        schedule();
      }, 1005 - past);
    };
    schedule();
    return () => clearTimeout(timeout);
  }, [running, visible, anchor]);
}
