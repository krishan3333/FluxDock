import { type ReactNode, type Ref, useImperativeHandle, useRef } from "react";
import { motion } from "motion/react";
import { useRegion } from "../../hooks/useRegion";
import { CAPSULE_RADIUS, DOCK_HEIGHT } from "../../utils/layout";

interface CapsuleProps {
  width: number;
  height?: number;
  label: string;
  children: ReactNode;
  ref?: Ref<HTMLElement>;
}

/** A floating glass surface whose size follows its content. */
export function Capsule({ width, height = DOCK_HEIGHT, label, children, ref }: CapsuleProps) {
  const element = useRef<HTMLElement>(null);
  useImperativeHandle(ref, () => element.current!, []);
  useRegion(element, { radius: CAPSULE_RADIUS, blur: true });
  return (
    <motion.section
      ref={element}
      aria-label={label}
      className="capsule shrink-0"
      initial={false}
      animate={{ width, height }}
    >
      {children}
    </motion.section>
  );
}
