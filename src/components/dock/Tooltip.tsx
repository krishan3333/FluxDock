import { motion } from "motion/react";
import { fade } from "../../animations/springs";

export function Tooltip({ text, x }: { text: string; x: number }) {
  return (
    <motion.div
      role="tooltip"
      className="pointer-events-none absolute bottom-full left-0 mb-3"
      initial={{ opacity: 0, x, y: 4 }}
      animate={{ opacity: 1, x, y: 0 }}
      exit={{ opacity: 0, transition: fade }}
    >
      <div className="border-line bg-surface max-w-60 -translate-x-1/2 truncate rounded-full border px-3 py-1 text-xs">
        {text}
      </div>
    </motion.div>
  );
}
