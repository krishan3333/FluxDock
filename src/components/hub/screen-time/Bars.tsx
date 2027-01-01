import { useMarks } from "../../../hooks/useMarks";
import { scaleFor, timeText } from "../../../utils/screenTime";
import { ChartTip } from "./ChartTip";

export interface Bar {
  key: number;
  /** Under the bar; empty for most of many. */
  label: string;
  /** Its full name. */
  title: string;
  time: number;
  detail?: string | null;
  /** The present, or what stands out otherwise. */
  current?: boolean;
  /** Still to come. */
  future?: boolean;
}

interface BarsProps {
  label: string;
  bars: Bar[];
  /** The highest line, when it is not to follow the bars. */
  most?: number;
  /** Looks closer at one. */
  onOpen?: (bar: Bar) => void;
}

const HEIGHT = 128;

export function Bars({ label, bars, most, onOpen }: BarsProps) {
  const current = bars.findIndex((bar) => bar.current);
  const { active, chart, mark } = useMarks(bars.length, Math.max(current, 0));
  const lines = scaleFor(most ?? Math.max(...bars.map((bar) => bar.time)));
  const top = lines.at(-1)!;
  const shown = active === null ? undefined : bars[active];
  const Mark = onOpen ? "button" : "div";
  return (
    <div className="flex">
      <div aria-hidden className="text-ink-muted relative w-10 shrink-0 text-[10px] tabular-nums" style={{ height: HEIGHT }}>
        {lines.map((line) => (
          <span key={line} className="absolute left-0 -translate-y-1/2" style={{ top: `${(1 - line / top) * 100}%` }}>
            {timeText(line)}
          </span>
        ))}
      </div>
      <div role="group" aria-label={label} className="relative min-w-0 flex-1" {...chart}>
        <div aria-hidden className="absolute inset-x-0 top-0" style={{ height: HEIGHT }}>
          {[...lines, 0].map((line) => (
            <span
              key={line}
              className={`absolute inset-x-0 h-px ${line === 0 ? "bg-tint/20" : "bg-tint/8"}`}
              style={{ top: `${(1 - line / top) * 100}%` }}
            />
          ))}
        </div>
        <div className="relative flex">
          {bars.map((bar, index) => {
            const text = bar.future ? "still to come" : timeText(bar.time);
            return (
              <Mark
                key={bar.key}
                {...(onOpen ? { type: "button" as const, disabled: bar.future, onClick: () => onOpen(bar) } : { role: "img" })}
                aria-label={[bar.title, text, bar.detail].filter(Boolean).join(", ")}
                className="group flex min-w-0 flex-1 flex-col items-center rounded-md"
                {...mark(index)}
              >
                <span className="flex w-full items-end justify-center px-px" style={{ height: HEIGHT }}>
                  <span
                    className={`from-accent to-accent-2 w-full max-w-7 rounded-t bg-linear-to-b transition-[height,opacity] duration-300 ease-out ${
                      active === null || active === index ? "" : "opacity-45"
                    }`}
                    style={{ height: bar.time > 0 ? `max(2px, ${(bar.time / top) * 100}%)` : 0 }}
                  />
                </span>
                <span
                  className={`h-5 pt-1.5 text-[10px] leading-3.5 whitespace-nowrap tabular-nums ${
                    bar.current ? "text-ink font-semibold" : "text-ink-muted"
                  }`}
                >
                  {bar.label}
                </span>
              </Mark>
            );
          })}
        </div>
        {shown && active !== null && !shown.future && (
          <ChartTip
            title={shown.title}
            value={timeText(shown.time)}
            detail={shown.detail}
            position={(active + 0.5) / bars.length}
            style={{ bottom: 20 + 6 + (shown.time / top) * HEIGHT }}
          />
        )}
      </div>
    </div>
  );
}
