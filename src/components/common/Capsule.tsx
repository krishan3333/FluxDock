import { type ReactNode, type Ref, useImperativeHandle, useRef } from "react";
import { motion } from "motion/react";
import { useRegion } from "../../hooks/useRegion";
import { useShape } from "../../hooks/useShape";
import { useDockStore } from "../../stores/dockStore";
import { type Background, surface } from "../../utils/appearance";

interface CapsuleProps {
  background: Background;
  expanded?: boolean;
  width: number;
  /** Usually that of the dock. */
  height?: number;
  label: string;
  children: ReactNode;
  ref?: Ref<HTMLElement>;
}

/** A floating glass surface whose size follows its content. */
export function Capsule({ background, expanded, width, height, label, children, ref }: CapsuleProps) {
  const shape = useShape();
  const mode = useDockStore(({ preferences }) => surface(preferences, background, expanded));
  const blur = useDockStore((state) => state.nativeBackdrop);
  const element = useRef<HTMLElement>(null);
  useImperativeHandle(ref, () => element.current!, []);
  useRegion(element, { radius: mode === "panel" ? shape.radius : 0, blur: blur && mode === "panel" });
  return (
    <motion.section
      ref={element}
      aria-label={label}
      data-background={background}
      data-surface={mode}
      className="capsule shrink-0"
      initial={false}
      animate={{ width, height: height ?? shape.height }}
    >
      {children}
    </motion.section>
  );
}

/** A single native blur region shared by the entire row. */
export function DockSurface() {
  const element = useRef<HTMLDivElement>(null);
  const { radius } = useShape();
  const blur = useDockStore((state) => state.nativeBackdrop);
  useRegion(element, { radius, blur });
  return <div ref={element} aria-hidden="true" className="capsule dock-surface" />;
}
