import { useSystemStore } from "../../stores/systemStore";
import type { CalendarEvent } from "../../types/ipc";
import { colourOf, describeTime, isOver } from "../../utils/events";

interface EventListProps {
  events: readonly CalendarEvent[];
  /** The day they are shown for, in days since 1970. */
  day: number;
  now: Date;
}

/** What the calendars say about a day. */
export function EventList({ events, day, now }: EventListProps) {
  const region = useSystemStore((state) => state.region);
  return (
    <ul aria-label="Events" className="mb-1.5 flex flex-col gap-1">
      {events.map((event, index) => {
        const time = describeTime(event, day, region);
        return (
          <li
            key={index}
            title={`${event.title}\n${time} · ${event.calendar}`}
            className={`relative overflow-hidden rounded-lg bg-tint/6 py-1.5 pr-2 pl-3.5 ${
              isOver(event, now) ? "opacity-55" : ""
            }`}
          >
            <span className="absolute inset-y-1.5 left-1.5 w-[3px] rounded-full" style={{ background: colourOf(event.colour) }} />
            <span className="line-clamp-2 leading-4 break-words">{event.title}</span>
            <span className="text-ink-muted block truncate text-[11px] tabular-nums">
              {time} · {event.calendar}
            </span>
          </li>
        );
      })}
    </ul>
  );
}
