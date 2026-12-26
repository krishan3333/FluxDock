import type { Transition } from "motion/react";

const STIFFNESS = 350;
const MASS = 0.8;

export interface MotionTokens {
  /** For `useSpring`, which takes no `type`. */
  physics: { stiffness: number; damping: number; mass: number };
  spring: Transition;
  fade: Transition;
}

/**
 * The dock's signature spring, tuned by the user. Speed changes only how long
 * it takes, springiness only how far it overshoots. The defaults, 100 and 30,
 * give a stiffness of 350 and a damping of 28: quick, with a barely visible
 * overshoot.
 */
export function motionTokens(speedPercent: number, springiness: number): MotionTokens {
  const speed = speedPercent / 100;
  const stiffness = STIFFNESS * speed ** 2;
  const dampingRatio = 1 - 0.55 * (springiness / 100);
  const damping = 2 * dampingRatio * Math.sqrt(stiffness * MASS);
  const physics = {
    stiffness: Math.round(stiffness),
    damping: Math.round(damping * 10) / 10,
    mass: MASS,
  };
  return {
    physics,
    spring: { type: "spring", ...physics },
    fade: { duration: 0.14 / speed, ease: "easeOut" },
  };
}

export const instant: Transition = { duration: 0 };
