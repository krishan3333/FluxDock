import { motion } from "motion/react";
import { type PointerEvent, useRef, useState } from "react";
import { instant } from "../../animations/springs";
import { useMotionTokens } from "../../hooks/useShape";

interface SliderProps {
  label: string;
  value: number;
  /** From 0 to 100 unless told otherwise. */
  min?: number;
  max?: number;
  step?: number;
  /** For screen readers, when the bare number says too little. */
  valueText?: string;
  dimmed?: boolean;
  /** A wide bar, where there is room for one. */
  thick?: boolean;
  onChange: (value: number) => void;
}

export function Slider(props: SliderProps) {
  const { label, value, min = 0, max = 100, step = 1, valueText, dimmed = false, thick = false, onChange } = props;
  const { spring } = useMotionTokens();
  const track = useRef<HTMLDivElement>(null);
  const [dragging, setDragging] = useState(false);

  const follow = (event: PointerEvent) => {
    const box = track.current!.getBoundingClientRect();
    change(min + ((event.clientX - box.left) / box.width) * (max - min));
  };
  const change = (to: number) => {
    const next = Math.max(min, Math.min(max, min + Math.round((to - min) / step) * step));
    if (next !== value) onChange(next);
  };
  const keyStep = Math.max(step, Math.round((max - min) / 50));

  return (
    <div
      role="slider"
      tabIndex={0}
      aria-label={label}
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuenow={value}
      aria-valuetext={valueText}
      className="group/slider flex h-8 min-w-0 flex-1 items-center rounded-full"
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        setDragging(true);
        follow(event);
      }}
      onPointerMove={(event) => dragging && follow(event)}
      onLostPointerCapture={() => setDragging(false)}
      onKeyDown={(event) => {
        if (event.key === "ArrowRight" || event.key === "ArrowUp") change(value + keyStep);
        if (event.key === "ArrowLeft" || event.key === "ArrowDown") change(value - keyStep);
      }}
    >
      <div
        ref={track}
        className={`w-full overflow-hidden rounded-full bg-tint/14 transition-transform duration-150 ${
          thick
            ? `h-6 group-hover/slider:scale-y-108 ${dragging ? "scale-y-108" : ""}`
            : `h-1.5 group-hover/slider:scale-y-150 ${dragging ? "scale-y-150" : ""}`
        }`}
      >
        <motion.div
          className={`h-full origin-left transition-colors duration-150 ${dimmed ? "bg-ink-muted" : "from-accent-2 to-accent bg-linear-to-r"}`}
          initial={false}
          animate={{ scaleX: (value - min) / (max - min) }}
          transition={dragging ? instant : spring}
        />
      </div>
    </div>
  );
}
