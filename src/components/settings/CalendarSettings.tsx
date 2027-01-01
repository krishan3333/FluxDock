import { Link } from "lucide-react";
import { type FormEvent, useEffect, useState } from "react";
import { calendar } from "../../services/calendar";
import { on } from "../../services/dock";
import { usePreferences } from "../../stores/settingsStore";
import type { CalendarFeed, CalendarFeeds } from "../../types/ipc";
import { COLOUR_NAMES, colourOf } from "../../utils/events";
import { Button, Card, SwitchRow } from "./controls";

const LONGEST_NAME = 40;
const LONGEST_LINK = 2048;

export function CalendarSettings() {
  const [{ calendarReminders }, change] = usePreferences();
  const [feeds, setFeeds] = useState<CalendarFeeds>({ calendars: [], problem: null });
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    const load = () =>
      calendar.feeds().then(
        (feeds) => feeds && setFeeds(feeds),
        (error: unknown) => setProblem(String(error)),
      );
    const stop = on("calendar:changed", () => void load());
    void load();
    return () => void stop.then((unlisten) => unlisten());
  }, []);

  const run = async (action: Promise<CalendarFeeds>) => {
    setProblem(null);
    try {
      setFeeds(await action);
      return true;
    } catch (error) {
      setProblem(String(error));
      return false;
    }
  };
  const said = problem ?? feeds.problem;

  return (
    <Card title="Calendars">
      {feeds.calendars.map((feed) => (
        <FeedRow
          key={feed.id}
          feed={feed}
          onChange={(name, colour) => void run(calendar.change(feed.id, name, colour))}
          onRemove={() => void run(calendar.remove(feed.id))}
        />
      ))}
      <AddCalendar onAdd={(link) => run(calendar.add(link))} problem={said} />
      <SwitchRow
        title="Tell me ten minutes before an event"
        hint="In the Dynamic Island, with a sound"
        checked={calendarReminders}
        onChange={(calendarReminders) => change({ calendarReminders })}
      />
      <div className="text-ink-muted px-4 py-3 text-[12px] leading-[18px]">
        Events show up in the calendar above the clock, and can only be read. In Google Calendar the link is under
        Settings, your calendar, “Secret address in iCal format”. In Outlook it is under Calendar, Shared calendars,
        Publish a calendar, “ICS”. Whoever has the link can read the calendar, so it is stored encrypted on this
        computer. Every 30 minutes FluxDock asks that address, and nobody else, for the events. The site sees your IP
        address.
      </div>
    </Card>
  );
}

function AddCalendar({ onAdd, problem }: { onAdd: (link: string) => Promise<boolean>; problem: string | null }) {
  const [link, setLink] = useState("");
  const [checking, setChecking] = useState(false);
  const add = async (event: FormEvent) => {
    event.preventDefault();
    if (checking || !link.trim()) return;
    setChecking(true);
    if (await onAdd(link)) setLink("");
    setChecking(false);
  };
  return (
    <div className="p-2">
      <form className="bg-tint/6 flex h-9 items-center gap-2.5 rounded-lg pr-1 pl-3" onSubmit={(event) => void add(event)}>
        <Link size={15} strokeWidth={1.75} className="text-ink-muted shrink-0" />
        <input
          type="text"
          aria-label="Calendar link"
          placeholder="Paste the secret iCal link of a calendar"
          spellCheck={false}
          autoComplete="off"
          maxLength={LONGEST_LINK}
          value={link}
          className="placeholder:text-ink-muted min-w-0 flex-1 bg-transparent outline-none"
          onChange={(event) => setLink(event.target.value)}
        />
        <button
          type="submit"
          disabled={checking || !link.trim()}
          className="bg-tint/8 enabled:hover:bg-tint/14 h-7 shrink-0 rounded-md px-3 text-[12px] disabled:opacity-50"
        >
          {checking ? "Checking…" : "Add"}
        </button>
      </form>
      <div role="status">{problem && <div className="text-warning px-3 pt-2">{problem}</div>}</div>
    </div>
  );
}

interface FeedRowProps {
  feed: CalendarFeed;
  onChange: (name: string, colour: number) => void;
  onRemove: () => void;
}

function FeedRow({ feed, onChange, onRemove }: FeedRowProps) {
  const { name, colour, site, events, updatedAt, problem } = feed;
  const [text, setText] = useState(name);
  const [choosing, setChoosing] = useState(false);
  useEffect(() => setText(name), [name]);
  const rename = () => {
    const next = text.trim();
    if (next && next !== name) onChange(next, colour);
    else setText(name);
  };
  const updated =
    updatedAt > 0
      ? new Date(updatedAt).toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" })
      : null;
  const count = events === 1 ? "1 event" : `${events} events`;
  return (
    <div className="px-4 py-2.5">
      <div className="flex items-center gap-3">
        <button
          type="button"
          aria-label={`Colour of ${name}: ${COLOUR_NAMES[colour] ?? ""}`}
          aria-expanded={choosing}
          title="Change the colour"
          className="hover:bg-tint/10 -ml-1.5 grid size-8 shrink-0 place-items-center rounded-full transition-colors duration-150"
          onClick={() => setChoosing(!choosing)}
        >
          <span className="size-4 rounded-full" style={{ background: colourOf(colour) }} />
        </button>
        <div className="min-w-0 flex-1">
          <input
            type="text"
            aria-label={`Name of ${name}`}
            spellCheck={false}
            autoComplete="off"
            maxLength={LONGEST_NAME}
            value={text}
            className="hover:bg-tint/6 focus:bg-tint/8 -ml-1.5 w-full rounded-md bg-transparent px-1.5 py-0.5 outline-none"
            onChange={(event) => setText(event.target.value)}
            onBlur={rename}
            onKeyDown={(event) => {
              if (event.key === "Enter") event.currentTarget.blur();
              if (event.key === "Escape") setText(name);
            }}
          />
          <div className={`truncate text-[12px] leading-4 ${problem ? "text-warning" : "text-ink-muted"}`}>
            {problem ?? [site, updated ? `${count}, read at ${updated}` : "Reading…"].join(" · ")}
          </div>
        </div>
        <Button onClick={onRemove}>Remove</Button>
      </div>
      {choosing && (
        <div role="radiogroup" aria-label={`Colour of ${name}`} className="mt-2 flex gap-1.5 pl-[34px]">
          {COLOUR_NAMES.map((label, index) => (
            <button
              key={label}
              type="button"
              role="radio"
              aria-checked={index === colour}
              aria-label={label}
              title={label}
              className={`grid size-7 place-items-center rounded-full transition-colors duration-150 ${
                index === colour ? "ring-ink ring-2" : "hover:bg-tint/10"
              }`}
              onClick={() => {
                onChange(name, index);
                setChoosing(false);
              }}
            >
              <span className="size-[18px] rounded-full" style={{ background: colourOf(index) }} />
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
