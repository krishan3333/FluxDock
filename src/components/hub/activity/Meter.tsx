import type { LucideIcon } from "lucide-react";
import { useId, useState } from "react";

/** How many readings a graph shows. */
export const READINGS = 40;
export const INTERVAL = 1500;

const HEIGHT = 40;
const WIDTH = 200;

interface MeterProps {
  icon: LucideIcon;
  name: string;
  /** Oldest first; `null` where nothing was read. */
  values: readonly (number | null)[];
  /** What the top of the graph stands for. */
  top: number;
  format: (value: number) => string;
  /** Beside the number, such as a temperature. */
  detail?: string | null;
}

/** One part of the computer: how busy it is, and was during the last minute. */
export function Meter({ icon: Icon, name, values, top, format, detail }: MeterProps) {
  const gradient = useId();
  const [at, setAt] = useState<number | null>(null);
  const first = READINGS - values.length;
  const x = (index: number) => ((index + first) / (READINGS - 1)) * WIDTH;
  const y = (value: number) => HEIGHT - 1.5 - Math.min(1, value / top) * (HEIGHT - 4);
  const points = values.flatMap((value, index) => (value === null ? [] : [[x(index), y(value)] as const]));
  const line = points.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join(" ");

  const index = at === null ? values.length - 1 : at - first;
  const looked = at !== null && index >= 0;
  const value = values[looked ? index : values.length - 1] ?? null;
  const ago = Math.round(((READINGS - 1 - (at ?? 0)) * INTERVAL) / 1000);
  const text = value === null ? "–" : format(value);

  return (
    <div
      role="img"
      aria-label={[name, text, detail].filter(Boolean).join(", ")}
      className="tile overflow-hidden"
      onPointerMove={(event) => {
        const { left, width } = event.currentTarget.getBoundingClientRect();
        setAt(Math.round(Math.max(0, Math.min(1, (event.clientX - left) / width)) * (READINGS - 1)));
      }}
      onPointerLeave={() => setAt(null)}
    >
      <div className="flex items-center gap-2 px-3.5 pt-3">
        <Icon size={15} strokeWidth={1.9} className="text-accent shrink-0" />
        <span className="text-ink-muted truncate text-[11px]">{name}</span>
        <span className="text-ink-muted ml-auto truncate text-[11px] tabular-nums">
          {looked && ago > 0 ? `${ago} s ago` : detail}
        </span>
      </div>
      <div className="px-3.5 text-[20px] leading-7 font-semibold whitespace-nowrap tabular-nums">{text}</div>
      <div className="relative" style={{ height: HEIGHT }}>
        <svg viewBox={`0 0 ${WIDTH} ${HEIGHT}`} preserveAspectRatio="none" className="text-accent block size-full">
          <defs>
            <linearGradient id={gradient} x2="0" y2="1">
              <stop stopColor="currentColor" stopOpacity={0.34} />
              <stop offset={1} stopColor="currentColor" stopOpacity={0.02} />
            </linearGradient>
          </defs>
          {points.length > 1 && (
            <>
              <polygon
                points={`${points[0]![0].toFixed(1)},${HEIGHT} ${line} ${points.at(-1)![0].toFixed(1)},${HEIGHT}`}
                fill={`url(#${gradient})`}
              />
              <polyline
                points={line}
                fill="none"
                stroke="currentColor"
                strokeWidth={1.75}
                strokeLinejoin="round"
                strokeLinecap="round"
                vectorEffect="non-scaling-stroke"
              />
            </>
          )}
        </svg>
        {looked && value !== null && (
          <>
            <span
              className="bg-tint/25 absolute inset-y-0 w-px"
              style={{ left: `${(x(index) / WIDTH) * 100}%` }}
            />
            <span
              className="bg-accent ring-surface absolute size-2 -translate-1/2 rounded-full ring-2"
              style={{ left: `${(x(index) / WIDTH) * 100}%`, top: y(value) }}
            />
          </>
        )}
      </div>
    </div>
  );
}
