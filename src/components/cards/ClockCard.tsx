import { ChevronLeft, ChevronRight } from "lucide-react";
import { type KeyboardEvent, useEffect, useMemo, useRef, useState } from "react";
import { useCalendarEvents } from "../../hooks/useCalendarEvents";
import { useClock } from "../../hooks/useClock";
import { useSystemStore } from "../../stores/systemStore";
import { useTodoStore } from "../../stores/todoStore";
import { firstWeekday, monthDays, sameDay } from "../../utils/calendar";
import { formatTime } from "../../utils/clock";
import { colourOf, dayNumber, eventsByDay } from "../../utils/events";
import { countByDay } from "../../utils/reminders";
import { IconButton } from "../common/IconButton";
import { CardLinks } from "./Card";
import { TodoList } from "./TodoList";

const DAY_STEPS: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 };

export function ClockCard() {
  const now = useClock();
  const region = useSystemStore((state) => state.region);
  /** Months away from the current one. */
  const [offset, setOffset] = useState(0);
  /** The day whose to-dos are listed; `null` lists them all. */
  const [chosen, setChosen] = useState<Date | null>(null);
  const grid = useRef<HTMLDivElement>(null);
  /** The arrow keys chose the day, so it gets the keyboard once it is drawn. */
  const follow = useRef(false);
  const items = useTodoStore((state) => state.items);
  const counts = useMemo(() => countByDay(items), [items]);
  const month = new Date(now.getFullYear(), now.getMonth() + offset, 1);
  const first = useMemo(() => firstWeekday(region?.locale), [region]);
  const days = monthDays(month.getFullYear(), month.getMonth(), first);
  const events = useCalendarEvents();
  const listed = dayNumber(chosen ?? now);
  const [from, to] = [dayNumber(days[0]!), dayNumber(days.at(-1)!)];
  const eventDays = useMemo(
    () => eventsByDay(events, Math.min(from, listed), Math.max(to, listed)),
    [events, from, to, listed],
  );
  const format = (date: Date, options: Intl.DateTimeFormatOptions) =>
    date.toLocaleDateString(region?.locale, options);

  // One day at a time can be reached with Tab, the others with the arrow keys.
  const reachable =
    days.find((day) => chosen && sameDay(day, chosen)) ??
    days.find((day) => sameDay(day, now) && day.getMonth() === month.getMonth()) ??
    month;

  const onKeyDown = (event: KeyboardEvent) => {
    const step = DAY_STEPS[event.key];
    if (!step) return;
    event.preventDefault();
    const day = new Date(reachable.getFullYear(), reachable.getMonth(), reachable.getDate() + step);
    follow.current = true;
    setChosen(day);
    setOffset((day.getFullYear() - now.getFullYear()) * 12 + day.getMonth() - now.getMonth());
  };

  useEffect(() => {
    if (follow.current) grid.current?.querySelector<HTMLElement>("[tabindex='0']")?.focus();
    follow.current = false;
  }, [chosen]);

  return (
    <div className="flex gap-4">
      <div className="w-72 shrink-0">
        <div className="text-[30px] leading-9 font-semibold tabular-nums">{formatTime(now, region)}</div>
        <div className="text-ink-muted">{format(now, { dateStyle: "full" })}</div>
        <div className="mt-3 flex items-center">
          <button
            type="button"
            title="Back to today"
            className="hover:text-accent -ml-1 flex-1 rounded-md px-1 text-left text-[13px] font-semibold"
            onClick={() => {
              setOffset(0);
              setChosen(null);
            }}
          >
            {format(month, { month: "long", year: "numeric" })}
          </button>
          <IconButton icon={ChevronLeft} label="Previous month" onClick={() => setOffset(offset - 1)} />
          <IconButton icon={ChevronRight} label="Next month" onClick={() => setOffset(offset + 1)} />
        </div>
        <div
          ref={grid}
          role="grid"
          onKeyDown={onKeyDown}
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
            const selected = chosen !== null && sameDay(day, chosen);
            const count = counts.get(day.toDateString()) ?? 0;
            const dayEvents = eventDays.get(dayNumber(day)) ?? [];
            // One for each calendar, as far as there is room beside the to-dos.
            const colours = [...new Set(dayEvents.map(({ colour }) => colour))].slice(0, count > 0 ? 2 : 3);
            return (
              <div key={day.toDateString()} role="gridcell" className="grid h-8 place-items-center">
                <button
                  type="button"
                  tabIndex={sameDay(day, reachable) ? 0 : -1}
                  aria-current={today ? "date" : undefined}
                  aria-pressed={selected}
                  aria-label={[
                    format(day, { day: "numeric", month: "long" }),
                    count > 0 && `${count} to do`,
                    dayEvents.length > 0 && (dayEvents.length === 1 ? "1 event" : `${dayEvents.length} events`),
                  ].filter(Boolean).join(", ")}
                  className={`relative grid size-7 place-items-center rounded-full transition-colors duration-100 ${
                    today ? "bg-accent text-on-accent font-semibold" : "hover:bg-tint/10"
                  } ${selected ? "ring-accent ring-2 ring-offset-2 ring-offset-surface" : ""} ${
                    day.getMonth() === month.getMonth() ? "" : "text-ink-muted opacity-50"
                  }`}
                  onClick={() => setChosen(selected ? null : day)}
                >
                  {day.getDate()}
                  {(count > 0 || colours.length > 0) && (
                    <span className="absolute bottom-0.5 flex gap-[3px]">
                      {count > 0 && <span className={`size-1 rounded-full ${today ? "bg-on-accent" : "bg-accent"}`} />}
                      {colours.map((colour) => (
                        <span
                          key={colour}
                          className={`size-1 rounded-full ${today ? "bg-on-accent" : ""}`}
                          style={today ? undefined : { background: colourOf(colour) }}
                        />
                      ))}
                    </span>
                  )}
                </button>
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
      </div>
      <TodoList now={now} day={chosen} events={eventDays.get(listed) ?? []} onShowAll={() => setChosen(null)} />
    </div>
  );
}
