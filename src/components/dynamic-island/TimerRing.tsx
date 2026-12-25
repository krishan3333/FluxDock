interface TimerRingProps {
  size: number;
  /** Share of the time still left, from 0 to 1. */
  left: number;
  paused: boolean;
}

export function TimerRing({ size, left, paused }: TimerRingProps) {
  const stroke = size > 30 ? 3.5 : 3;
  const circle = {
    cx: size / 2,
    cy: size / 2,
    r: (size - stroke) / 2,
    fill: "none",
    strokeWidth: stroke,
    pathLength: 1,
  };
  return (
    <svg width={size} height={size} className="shrink-0 -rotate-90" aria-hidden>
      <circle {...circle} className="stroke-white/14" />
      {left > 0 && (
        <circle
          {...circle}
          className={`transition-colors ${paused ? "stroke-ink-muted" : "stroke-accent"}`}
          strokeLinecap="round"
          strokeDasharray="1 1"
          strokeDashoffset={1 - left}
        />
      )}
    </svg>
  );
}
