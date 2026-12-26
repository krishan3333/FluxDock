import { HISTORY } from "../../stores/systemStore";

interface SparklineProps {
  values: readonly number[];
  width?: number;
  height?: number;
}

/** Load over the last minute on a fixed scale from 0 to 100 percent. */
export function Sparkline({ values, width = 44, height = 22 }: SparklineProps) {
  const y = (value: number) => (height - 1.5 - (value / 100) * (height - 3)).toFixed(1);
  const x = (index: number) => ((index + HISTORY - values.length) / (HISTORY - 1)) * (width - 2) + 1;
  const line = values.map((value, i) => `${x(i).toFixed(1)},${y(value)}`).join(" ");
  return (
    <svg width={width} height={height} aria-hidden className="shrink-0">
      <line x1={1} x2={width - 1} y1={height - 1} y2={height - 1} className="stroke-tint/15" />
      {values.length > 1 && (
        <>
          <polygon
            points={`${x(0).toFixed(1)},${height - 1} ${line} ${width - 1},${height - 1}`}
            className="fill-accent/18"
          />
          <polyline
            points={line}
            fill="none"
            strokeWidth={1.5}
            strokeLinejoin="round"
            strokeLinecap="round"
            className="stroke-accent"
          />
        </>
      )}
    </svg>
  );
}
