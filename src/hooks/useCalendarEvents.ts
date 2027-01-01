import { useEffect, useState } from "react";
import { calendar } from "../services/calendar";
import { on } from "../services/dock";
import type { CalendarEvent } from "../types/ipc";

/** Shown at once the next time, until they have been asked for again. */
let known: CalendarEvent[] = [];

/** The events of the calendars the user follows, for as long as someone looks. */
export function useCalendarEvents(): CalendarEvent[] {
  const [events, setEvents] = useState(known);
  useEffect(() => {
    let gone = false;
    const load = () =>
      calendar.events().then(
        (events) => {
          known = events ?? [];
          if (!gone) setEvents(known);
        },
        (error: unknown) => console.error("Could not load the events", error),
      );
    const stop = on("calendar:changed", () => void load());
    void load();
    return () => {
      gone = true;
      void stop.then((unlisten) => unlisten());
    };
  }, []);
  return events;
}
