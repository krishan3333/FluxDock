import { useIslandStore } from "../stores/islandStore";
import { formatClock, remainingAt } from "../utils/island";
import { useSecondTick } from "./useSecondTick";

export function useCountdown() {
  const timer = useIslandStore((state) => state.timer);
  const timerAt = useIslandStore((state) => state.timerAt);
  useSecondTick(timer.phase === "running", timerAt + timer.remainingMs);
  const remaining = remainingAt(timer, performance.now() - timerAt);
  return {
    phase: timer.phase,
    text: formatClock(Math.ceil(remaining / 1000)),
    left: timer.durationMs > 0 ? remaining / timer.durationMs : 0,
  };
}
