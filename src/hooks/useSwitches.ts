import { useCallback, useRef, useState } from "react";
import { usePoll } from "./usePoll";

/** Windows' own switches change them too, so an open page looks now and then. */
const INTERVAL = 2500;

interface Options<T, K extends string> {
  read: () => Promise<T>;
  write: (name: K, on: boolean) => Promise<void>;
  /** What was last known, so that a page opens without empty switches. */
  memory: { last: T | null };
}

/**
 * Switches that belong to Windows. A change shows at once, stays while Windows
 * is at it, and goes back if it does not happen.
 */
export function useSwitches<K extends string, T extends Record<K, boolean | null>>(options: Options<T, K>) {
  const { read, write, memory } = options;
  const [known, setKnown] = useState(memory.last);
  const [wanted, setWanted] = useState<Partial<Record<K, boolean>>>({});
  const [problem, setProblem] = useState<string | null>(null);
  const asked = useRef(0);
  const busy = useRef(new Set<K>());

  const latest = useRef(Promise.resolve());

  /** Done once there is an answer that was asked for now or later. */
  const look = useCallback(() => {
    const turn = ++asked.current;
    const answer = async () => {
      try {
        const next = await read();
        if (turn === asked.current) {
          memory.last = next;
          setKnown(next);
        }
      } catch (error) {
        console.warn("No answer about the switches", error);
      }
      // A later answer counts.
      if (turn !== asked.current) await latest.current;
    };
    return (latest.current = answer());
  }, [read, memory]);
  usePoll(look, INTERVAL);

  const change = async (name: K, on: boolean) => {
    if (busy.current.has(name)) return;
    busy.current.add(name);
    setProblem(null);
    setWanted((wanted) => ({ ...wanted, [name]: on }));
    try {
      await write(name, on);
    } catch (error) {
      setProblem(String(error));
    }
    await look();
    busy.current.delete(name);
    setWanted(({ [name]: _, ...others }) => others as Partial<Record<K, boolean>>);
  };

  return { values: known && { ...known, ...wanted }, problem, change, look };
}
