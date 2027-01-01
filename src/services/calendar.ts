import { invoke } from "@tauri-apps/api/core";
import type { CalendarEvent, CalendarFeeds } from "../types/ipc";

/** Typed wrappers around the commands of the calendars the user follows. */
export const calendar = {
  events: () => invoke<CalendarEvent[] | null>("calendar_events"),
  feeds: () => invoke<CalendarFeeds | null>("calendars"),
  /** Looks at once whether there is a calendar behind the link. */
  add: (link: string) => invoke<CalendarFeeds>("add_calendar", { link }),
  change: (id: number, name: string, colour: number) =>
    invoke<CalendarFeeds>("change_calendar", { id, name, colour }),
  remove: (id: number) => invoke<CalendarFeeds>("remove_calendar", { id }),
};
