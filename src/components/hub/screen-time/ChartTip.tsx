import type { CSSProperties } from "react";

interface ChartTipProps {
  title: string;
  value: string;
  detail?: string | null;
  /** From 0 at the left end of the chart to 1 at the right. */
  position: number;
  style: CSSProperties;
}

/** What a mark stands for. Screen readers hear the same from the mark itself. */
export function ChartTip({ title, value, detail, position, style }: ChartTipProps) {
  return (
    <div
      aria-hidden
      className="bg-surface ring-line pointer-events-none absolute z-10 rounded-xl px-3 py-2 whitespace-nowrap shadow-lg ring-1"
      // Stays inside the chart at either end.
      style={{ left: `${position * 100}%`, translate: `-${position * 100}%`, ...style }}
    >
      <div className="text-ink-muted text-[11px]">{title}</div>
      <div className="text-[13px] font-semibold tabular-nums">{value}</div>
      {detail && <div className="text-ink-muted text-[11px]">{detail}</div>}
    </div>
  );
}
