import { NotebookPen, Plus, Search, Trash2, Undo2 } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { type KeyboardEvent, useCallback, useEffect, useRef, useState } from "react";
import { useClock } from "../../hooks/useClock";
import { useMotionTokens } from "../../hooks/useShape";
import { notes as service } from "../../services/notes";
import { useSystemStore } from "../../stores/systemStore";
import type { Note, Notes } from "../../types/ipc";
import { formatChanged, LONGEST_NOTE, searchNotes, snippetOf, titleOf } from "../../utils/notes";
import { HubButton, Problem, TextField } from "./parts";

/** How long the first unsaved letter waits, also while the user goes on typing. */
const SAVE_MS = 600;
const UNDO_MS = 8000;

/** Someone who passes by with the arrow keys keeps the keyboard. */
const takesKeyboard = () => !document.activeElement?.closest("[data-stepping]");

/** Writes down what is typed by itself, and what is left when the page closes. */
function useAutosave(onSaved: (notes: Notes) => void, onProblem: (problem: string) => void) {
  /** Texts by the id of their note. One that could not be saved stays here. */
  const unsaved = useRef(new Map<number, string>());
  const timeout = useRef<ReturnType<typeof setTimeout>>(undefined);
  /** One after the other, so that an older text never ends up on top. */
  const last = useRef(Promise.resolve());

  const save = useCallback(() => {
    clearTimeout(timeout.current);
    timeout.current = undefined;
    last.current = last.current.then(async () => {
      const waiting = [...unsaved.current];
      unsaved.current.clear();
      let view: Notes | null = null;
      let problem: string | null = null;
      for (const [id, text] of waiting) {
        try {
          view = await service.write(id, text);
        } catch (error) {
          // It is tried again with the next letter, or when the page closes.
          if (!unsaved.current.has(id)) unsaved.current.set(id, text);
          problem = String(error);
        }
      }
      if (view) onSaved(view);
      if (problem) onProblem(problem);
    });
    return last.current;
  }, [onSaved, onProblem]);

  const edit = useCallback(
    (id: number, text: string) => {
      unsaved.current.set(id, text);
      timeout.current ??= setTimeout(() => void save(), SAVE_MS);
    },
    [save],
  );

  useEffect(() => () => void save(), [save]);
  return { edit, save, unsaved };
}

