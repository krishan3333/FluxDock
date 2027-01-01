import { BellRing, CalendarDays, Check, Trash2, X } from "lucide-react";
import { useIsPresent } from "motion/react";
import { type FormEvent, useEffect, useMemo, useState } from "react";
import { borrowKeyboard, returnKeyboard } from "../../stores/launcherStore";
import { useSystemStore } from "../../stores/systemStore";
import { useTodoStore } from "../../stores/todoStore";
import type { CalendarEvent, Todo } from "../../types/ipc";
import { sameDay } from "../../utils/calendar";
import { dayNumber } from "../../utils/events";
import { dateOfDue, describeWhen, formatDue, isOver, MAX_TEXT, readTodo, sortTodos } from "../../utils/reminders";
import { IconButton } from "../common/IconButton";
import { EventList } from "./EventList";

interface TodoListProps {
  now: Date;
  /** The day chosen on the calendar. */
  day: Date | null;
  /** Of that day, or of today. */
  events: readonly CalendarEvent[];
  onShowAll: () => void;
}

/** Things to do, all of them or those of one day. */
export function TodoList({ now, day, events, onShowAll }: TodoListProps) {
  const items = useTodoStore((state) => state.items);
  const problem = useTodoStore((state) => state.problem);
  const change = useTodoStore((state) => state.change);
  const region = useSystemStore((state) => state.region);
  const shown = useMemo(
    () => sortTodos(day ? items.filter(({ due }) => due && sameDay(dateOfDue(due), day)) : items),
    [items, day],
  );
  // Refusals are about what was just tried, so they do not outlive the card.
  useEffect(() => () => useTodoStore.setState({ problem: null }), []);
  const past = day !== null && day < now && !sameDay(day, now);
  const title = day
    ? day.toLocaleDateString(region?.locale, { weekday: "long", day: "numeric", month: "long" })
    : "To do";

  return (
    <section aria-label="To do" className="border-line relative min-w-0 flex-1 border-l">
      {/* As tall as the calendar beside it, however long the list is. */}
      <div className="absolute inset-0 left-4 flex flex-col">
        <div className="flex h-8 shrink-0 items-center">
          <h2 className="min-w-0 flex-1 truncate text-[13px] font-semibold">{title}</h2>
          {day ? (
            <IconButton icon={X} size={15} label="Show all to-dos" onClick={onShowAll} />
          ) : (
            items.some(({ done }) => done) && (
              <button
                type="button"
                className="text-ink-muted hover:text-ink h-7 rounded-lg px-2 text-[11px] transition-colors duration-100 hover:bg-tint/8"
                onClick={() => void change({ kind: "clearDone" })}
              >
                Clear done
              </button>
            )
          )}
        </div>
        <AddTodo now={now} day={day} hidden={past} />
        {problem && (
          <div role="alert" className="text-warning mt-1.5 shrink-0 leading-4">
            {problem}
          </div>
        )}
        <div className="menu-scroll -mr-2 mt-1.5 min-h-0 flex-1 overflow-y-auto pr-2">
          {events.length > 0 && (
            <>
              {!day && <h3 className="text-ink-muted px-0.5 pb-1 text-[11px]">Today</h3>}
              <EventList events={events} day={dayNumber(day ?? now)} now={now} />
            </>
          )}
          <ul aria-label={title}>
            {shown.map((todo) => (
              <TodoRow key={todo.id} todo={todo} now={now} />
            ))}
            {shown.length === 0 && events.length === 0 && (
              <li className="text-ink-muted px-4 pt-12 text-center leading-4">
                {day ? "Nothing to do on this day" : "Nothing to do. Give something a time and FluxDock reminds you"}
              </li>
            )}
          </ul>
        </div>
      </div>
    </section>
  );
}

