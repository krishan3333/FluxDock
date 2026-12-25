import type { Transition } from "motion/react";

/** The dock's signature spring: quick, with a barely visible overshoot. */
export const SPRING = { stiffness: 350, damping: 28, mass: 0.8 } as const;

export const spring: Transition = { type: "spring", ...SPRING };
export const fade: Transition = { duration: 0.14, ease: "easeOut" };
export const instant: Transition = { duration: 0 };
