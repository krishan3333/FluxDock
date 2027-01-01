import { useLayoutEffect, useRef, useState } from "react";
import { motion } from "motion/react";
import { useMotionTokens } from "../../hooks/useShape";

const EDGE = 8;

export function Tooltip({ text, x }: { text: string; x: number }) {
  const { fade } = useMotionTokens();
  const element = useRef<HTMLDivElement>(null);
  /** Keeps it on the screen above parts at the edge. */
  const [shift, setShift] = useState(0);
  useLayoutEffect(() => {
    const parent = element.current?.offsetParent;
    if (!parent || !element.current) return;
    const center = parent.getBoundingClientRect().left + x;
    const half = element.current.offsetWidth / 2;
    setShift(Math.max(EDGE + half - center, Math.min(0, window.innerWidth - EDGE - half - center)));
  }, [text, x]);
  return (
    <motion.div
      ref={element}
      role="tooltip"
      className="pointer-events-none absolute bottom-full left-0 mb-3 w-max"
      initial={{ opacity: 0, x, y: 4 }}
      animate={{ opacity: 1, x, y: 0 }}
      exit={{ opacity: 0, transition: fade }}
    >
      <div
        className="border-line bg-surface max-w-80 truncate rounded-full border px-3 py-1 text-xs"
        style={{ transform: `translateX(calc(-50% + ${shift}px))` }}
      >
        {text}
      </div>
    </motion.div>
  );
}
