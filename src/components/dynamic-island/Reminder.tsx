import { AlarmClock, BellRing } from "lucide-react";
import type { MouseEvent } from "react";
import { useClock } from "../../hooks/useClock";
import { useSystemStore } from "../../stores/systemStore";
import { countRinging, ringingTodo, useTodoStore } from "../../stores/todoStore";
import type { Todo } from "../../types/ipc";
import { REMINDER_HEIGHT } from "../../utils/island";
import { formatDue } from "../../utils/reminders";

function useReminder(): { todo: Todo | undefined; about: string } {
  const todo = useTodoStore(ringingTodo);
  const count = useTodoStore(countRinging);
  const region = useSystemStore((state) => state.region);
  const now = useClock();
  const due = todo?.due ? formatDue(todo.due, { now, region }) : "";
  return { todo, about: [due, count > 1 && `${count - 1} more`].filter(Boolean).join(" · ") };
}

/** What the pill is called. */
export function useReminderLabel(): string {
  const { todo, about } = useReminder();
  return todo ? `Reminder: ${todo.text}, ${about}` : "Reminder";
}

/** A reminder that is due, with the two ways to answer it. */
export function Reminder({ lines }: { lines: 1 | 2 }) {
  const { todo, about } = useReminder();
  const problem = useTodoStore((state) => state.problem);
  const change = useTodoStore((state) => state.change);
  if (!todo) return null;
  const { id, text } = todo;
  // The second half of a double click would answer the reminder that follows.
  const answer = (event: MouseEvent, kind: "snooze" | "done") => {
    if (event.detail > 1) return;
    void change(kind === "done" ? { kind: "setDone", id, done: true } : { kind: "snooze", id });
  };
  return (
    <>
      <BellRing size={17} strokeWidth={1.75} className="text-accent shrink-0" />
      <div role="alert" className="min-w-0 flex-1 text-left">
        <div className={lines === 1 ? "truncate" : "line-clamp-2 leading-4 break-words"}>{text}</div>
        <div className={`truncate text-[11px] ${problem ? "text-warning" : "text-ink-muted"}`}>{problem ?? about}</div>
      </div>
      <button
        type="button"
        aria-label={`Snooze 10 min: ${text}`}
        className="pointer-events-auto flex h-8 shrink-0 items-center gap-1.5 rounded-full bg-tint/10 px-3 transition duration-150 hover:bg-tint/16 active:scale-95"
        onClick={(event) => answer(event, "snooze")}
      >
        {lines === 1 ? "Snooze 10 min" : <><AlarmClock size={14} strokeWidth={1.75} /> 10 min</>}
      </button>
      <button
        type="button"
        aria-label={`Done: ${text}`}
        className="bg-accent text-on-accent pointer-events-auto h-8 shrink-0 rounded-full px-3.5 font-semibold transition duration-150 hover:brightness-110 active:scale-95"
        onClick={(event) => answer(event, "done")}
      >
        Done
      </button>
    </>
  );
}

export function ReminderRow() {
  const ringing = useTodoStore((state) => ringingTodo(state) !== undefined);
  if (!ringing) return null;
  return (
    <div className="flex shrink-0 items-center gap-2.5 px-2" style={{ height: REMINDER_HEIGHT }}>
      <Reminder lines={2} />
    </div>
  );
}