export default function NotesPage() {
  const [notes, setNotes] = useState<Note[] | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  /** The one in the editor, which may not have been saved yet. */
  const [open, setOpen] = useState<{ id: number; text: string }>(() => ({ id: Date.now(), text: "" }));
  const [removed, setRemoved] = useState<string | null>(null);
  const editor = useRef<HTMLTextAreaElement>(null);

  const show = useCallback((view: Notes | null) => {
    setNotes(view?.notes ?? []);
    setProblem(view?.problem ?? null);
  }, []);
  const { edit, save, unsaved } = useAutosave(show, setProblem);

  useEffect(() => {
    let gone = false;
    service.list().then(
      (view) => {
        if (gone) return;
        show(view);
        const latest = view?.notes[0];
        // Unless something was typed already.
        if (latest) setOpen((open) => (open.text ? open : latest));
      },
      (error: unknown) => {
        console.error("Could not load the notes", error);
        if (!gone) setProblem(String(error));
      },
    );
    if (takesKeyboard()) editor.current?.focus();
    return () => void (gone = true);
  }, [show]);

  useEffect(() => {
    if (removed === null) return;
    const timeout = setTimeout(() => setRemoved(null), UNDO_MS);
    return () => clearTimeout(timeout);
  }, [removed]);

  // The list follows the letters without waiting for them to be saved.
  const saved = notes ?? [];
  const isNew = !saved.some(({ id }) => id === open.id);
  const typed = (id: number) => (id === open.id ? open.text : unsaved.current.get(id));
  const all = saved.map((note) => ({ ...note, text: typed(note.id) ?? note.text }));
  for (const [id, text] of unsaved.current) {
    if (id !== open.id && text.trim() && !saved.some((note) => note.id === id)) all.unshift({ id, text, changedAt: id });
  }
  if (isNew && (open.text || saved.length > 0)) all.unshift({ ...open, changedAt: Date.now() });
  const shown = query.trim() ? searchNotes(all, query) : all;

  const pick = (note: { id: number; text: string }, focus = true) => {
    void save();
    setOpen(note);
    if (focus) requestAnimationFrame(() => editor.current?.focus());
  };
  const create = () => {
    setQuery("");
    if (open.text.trim() || !isNew) pick({ id: Date.now(), text: "" });
    else editor.current?.focus();
  };
  const remove = async (note: Note) => {
    const index = all.findIndex(({ id }) => id === note.id);
    const next = all[index + 1] ?? all[index - 1];
    const fresh = { id: Date.now(), text: "" };
    if (note.id === open.id) setOpen(next ?? fresh);
    await save(); // So that undo brings back all of it.
    unsaved.current.delete(note.id);
    if (!note.text.trim()) return;
    try {
      show(await service.remove(note.id));
      setRemoved(titleOf(note.text));
    } catch (error) {
      setProblem(String(error));
    }
  };
  const restore = async () => {
    setRemoved(null);
    const before = new Set(saved.map(({ id }) => id));
    try {
      const view = await service.restore();
      show(view);
      const back = view.notes.find(({ id }) => !before.has(id));
      if (back) pick(back);
    } catch (error) {
      setProblem(String(error));
    }
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (!event.ctrlKey || event.altKey || event.shiftKey || event.key.toLowerCase() !== "n") return;
    event.preventDefault();
    create();
  };

  return (
    <div className="flex h-full min-h-80 flex-col" onKeyDown={onKeyDown}>
      {problem && <Problem>{problem}</Problem>}
      <div className="flex min-h-0 flex-1 gap-3">
        <div className="flex w-[212px] shrink-0 flex-col">
          <div className="mb-2 flex items-center gap-2">
            <div className="relative min-w-0 flex-1">
              <Search size={14} strokeWidth={1.9} className="text-ink-muted absolute top-1/2 left-3 -translate-y-1/2" />
              <TextField
                type="text"
                role="searchbox"
                aria-label="Search the notes"
                placeholder="Search"
                className="w-full pl-8 ring-inset"
                value={query}
                onChange={(event) => setQuery(event.target.value)}
              />
            </div>
            <button
              type="button"
              aria-label="New note"
              title="New note (Ctrl+N)"
              className="from-accent to-accent-2 text-on-accent grid size-9 shrink-0 place-items-center rounded-xl bg-linear-to-br transition duration-150 hover:brightness-110 active:scale-95"
              onClick={create}
            >
              <Plus size={17} strokeWidth={2} />
            </button>
          </div>
          <NoteList
            notes={shown}
            open={open.id}
            query={query}
            loaded={notes !== null}
            onPick={(note) => pick(note, false)}
            onRemove={(note) => void remove(note)}
          />
          <AnimatePresence>
            {removed !== null && <Undo title={removed} onUndo={() => void restore()} />}
          </AnimatePresence>
        </div>
        <div className="tile flex min-w-0 flex-1 flex-col overflow-hidden">
          <textarea
            ref={editor}
            aria-label="Note"
            placeholder="Write something down. It is saved by itself"
            spellCheck={false}
            maxLength={LONGEST_NOTE}
            value={open.text}
            className="menu-scroll placeholder:text-ink-muted min-h-0 flex-1 resize-none bg-transparent px-5 pt-4 pb-2 text-[14px] leading-[22px] outline-none select-text"
            onChange={(event) => {
              const text = event.target.value;
              setOpen({ id: open.id, text });
              edit(open.id, text);
            }}
            onBlur={() => void save()}
          />
          <Footer
            note={all.find(({ id }) => id === open.id)}
            text={open.text}
            onRemove={(note) => {
              void remove(note);
              editor.current?.focus();
            }}
          />
        </div>
      </div>
    </div>
  );
}

interface NoteListProps {
  notes: readonly Note[];
  open: number;
  query: string;
  loaded: boolean;
  onPick: (note: Note) => void;
  onRemove: (note: Note) => void;
}

