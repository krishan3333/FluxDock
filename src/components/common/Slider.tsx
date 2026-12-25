import { motion } from "motion/react";
import { type PointerEvent, useRef, useState } from "react";
import { instant, spring } from "../../animations/springs";

interface SliderProps {
  label: string;
  /** From 0 to 100. */
  value: number;
  dimmed?: boolean;
  onChange: (value: number) => void;
}

export function Slider({ label, value, dimmed = false, onChange }: SliderProps) {
  const track = useRef<HTMLDivElement>(null);
  const [dragging, setDragging] = useState(false);

  const follow = (event: PointerEvent) => {
    const box = track.current!.getBoundingClientRect();
    onChange(((event.clientX - box.left) / box.width) * 100);
  };

  return (
    <div
      role="slider"
      tabIndex={0}
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={value}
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
        if (event.key === "ArrowRight" || event.key === "ArrowUp") onChange(value + 2);
        if (event.key === "ArrowLeft" || event.key === "ArrowDown") onChange(value - 2);
      }}
    >
      <div
        ref={track}
        className={`h-1.5 w-full overflow-hidden rounded-full bg-white/14 transition-transform duration-150 group-hover/slider:scale-y-150 ${dragging ? "scale-y-150" : ""}`}
      >
        <motion.div
          className={`h-full origin-left transition-colors duration-150 ${dimmed ? "bg-ink-muted" : "from-accent-2 to-accent bg-linear-to-r"}`}
          initial={false}
          animate={{ scaleX: value / 100 }}
          transition={dragging ? instant : spring}
        />
      </div>
    </div>
  );
}
