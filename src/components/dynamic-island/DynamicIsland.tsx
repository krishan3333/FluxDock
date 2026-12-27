import { AnimatePresence, motion } from "motion/react";
import { useRef } from "react";
import { useMotionTokens } from "../../hooks/useShape";
import { useDockStore } from "../../stores/dockStore";
import { holdGlances, useIslandStore } from "../../stores/islandStore";
import { describeUse, type IslandMode } from "../../utils/island";
import { Capsule } from "../common/Capsule";
import { Compact } from "./Compact";
import { Expanded } from "./Expanded";

/** Scrolling distance that counts as one step, about half a wheel notch. */
const WHEEL_STEP = 50;

interface DynamicIslandProps {
  mode: IslandMode;
  width: number;
  height: number;
}

export function DynamicIsland({ mode, width, height }: DynamicIslandProps) {
  const scrolled = useRef(0);
  const { spring, fade } = useMotionTokens();

  const onWheel = (deltaY: number) => {
    scrolled.current += deltaY;
    const steps = Math.trunc(scrolled.current / WHEEL_STEP);
    if (steps === 0) return;
    scrolled.current -= steps * WHEEL_STEP;
    const { volume, setVolume } = useIslandStore.getState();
    if (volume) setVolume(volume.level - steps);
  };

  return (
    <Capsule
      label="Dynamic Island"
      background="islandBackground"
      expanded={mode === "expanded"}
      width={width}
      height={height}
    >
      <div
        data-island={mode}
        className="group/island absolute inset-0 overflow-hidden rounded-(--capsule-radius)"
        onPointerEnter={() => holdGlances(true)}
        onPointerLeave={() => holdGlances(false)}
        onWheel={(event) => onWheel(event.deltaY)}
      >
        {/* Each view keeps its own size, so nothing reflows while the capsule
            changes shape around it. */}
        <AnimatePresence initial={false}>
          <motion.div
            key={mode}
            className="absolute bottom-0 left-1/2"
            style={{ width, height, x: "-50%", originY: 1 }}
            initial={{ opacity: 0, scale: 0.9 }}
            animate={{ opacity: 1, scale: 1, transition: { ...spring, opacity: { duration: 0.2, delay: 0.05 } } }}
            exit={{ opacity: 0, scale: 0.94, pointerEvents: "none", transition: fade }}
          >
            {mode === "expanded" ? <Expanded /> : <Compact mode={mode} />}
          </motion.div>
        </AnimatePresence>
        {mode !== "expanded" && mode !== "inUse" && <InUseLight />}
      </div>
    </Capsule>
  );
}

/** Stays for as long as something listens or watches, whatever else is shown. */
function InUseLight() {
  const shown = useDockStore((state) => state.preferences.island.inUse);
  const inUse = useIslandStore((state) => state.inUse);
  const text = describeUse(inUse);
  if (!shown || !text) return null;
  return (
    <span
      role="img"
      aria-label={text}
      className={`pointer-events-none absolute top-1.5 left-1/2 size-1.5 -translate-x-1/2 rounded-full ${
        inUse.camera.length ? "bg-running" : "bg-warning"
      }`}
    />
  );
}
