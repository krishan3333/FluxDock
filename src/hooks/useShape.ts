import { useMemo } from "react";
import { type MotionTokens, motionTokens } from "../animations/springs";
import { useDockStore } from "../stores/dockStore";
import { type Shape, shapeOf } from "../utils/shape";
import { useShallow } from "zustand/react/shallow";

/** The dock's current proportions. */
export function useShape(): Shape {
  return useDockStore(useShallow((state) => shapeOf(state.preferences)));
}

/** Springs and fades at the speed and bounce the user chose. */
export function useMotionTokens(): MotionTokens {
  const speed = useDockStore((state) => state.preferences.animationSpeed);
  const springiness = useDockStore((state) => state.preferences.springiness);
  return useMemo(() => motionTokens(speed, springiness), [speed, springiness]);
}
