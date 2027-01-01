import { useCallback, useEffect, useRef, useState } from "react";
import { screenTime } from "../../../services/screenTime";
import { useIslandStore } from "../../../stores/islandStore";
import type { ScreenTime } from "../../../types/ipc";
import { compared, type Period, spanOf } from "../../../utils/screenTime";

const REFRESH = 20_000;

/** Today by the clock of this computer, until the native side says so. */
export function localToday(): number {
  const now = new Date();
  return Date.UTC(now.getFullYear(), now.getMonth(), now.getDate()) / 86_400_000;
}

interface Shown {
  /** What was asked about, which may not be what is asked about by now. */
  period: Period;
  data: ScreenTime;
}

/** Reads what was counted, and reads it again now and then while it is counted. */
export function useScreenTime(counting: boolean) {
  const [period, setPeriod] = useState<Period>(() => ({ scale: "day", at: localToday() }));
  const [shown, setShown] = useState<Shown | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const visible = useIslandStore((state) => state.visible);
  const latest = useRef(0);

  const load = useCallback(async () => {
    const current = ++latest.current;
    const today = localToday();
    const spans = compared(period, today);
    try {
      const data = await screenTime.read(spanOf(period), spans ? [spans.these, spans.before] : []);
      if (current !== latest.current) return;
      setShown({ period, data });
      setProblem(null);
      // Midnight has passed while today was looked at.
      if (data.today !== today && period.at === today) setPeriod({ ...period, at: data.today });
    } catch (error) {
      console.error("Could not read the screen time", error);
      if (current === latest.current) setProblem(String(error));
    }
  }, [period]);

  useEffect(() => {
    if (!visible) return;
    void load();
    const timer = counting ? setInterval(() => void load(), REFRESH) : undefined;
    return () => clearInterval(timer);
  }, [load, visible, counting]);

  useEffect(() => () => void latest.current++, []);

  return { period, setPeriod, shown, problem, setProblem, load };
}
