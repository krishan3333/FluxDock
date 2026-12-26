import { useCallback, useEffect, useState } from "react";
import { on } from "../services/dock";

const DELAY = 350;

/** Which item the pointer rests on, once it has been there for a moment. */
export function useHoverLabel() {
  const [hovered, setHovered] = useState<string | null>(null);
  const [shown, setShown] = useState<string | null>(null);
  const leave = useCallback(() => setHovered(null), []);

  useEffect(() => {
    const stop = on("dock:pointer-left", leave);
    return () => void stop.then((unlisten) => unlisten());
  }, [leave]);

  useEffect(() => {
    if (!hovered) return setShown(null);
    const timer = setTimeout(() => setShown(hovered), shown ? 0 : DELAY);
    return () => clearTimeout(timer);
  }, [hovered, shown]);

  return { shown, hover: setHovered, leave };
}
