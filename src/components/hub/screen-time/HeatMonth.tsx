import { useMarks } from "../../../hooks/useMarks";
import type { ScreenTime } from "../../../types/ipc";
import { dateOf, dayName, heat, timeText, weekdayName } from "../../../utils/screenTime";
import { ChartTip } from "./ChartTip";

/** One colour, stronger for longer days. */
const SHADES = ["bg-tint/6", "bg-accent/22", "bg-accent/42", "bg-accent/78 text-on-accent", "bg-accent text-on-accent"];

interface HeatMonthProps {
  label: string;
  /** The days of the month, both included. */
  from: number;
  to: number;
  today: number;
  days: ScreenTime["days"];
  /** From 0 for Sunday. */
  firstWeekday: number;
  locale: string | undefined;
  onOpen: (day: number) => void;
}

export function HeatMonth({ label, from, to, today, days, firstWeekday, locale, onOpen }: HeatMonthProps) {
  const times = new Map(days.map((day) => [day.day, day]));
  const most = Math.max(0, ...days.map(({ time }) => time));
  const before = (dateOf(from).getUTCDay() - firstWeekday + 7) % 7;
  const all = Array.from({ length: to - from + 1 }, (_, index) => from + index);
  const { active, chart, mark } = useMarks(all.length, Math.min(today, to) - from, 7);
  const shown = active === null ? undefined : all[active];
  const place = active === null ? 0 : active + before;
  return (
    <div>
      <div aria-hidden className="text-ink-muted mb-1 grid grid-cols-7 gap-1 text-center text-[10px]">
        {all.slice(0, 7).map((_, index) => {
          const day = from - before + index;
          return <span key={index}>{weekdayName(day, locale)}</span>;
        })}
      </div>
      <div role="group" aria-label={label} className="relative grid grid-cols-7 gap-1" {...chart}>
        {all.map((day, index) => {
          const time = times.get(day)?.time ?? 0;
          const future = day > today;
          return (
            <button
              key={day}
              type="button"
              disabled={future}
              aria-label={`${dayName(day, locale)}, ${timeText(time)}`}
              aria-current={day === today ? "date" : undefined}
              style={index === 0 ? { gridColumnStart: before + 1 } : undefined}
              className={`h-[26px] rounded-lg text-[11px] tabular-nums transition duration-150 enabled:hover:brightness-110 ${
                future ? "text-ink-muted opacity-45" : SHADES[heat(time, most)]
              } ${day === today ? "ring-ink font-semibold ring-[1.5px]" : ""}`}
              onClick={() => onOpen(day)}
              {...mark(index)}
            >
              {dateOf(day).getUTCDate()}
            </button>
          );
        })}
        {shown !== undefined && shown <= today && (
          <ChartTip
            title={dayName(shown, locale)}
            value={timeText(times.get(shown)?.time ?? 0)}
            detail={times.get(shown)?.app && `Mostly ${times.get(shown)!.app}`}
            position={((place % 7) + 0.5) / 7}
            style={{ bottom: `calc(100% - ${Math.floor(place / 7) * 30}px + 6px)` }}
          />
        )}
      </div>
      <div aria-hidden className="text-ink-muted mt-2 flex items-center justify-end gap-1 text-[10px]">
        <span className="pr-1">Less</span>
        {SHADES.map((shade) => (
          <span key={shade} className={`size-2.5 rounded-[3px] ${shade}`} />
        ))}
        <span className="pl-1">More</span>
      </div>
    </div>
  );
}