function NoteList({ notes, open, query, loaded, onPick, onRemove }: NoteListProps) {
  const region = useSystemStore((state) => state.region);
  const now = useClock();
  const { spring } = useMotionTokens();
  const list = useRef<HTMLUListElement>(null);
  const reachable = notes.some(({ id }) => id === open) ? open : notes[0]?.id;

  if (notes.length === 0) {
    return (
      <div className="text-ink-muted flex flex-1 flex-col items-center justify-center gap-2 px-4 text-center leading-[17px]">
        <NotebookPen size={22} strokeWidth={1.5} />
        {loaded && (query.trim() ? "Nothing has these words in it" : "Your notes are listed here. Only you can read them")}
      </div>
    );
  }
  return (
    <ul
      ref={list}
      aria-label="Notes"
      className="menu-scroll -mr-1.5 min-h-0 flex-1 overflow-y-auto pr-1.5"
      onKeyDown={(event) => {
        const by = { ArrowDown: 1, ArrowUp: -1 }[event.key];
        const index = notes.findIndex(({ id }) => id === reachable);
        const note = notes[index];
        const buttons = list.current?.querySelectorAll<HTMLElement>("[data-note]");
        if (event.key === "Delete" && note) {
          // The note is about to go, and the keyboard would go with it.
          (buttons?.[index + 1] ?? buttons?.[index - 1])?.focus();
          onRemove(note);
        }
        const next = by && notes[index + by];
        if (!next) return;
        event.preventDefault();
        onPick(next);
        buttons?.[index + by]?.focus();
      }}
    >
      {notes.map((note) => {
        const selected = note.id === open;
        const title = titleOf(note.text);
        return (
          <motion.li key={note.id} layout="position" transition={spring} className="group/note relative mb-1">
            <button
              type="button"
              data-note
              aria-current={selected ? "true" : undefined}
              tabIndex={note.id === reachable ? 0 : -1}
              className={`block w-full rounded-xl px-3 py-2 text-left transition-colors duration-150 ${
                selected ? "bg-accent/18" : "hover:bg-tint/7"
              }`}
              onClick={() => onPick(note)}
            >
              <span className={`block truncate text-[13px] ${selected ? "font-semibold" : "font-medium"}`}>{title}</span>
              <span className="text-ink-muted mt-0.5 flex gap-1.5 text-[11px]">
                <span className="shrink-0 tabular-nums">{formatChanged(note.changedAt, now, region)}</span>
                <span className="truncate">{snippetOf(note.text, query)}</span>
              </span>
            </button>
          </motion.li>
        );
      })}
    </ul>
  );
}

function Undo({ title, onUndo }: { title: string; onUndo: () => void }) {
  const { spring, fade } = useMotionTokens();
  return (
    <motion.div
      role="status"
      className="tile mt-2 flex h-10 shrink-0 items-center gap-2 pr-1 pl-3"
      initial={{ opacity: 0, y: 8 }}
      animate={{ opacity: 1, y: 0, transition: spring }}
      exit={{ opacity: 0, transition: fade }}
    >
      <span className="min-w-0 flex-1 truncate">Deleted “{title}”</span>
      <HubButton icon={Undo2} className="px-3" onClick={onUndo}>
        Undo
      </HubButton>
    </motion.div>
  );
}

function Footer({ note, text, onRemove }: { note: Note | undefined; text: string; onRemove: (note: Note) => void }) {
  const words = text.trim() ? text.trim().split(/\s+/).length : 0;
  return (
    <div className="text-ink-muted flex h-10 shrink-0 items-center justify-between pr-2 pl-5 text-[11px]">
      <span className="tabular-nums">
        {words === 1 ? "1 word" : `${words} words`} · Encrypted on this computer
      </span>
      {note && text.trim() && (
        <button
          type="button"
          aria-label="Delete this note"
          title="Delete this note"
          className="hover:text-ink grid size-8 place-items-center rounded-full transition duration-150 hover:bg-tint/10 active:scale-90"
          onClick={() => onRemove(note)}
        >
          <Trash2 size={15} strokeWidth={1.9} />
        </button>
      )}
    </div>
  );
}
