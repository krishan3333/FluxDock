import { useReducedMotion } from "motion/react";
import { useEffect, useRef } from "react";
import { on } from "../../services/dock";
import { startMeter } from "../../services/island";
import { useIslandStore } from "../../stores/islandStore";

const BARS = 5;
const CENTRE = (BARS - 1) / 2;
const REST = 0.16;

/**
 * Shows the loudness Windows reports for the sound being played. The newest
 * reading is in the centre and older ones travel outwards.
 */
export function Visualizer({ playing }: { playing: boolean }) {
  const row = useRef<HTMLDivElement>(null);
  const reducedMotion = useReducedMotion();
  const visible = useIslandStore((state) => state.visible);
  const active = playing && visible && !reducedMotion;

  useEffect(() => {
    if (!active) return;
    const levels = new Array<number>(CENTRE + 1).fill(0);
    // Written straight to the elements, and without CSS transitions: those
    // would redraw the dock at the monitor's full refresh rate.
    const draw = () => {
      const bars = row.current?.children ?? [];
      for (let i = 0; i < bars.length; i++) {
        const level = levels[Math.abs(i - CENTRE)]!;
        (bars[i] as HTMLElement).style.transform = `scaleY(${REST + (1 - REST) * level ** 0.7})`;
      }
    };
    const stopMeter = startMeter();
    const listening = on("island:level", (level) => {
      levels.unshift(level);
      levels.pop();
      draw();
    });
    return () => {
      stopMeter();
      void listening.then((unlisten) => unlisten());
      levels.fill(0);
      draw();
    };
  }, [active]);

  return (
    <div ref={row} aria-hidden className="flex h-5 items-center gap-[3px]">
      {Array.from({ length: BARS }, (_, index) => (
        <span
          key={index}
          className="bg-accent h-full w-[3px] rounded-full"
          style={{ transform: `scaleY(${REST})` }}
        />
      ))}
    </div>
  );
}
