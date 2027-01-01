import { useEffect, useRef } from "react";

/** Looks now and then until the component is gone, one look at a time. */
export function usePoll(look: () => Promise<void>, interval: number) {
  const latest = useRef(look);
  latest.current = look;
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout>;
    let stopped = false;
    const next = async () => {
      await latest.current();
      if (!stopped) timer = setTimeout(next, interval);
    };
    void next();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [interval]);
}
