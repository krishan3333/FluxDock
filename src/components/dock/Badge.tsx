import { AnimatePresence, motion } from "motion/react";
import { badgeText } from "../../utils/gauges";

/** How many notifications wait for the user. The icon's button says it in words. */
export function Badge({ count }: { count: number }) {
  return (
    <AnimatePresence>
      {count > 0 && (
        <motion.span
          key="badge"
          data-badge
          aria-hidden="true"
          className="bg-accent text-on-accent absolute -top-1.5 -right-1.5 h-4 min-w-4 rounded-full px-1 text-center text-[10px] leading-4 font-semibold tabular-nums shadow-[0_0_0_2px_var(--color-surface)]"
          initial={{ scale: 0 }}
          animate={{ scale: 1 }}
          exit={{ scale: 0 }}
        >
          {badgeText(count)}
        </motion.span>
      )}
    </AnimatePresence>
  );
}
