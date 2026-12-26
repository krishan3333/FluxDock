import { ChevronLeft, ChevronRight } from "lucide-react";
import { useMemo, useState } from "react";
import { useClock } from "../../hooks/useClock";
import { useSystemStore } from "../../stores/systemStore";
import { firstWeekday, monthDays, sameDay } from "../../utils/calendar";
import { formatTime } from "../../utils/clock";
import { IconButton } from "../common/IconButton";
import { CardLinks } from "./Card";

export function ClockCard() {
  const now = useClock();
  const region = useSystemStore((state) => state.region);
  /** Months away from the current one. */
  const [offset, setOffset] = useState(0);
  const month = new Date(now.getFullYear(), now.getMonth() + offset, 1);
  const first = useMemo(() => firstWeekday(region?.locale), [region]);
  const days = monthDays(month.getFullYear(), month.getMonth(), first);
  const format = (date: Date, options: Intl.DateTimeFormatOptions) =>
    date.toLocaleDateString(region?.locale, options);

  return (
    <>
      <div className="text-[30px] leading-9 font-semibold tabular-nums">{formatTime(now, region)}</div>
      <div className="text-ink-muted">{format(now, { dateStyle: "full" })}</div>
      <div className="mt-3 flex items-center">
        <button
          type="button"
          title="Back to today"
          className="hover:text-accent -ml-1 flex-1 rounded-md px-1 text-left text-[13px] font-semibold"
          onClick={() => setOffset(0)}
        >
          {format(month, { month: "long", year: "numeric" })}
        </button>
        <IconButton icon={ChevronLeft} label="Previous month" onClick={() => setOffset(offset - 1)} />
        <IconButton icon={ChevronRight} label="Next month" onClick={() => setOffset(offset + 1)} />
      </div>
      <div
        role="grid"
        aria-label={format(month, { month: "long", year: "numeric" })}
        className="mt-1 grid grid-cols-7 text-center tabular-nums"
        onWheel={(event) => setOffset(offset + Math.sign(event.deltaY))}
      >
        {days.slice(0, 7).map((day) => (
          <div key={day.getDay()} role="columnheader" className="text-ink-muted h-6 text-[11px] leading-6">
            {format(day, { weekday: "short" })}
          </div>
        ))}
        {days.map((day) => {
          const today = sameDay(day, now);
          return (
            <div key={day.toDateString()} role="gridcell" className="grid h-8 place-items-center">
              <span
                aria-current={today ? "date" : undefined}
                className={`grid size-7 place-items-center rounded-full ${
                  today ? "bg-accent text-on-accent font-semibold" : ""
                } ${day.getMonth() === month.getMonth() ? "" : "text-ink-muted opacity-50"}`}
              >
                {day.getDate()}
              </span>
            </div>
          );
        })}
      </div>
      <CardLinks
        links={[
          ["notifications", "Notifications"],
          ["dateTime", "Date and time settings"],
        ]}
      />
    </>
  );
}
