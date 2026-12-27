import { useCallback, useRef } from "react";

/** At most one request per id is on its way; the last value always arrives. */
export function useLevelSender(send: (id: string, level: number) => Promise<void>) {
  const waiting = useRef(new Map<string, number>());
  const busy = useRef(new Set<string>());
  return useCallback(
    async (id: string, level: number) => {
      waiting.current.set(id, level);
      if (busy.current.has(id)) return;
      busy.current.add(id);
      try {
        for (let next = waiting.current.get(id); next !== undefined; next = waiting.current.get(id)) {
          waiting.current.delete(id);
          await send(id, next);
        }
      } finally {
        busy.current.delete(id);
      }
    },
    [send],
  );
}
