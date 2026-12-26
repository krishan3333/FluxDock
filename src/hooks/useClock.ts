import { useEffect, useState } from "react";
import { useIslandStore } from "../stores/islandStore";
import { useSystemStore } from "../stores/systemStore";

/** The current time, renewed as each minute begins while it can be seen. */
export function useClock(): Date {
  const visible = useIslandStore((state) => state.visible);
  const region = useSystemStore((state) => state.region);
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    if (!visible) return;
    let timeout: ReturnType<typeof setTimeout>;
    const tick = () => {
      setNow(new Date());
      timeout = setTimeout(tick, 60_020 - (Date.now() % 60_000));
    };
    tick();
    return () => clearTimeout(timeout);
    // A new region object also means that the clock itself was changed.
  }, [visible, region]);
  return now;
}
