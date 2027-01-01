import { AppWindow, ArrowDown, ArrowUp, Search, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { activity } from "../../../services/activity";
import { dock } from "../../../services/dock";
import type { Program } from "../../../types/ipc";
import { bytes, findPrograms, inOrder, rate, type Sort, type SortKey, sortPrograms } from "../../../utils/activity";
import { AppImage } from "../../common/AppImage";
import { HubButton, Section, TextField, Tile } from "../parts";

const FEW = 8;
/** How long a program may take to close before it can be ended for good. */
const PATIENCE = 4000;

const COLUMNS: { key: SortKey; name: string; hint?: string; className: string }[] = [
  { key: "name", name: "Name", className: "flex-1 justify-start pl-2.5" },
  { key: "processor", name: "Processor", className: "w-[84px] justify-end" },
  { key: "memory", name: "Memory", className: "w-[84px] justify-end" },
  {
    key: "transferred",
    name: "Reads, writes",
    hint: "Files read and written, and data passed to other programs",
    className: "w-[96px] justify-end",
  },
];

/** What is happening to a program the user wants gone. */
type Ending =
  /** The user has to say yes. */
  | { id: string; step: "asking" }
  /** It was asked to close. */
  | { id: string; step: "closing" }
  /** It is still there. */
  | { id: string; step: "staying" };

interface ProgramsProps {
  programs: Program[];
  onProblem: (problem: string | null) => void;
}

export function Programs({ programs, onProblem }: ProgramsProps) {
  const [sort, setSort] = useState<Sort>({ key: "processor", reversed: false });
  const [text, setText] = useState("");
  const [all, setAll] = useState(false);
  const [ending, setEnding] = useState<Ending | null>(null);
  /** The order while someone points at the list, or is about to end something. */
  const [held, setHeld] = useState<string[] | null>(null);
  const list = useRef<HTMLUListElement>(null);

  const sorted = held ? inOrder(programs, held) : sortPrograms(programs, sort);
  const found = findPrograms(sorted, text);
  const shown = all || text.trim() ? found : found.slice(0, FEW);
  const hold = () => setHeld((held) => held ?? sorted.map(({ id }) => id));
  const release = () => {
    const { current } = list;
    if (!current?.matches(":hover") && !current?.contains(document.activeElement)) setHeld(null);
  };

  const gone = ending && !programs.some(({ id }) => id === ending.id);
  useEffect(() => {
    if (gone) setEnding(null);
  }, [gone]);

  const closing = ending?.step === "closing" ? ending.id : null;
  useEffect(() => {
    if (!closing) return;
    const timer = setTimeout(() => setEnding({ id: closing, step: "staying" }), PATIENCE);
    return () => clearTimeout(timer);
  }, [closing]);

  const end = async (id: string, force: boolean) => {
    onProblem(null);
    setEnding({ id, step: "closing" });
    try {
      await activity.end(id, force);
    } catch (error) {
      console.error("Could not end a program", error);
      setEnding(null);
      onProblem(String(error));
    }
  };

  return (
    <Section
      title="Programs"
      aside={
        <HubButton
          className="h-6! px-2.5! text-[11px]"
          onClick={() => dock.openPage("taskManager").catch((error: unknown) => onProblem(String(error)))}
        >
          Open Task Manager
        </HubButton>
      }
    >
      <div className="relative mb-2.5">
        <Search size={15} strokeWidth={1.75} className="text-ink-muted absolute top-1/2 left-3 z-1 -translate-y-1/2" />
        <TextField
          aria-label="Find a program"
          placeholder="Find a program"
          value={text}
          className="w-full pl-9"
          onChange={(event) => setText(event.target.value)}
          onKeyDown={(event) => {
            if (event.key !== "Escape" || !text) return;
            event.stopPropagation();
            setText("");
          }}
        />
      </div>
      <Tile className="p-1.5">
        <div role="group" aria-label="Sort by" className="border-line mb-1 flex h-8 items-center border-b pr-10 pb-1">
          {COLUMNS.map(({ key, name, hint, className }) => {
            const chosen = sort.key === key;
            const Arrow = (key === "name") === sort.reversed ? ArrowDown : ArrowUp;
            return (
              <button
                key={key}
                type="button"
                title={hint}
                aria-pressed={chosen}
                className={`flex h-7 items-center gap-1 rounded-md text-[11px] transition-colors duration-150 ${className} ${
                  chosen ? "font-semibold" : "text-ink-muted hover:text-ink"
                }`}
                onClick={() => {
                  setHeld(null);
                  setSort({ key, reversed: chosen && !sort.reversed });
                }}
              >
                {chosen && <Arrow size={12} strokeWidth={2.25} className="text-accent" />}
                {name}
              </button>
            );
          })}
        </div>
        <ul
          ref={list}
          aria-label="Programs"
          onPointerEnter={hold}
          onFocus={hold}
          onPointerLeave={() => requestAnimationFrame(release)}
          onBlur={() => requestAnimationFrame(release)}
        >
          {shown.map((program) => (
            <ProgramRow
              key={program.id}
              program={program}
              step={ending?.id === program.id ? ending.step : null}
              onAsk={() => setEnding({ id: program.id, step: "asking" })}
              onCancel={() => {
                setEnding(null);
                requestAnimationFrame(() => list.current?.querySelector<HTMLElement>(`[data-ends="${CSS.escape(program.id)}"]`)?.focus());
              }}
              onEnd={(force) => void end(program.id, force)}
            />
          ))}
        </ul>
        {shown.length === 0 && <p className="text-ink-muted px-3 py-5 text-center">Nothing of that name is running</p>}
        {found.length > FEW && !text.trim() && (
          <button
            type="button"
            className="text-ink-muted hover:text-ink mt-1 h-9 w-full rounded-[10px] transition-colors duration-150 hover:bg-tint/7"
            onClick={() => setAll(!all)}
          >
            {all ? "Show fewer" : `Show all ${found.length}`}
          </button>
        )}
      </Tile>
    </Section>
  );
}

interface ProgramRowProps {
  program: Program;
  step: Ending["step"] | null;
  onAsk: () => void;
  onCancel: () => void;
  onEnd: (force: boolean) => void;
}

function ProgramRow({ program, step, onAsk, onCancel, onEnd }: ProgramRowProps) {
  const { icon, name, processes, processor, memory, transferred, canEnd } = program;
  const row = "group/program flex h-10 items-center rounded-[10px] transition-colors duration-100";
  const label = (
    <span className="flex min-w-0 flex-1 items-center gap-3 pl-2.5">
      {icon ? (
        <AppImage id={icon} size={22} />
      ) : (
        <AppWindow size={22} strokeWidth={1.25} className="text-ink-muted shrink-0" />
      )}
      <span className="truncate">{name}</span>
      {processes > 1 && !step && (
        <span title={`${processes} processes`} className="text-ink-muted shrink-0 text-[11px] tabular-nums">
          {processes}
        </span>
      )}
    </span>
  );

  if (step) {
    return (
      <li
        className={`${row} bg-tint/7 gap-2 pr-1.5`}
        onKeyDown={(event) => {
          if (event.key !== "Escape" || step === "closing") return;
          event.stopPropagation(); // It would close the hub.
          onCancel();
        }}
      >
        {label}
        <span role="status" className="text-ink-muted shrink-0">
          {{ asking: "Unsaved work may be lost", closing: "Closing…", staying: "Still open. It may be asking something" }[step]}
        </span>
        {step !== "closing" && (
          <>
            <HubButton autoFocus={step === "asking"} className="h-7! px-3!" onClick={onCancel}>
              {step === "asking" ? "Cancel" : "Leave it"}
            </HubButton>
            <HubButton primary className="h-7! px-3!" onClick={() => onEnd(step === "staying")}>
              {step === "asking" ? "End task" : "End it now"}
            </HubButton>
          </>
        )}
      </li>
    );
  }

  return (
    <li className={`${row} hover:bg-tint/7`}>
      {label}
      <Cell className="w-[84px]" strength={processor / 40} quiet={processor < 0.05}>
        {processor.toFixed(1)}%
      </Cell>
      <Cell className="w-[84px]" strength={memory / (4 * 1024 ** 3)}>
        {bytes(memory)}
      </Cell>
      <Cell className="w-[96px]" strength={transferred / (80 * 1024 ** 2)} quiet={transferred < 1024}>
        {transferred < 1024 ? "–" : rate(transferred)}
      </Cell>
      <span className="grid w-10 shrink-0 place-items-center">
        {canEnd && (
          <button
            type="button"
            aria-label={`End ${name}`}
            title="End task"
            data-ends={program.id}
            className="text-ink-muted hover:text-ink grid size-7 place-items-center rounded-full opacity-60 transition duration-150 group-hover/program:opacity-100 hover:bg-tint/12 focus-visible:opacity-100 active:scale-90"
            onClick={onAsk}
          >
            <X size={14} strokeWidth={2} />
          </button>
        )}
      </span>
    </li>
  );
}

interface CellProps {
  className: string;
  /** From 0 to 1: what uses much stands out. */
  strength: number;
  quiet?: boolean;
  children: string | string[];
}

function Cell({ className, strength, quiet, children }: CellProps) {
  const shade = Math.round(Math.min(1, Math.max(0, strength)) * 34);
  return (
    <span className={`flex shrink-0 justify-end ${className}`}>
      <span
        className={`rounded-md px-1.5 py-0.5 tabular-nums transition-colors duration-500 ${quiet ? "text-ink-muted" : ""}`}
        style={shade > 2 ? { background: `color-mix(in oklab, var(--color-accent) ${shade}%, transparent)` } : undefined}
      >
        {children}
      </span>
    </span>
  );
}