/** Stays while it is hidden, with the keyboard and what was typed. */
function AddTodo({ now, day, hidden }: Omit<TodoListProps, "onShowAll" | "events"> & { hidden: boolean }) {
  const change = useTodoStore((state) => state.change);
  const region = useSystemStore((state) => state.region);
  const [text, setText] = useState("");
  /** The time in this text is part of its name. */
  const [plain, setPlain] = useState(false);
  const isPresent = useIsPresent();
  useEffect(() => {
    if (isPresent) return () => returnKeyboard();
  }, [isPresent]);

  const read = () => readTodo(text, { now: new Date(), region }, false, day ?? undefined);
  const reading = plain ? { ...readTodo("", { now, region }, false, day ?? undefined), text: text.trim() } : read();
  const understood = !text.trim()
    ? null
    : (reading.problem ??
      (reading.when &&
        [`${reading.when.kind === "day" ? "For" : "Reminds you"} ${describeWhen(reading.when, { now: new Date(), region })}`, reading.note]
          .filter(Boolean)
          .join(" · ")));

  const add = async (event: FormEvent) => {
    event.preventDefault();
    if (!reading.text || reading.problem) return;
    if (await change({ kind: "add", text: reading.text, when: reading.when })) {
      setText("");
      setPlain(false);
    }
  };

  return (
    <form className="shrink-0" hidden={hidden} onSubmit={(event) => void add(event)}>
      <input
        data-add-todo
        type="text"
        aria-label="Add a to-do"
        aria-describedby="todo-understood"
        placeholder="Add, or “call home at 18:30”"
        autoComplete="off"
        spellCheck={false}
        maxLength={MAX_TEXT}
        value={text}
        className="placeholder:text-ink-muted h-8 w-full rounded-lg bg-tint/8 px-2.5 text-[12px] outline-none focus:bg-tint/12"
        // The dock never has the keyboard by itself.
        onPointerDown={borrowKeyboard}
        onChange={(event) => {
          setText(event.target.value);
          setPlain(false);
        }}
      />
      <div id="todo-understood" role="status" className="flex items-start gap-1 text-[11px]">
        {understood && (
          <>
            <span className={`min-w-0 flex-1 px-0.5 py-1 leading-4 ${reading.problem ? "text-warning" : "text-accent"}`}>
              {understood}
            </span>
            {!plain && (reading.problem || reading.text !== text.replace(/\s+/g, " ").trim()) && (
              <IconButton
                icon={X}
                size={12}
                className="mt-0.5 size-5"
                label="Keep the time as part of the text"
                onClick={() => setPlain(true)}
              />
            )}
          </>
        )}
      </div>
    </form>
  );
}

function TodoRow({ todo, now }: { todo: Todo; now: Date }) {
  const { id, text, due, done, ringing } = todo;
  const change = useTodoStore((state) => state.change);
  const region = useSystemStore((state) => state.region);
  const late = !done && due !== null && isOver(due, now);
  const DueIcon = due?.kind === "day" ? CalendarDays : BellRing;
  return (
    <li className="group/todo flex items-start gap-1 rounded-lg py-0.5 transition-colors duration-100 hover:bg-tint/6">
      <button
        type="button"
        role="checkbox"
        aria-checked={done}
        aria-label={[text, due && formatDue(due, { now, region }), late && "overdue"].filter(Boolean).join(", ")}
        className="flex min-w-0 flex-1 items-start gap-2.5 rounded-lg px-1.5 py-1.5 text-left"
        onClick={() => void change({ kind: "setDone", id, done: !done })}
      >
        <span
          className={`mt-px grid size-4 shrink-0 place-items-center rounded-full border transition-colors duration-150 ${
            done ? "bg-accent border-accent text-on-accent" : "border-ink-muted"
          }`}
        >
          {done && <Check size={11} strokeWidth={3} />}
        </span>
        <span className="min-w-0 flex-1">
          <span title={text} className={`line-clamp-2 leading-4 break-words ${done ? "text-ink-muted line-through" : ""}`}>
            {text}
          </span>
          {due && (
            <span className={`mt-0.5 flex items-center gap-1 text-[11px] ${late || ringing ? "text-warning" : "text-ink-muted"}`}>
              <DueIcon size={11} className="shrink-0" />
              <span className="truncate">{formatDue(due, { now, region })}</span>
            </span>
          )}
        </span>
      </button>
      <IconButton
        icon={Trash2}
        size={14}
        label={`Remove ${text}`}
        className="mt-0.5 size-7 opacity-0 group-hover/todo:opacity-100 focus-visible:opacity-100"
        onClick={() => void change({ kind: "remove", id })}
      />
    </li>
  );
}
