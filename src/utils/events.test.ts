import { expect, test } from "vitest";
import type { CalendarEvent } from "../types/ipc";
import { dateOf, dayNumber, describeSoon, describeTime, eventsByDay, isOver } from "./events";

const DAY = 24 * 60;
const today = dayNumber(new Date(2027, 0, 1));
const region = { locale: "en-GB", hour24: true };
const event = (start: number, end: number, allDay = false): CalendarEvent => ({
  title: `${start}`,
  start: today * DAY + start,
  end: today * DAY + end,
  allDay,
  calendar: "Work",
  colour: 0,
});

test("times are those of the user's own clock", () => {
  expect(dateOf(today * DAY + 9 * 60 + 30)).toEqual(new Date(2027, 0, 1, 9, 30));
  // Also in summer, whatever the clocks do.
  expect(dateOf(dayNumber(new Date(2027, 6, 1)) * DAY + 60)).toEqual(new Date(2027, 6, 1, 1));
});

test("an event is on every day it touches, and not on the one it ends with at midnight", () => {
  const long = event(0, 2 * DAY, true);
  const night = event(23 * 60, DAY + 60);
  const early = event(8 * 60, 8 * 60);
  const days = eventsByDay([night, early, long], today, today + 5);
  expect(days.get(today)).toEqual([long, early, night]);
  expect(days.get(today + 1)).toEqual([long, night]);
  expect(days.has(today + 2)).toBe(false);
  expect(eventsByDay([long], today + 1, today + 1).size).toBe(1);
});

test("the time is told for the day it is shown on", () => {
  const night = event(23 * 60, 2 * DAY + 60);
  const tell = (day: number) => describeTime(night, today + day, region);
  expect([tell(0), tell(1), tell(2)]).toEqual(["From 23:00", "All day", "Until 1:00"]);
  expect(describeTime(event(570, 600), today, region)).toBe("9:30 – 10:00");
  expect(describeTime(event(570, 570), today, region)).toBe("9:30");
  expect(describeTime(event(0, DAY, true), today, region)).toBe("All day");
});

test("what begins soon says when, and what is over is over", () => {
  const now = new Date(2027, 0, 1, 9, 20, 30);
  expect(describeSoon(today * DAY + 570, now, region)).toBe("In 10 min · 9:30");
  expect(describeSoon(today * DAY + 560, now, region)).toBe("Now · 9:20");
  expect([isOver(event(500, 560), now), isOver(event(500, 561), now)]).toEqual([true, false]);
});
