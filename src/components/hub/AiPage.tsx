import { ArrowRight, ClipboardCopy, Eye, EyeOff, SlidersHorizontal } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { type FormEvent, type KeyboardEvent, type PointerEvent, useRef, useState } from "react";
import { useMotionTokens } from "../../hooks/useShape";
import { askAssistant } from "../../services/assistants";
import { useDockStore } from "../../stores/dockStore";
import type { AssistantId } from "../../types/ipc";
import { arrange, type Assistant, moveTo, nearest } from "../../utils/assistants";
import { moveSelection } from "../../utils/grid";
import { Logo } from "./ai/Logo";
import { HubButton, Problem } from "./parts";

const COLUMNS = 5;
const LONGEST_QUESTION = 8000;
/** Less than this is a click. */
const DRAG_DISTANCE = 6;

const NONE: AssistantId[] = [];

export default function AiPage() {
  const order = useDockStore((state) => state.preferences.assistantOrder ?? NONE);
  const hidden = useDockStore((state) => state.preferences.hiddenAssistants ?? NONE);
  const setPreferences = useDockStore((state) => state.setPreferences);
  const [question, setQuestion] = useState("");
  const [arranging, setArranging] = useState(false);
  /** What came of it, for those who still see the page. */
  const [news, setNews] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  const all = arrange(order);
  const shown = arranging ? all : all.filter(({ id }) => !hidden.includes(id));
  const asked = question.trim() !== "";
  const first = shown[0];

  const change = (change: Parameters<typeof setPreferences>[0]) =>
    void setPreferences(change).catch((error: unknown) => setProblem(String(error)));
  const open = ({ id, name }: Assistant) => {
    setProblem(null);
    askAssistant(id, question).then(
      (copied) => setNews(copied ? `Your question was copied. Paste it into ${name} with Ctrl+V` : null),
      (error: unknown) => setProblem(String(error)),
    );
  };
  const toggle = ({ id }: Assistant) =>
    change({
      hiddenAssistants: hidden.includes(id) ? hidden.filter((other) => other !== id) : [...hidden, id],
    });

  const ask = (event: FormEvent) => {
    event.preventDefault();
    if (first && asked) open(first);
  };

  return (
    <div className="flex min-h-full flex-col">
      {problem && <Problem>{problem}</Problem>}
      <form className="tile focus-within:ring-accent ring-inset mb-2 flex h-12 items-center gap-2 pr-2 pl-4 transition-shadow duration-150 focus-within:ring-2" onSubmit={ask}>
        <input
          type="text"
          aria-label="Your question"
          aria-describedby="ask-hint"
          placeholder="Ask something, then choose who should answer"
          autoComplete="off"
          spellCheck={false}
          maxLength={LONGEST_QUESTION}
          value={question}
          ref={(input) => {
            if (input && !input.dataset.seen) {
              input.dataset.seen = "";
              if (!document.activeElement?.closest("[data-stepping]")) input.focus();
            }
          }}
          className="placeholder:text-ink-muted h-full min-w-0 flex-1 bg-transparent text-[14px] outline-none"
          onChange={(event) => {
            setQuestion(event.target.value);
            setNews(null);
          }}
        />
        <AnimatePresence>
          {asked && first && !arranging && (
            <motion.button
              type="submit"
              initial={{ opacity: 0, x: 8 }}
              animate={{ opacity: 1, x: 0 }}
              exit={{ opacity: 0, x: 8 }}
              className="from-accent to-accent-2 text-on-accent flex h-8 shrink-0 items-center gap-1.5 rounded-full bg-linear-to-br pr-2.5 pl-3.5 font-semibold transition-[filter] duration-150 hover:brightness-110"
            >
              Ask {first.name}
              <ArrowRight size={15} strokeWidth={2} />
            </motion.button>
          )}
        </AnimatePresence>
      </form>
      <div className="mb-3 flex min-h-8 items-center gap-3 px-1">
        <p id="ask-hint" role="status" className={`min-w-0 flex-1 leading-4 ${news && !arranging ? "text-accent" : "text-ink-muted"}`}>
          {arranging ? (
            "Drag them into the order you like, and click one to hide or show it"
          ) : news ? (
            news
          ) : asked ? (
            <>
              Those with{" "}
              <ClipboardCopy size={12} strokeWidth={1.9} className="mx-0.5 inline align-[-1.5px]" aria-label="the copy sign" />{" "}
              take no question from outside: it is copied for you to paste
            </>
          ) : (
            "Opens in your own browser. FluxDock sends nothing by itself"
          )}
        </p>
        <HubButton
          icon={SlidersHorizontal}
          primary={arranging}
          aria-pressed={arranging}
          onClick={() => {
            setArranging(!arranging);
            setNews(null);
          }}
        >
          {arranging ? "Done" : "Arrange"}
        </HubButton>
      </div>
      <Tiles
        items={shown}
        hidden={hidden}
        arranging={arranging}
        copies={asked && !arranging}
        onPick={arranging ? toggle : open}
        onMove={(id, target) => change({ assistantOrder: moveTo(all.map((item) => item.id), id, target) })}
      />
      {shown.length === 0 && (
        <p className="text-ink-muted py-16 text-center text-[13px]">All of them are hidden. Choose Arrange to bring some back</p>
      )}
      <p className="text-ink-muted mt-auto px-1 pt-4 text-[11px]">Names and logos belong to their owners.</p>
    </div>
  );
}

interface TilesProps {
  items: readonly Assistant[];
  hidden: readonly AssistantId[];
  arranging: boolean;
  /** There is a question, which some can only be given by pasting it. */
  copies: boolean;
  onPick: (item: Assistant) => void;
  onMove: (id: AssistantId, target: AssistantId) => void;
}

interface Drag {
  id: AssistantId;
  /** The pointer within the tile, and the tile within the grid. */
  grip: { x: number; y: number };
  at: { x: number; y: number };
  width: number;
}

/** Can be dragged at any time, and moved with the arrow keys while Alt is held. */
function Tiles({ items, hidden, arranging, copies, onPick, onMove }: TilesProps) {
  const { spring } = useMotionTokens();
  const grid = useRef<HTMLUListElement>(null);
  const pressed = useRef<{ x: number; y: number; id: AssistantId; tile: HTMLElement } | null>(null);
  const dragged = useRef(false);
  const [drag, setDrag] = useState<Drag | null>(null);
  const [active, setActive] = useState(0);

  const tiles = () => [...grid.current!.querySelectorAll<HTMLElement>("[data-tile]")];
  const onPointerMove = (event: PointerEvent) => {
    const press = pressed.current;
    if (!press) return;
    const box = grid.current!.getBoundingClientRect();
    if (!drag) {
      if (Math.hypot(event.clientX - press.x, event.clientY - press.y) < DRAG_DISTANCE) return;
      // The grid keeps the pointer, as the tile changes its place in the page.
      grid.current!.setPointerCapture(event.pointerId);
      dragged.current = true;
      const tile = press.tile.getBoundingClientRect();
      const grip = { x: press.x - tile.left, y: press.y - tile.top };
      setDrag({ id: press.id, grip, at: { x: tile.left - box.left, y: tile.top - box.top }, width: tile.width });
      return;
    }
    setDrag({ ...drag, at: { x: event.clientX - drag.grip.x - box.left, y: event.clientY - drag.grip.y - box.top } });
    // By their place in the grid, not where they are on their way there.
    const places = tiles().map((tile) => {
      const { offsetLeft: left, offsetTop: top, offsetWidth: width, offsetHeight: height } = tile.parentElement!;
      return { left, top, width, height };
    });
    const over = items[nearest(places, event.clientX - box.left, event.clientY - box.top)];
    if (over && over.id !== drag.id) onMove(drag.id, over.id);
  };
  const stop = () => {
    pressed.current = null;
    setDrag(null);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const { key } = event;
    if (key !== "ArrowUp" && key !== "ArrowDown" && key !== "ArrowLeft" && key !== "ArrowRight") return;
    event.preventDefault();
    const from = Math.min(active, items.length - 1);
    const to = moveSelection([{ count: items.length, columns: COLUMNS }], from, key);
    const [item, target] = [items[from], items[to]];
    if (!item || !target || to === from) return;
    setActive(to);
    if (event.altKey) onMove(item.id, target.id);
    // The tile itself moves along with its place.
    else tiles()[to]?.focus();
  };
  const held = drag && items.find(({ id }) => id === drag.id);

  return (
    <ul
      ref={grid}
      aria-label="Assistants"
      className="relative grid gap-2.5"
      style={{ gridTemplateColumns: `repeat(${COLUMNS}, minmax(0, 1fr))` }}
      onKeyDown={onKeyDown}
      onPointerMove={onPointerMove}
      onPointerUp={stop}
      onPointerCancel={stop}
      onLostPointerCapture={stop}
      onPointerLeave={() => !drag && stop()}
    >
      {items.map((item, index) => {
        const { id, name } = item;
        const off = arranging && hidden.includes(id);
        const copied = copies && !item.asks;
        return (
          <motion.li key={id} layout="position" transition={spring} className={drag?.id === id ? "opacity-30" : ""}>
            <button
              type="button"
              data-tile
              aria-label={arranging ? name : copied ? `Copy the question and open ${name}` : copies ? `Ask ${name}` : `Open ${name}`}
              aria-pressed={arranging ? !off : undefined}
              aria-keyshortcuts="Alt+ArrowLeft Alt+ArrowRight"
              tabIndex={index === Math.min(active, items.length - 1) ? 0 : -1}
              className={`tile group/tile flex h-[98px] w-full touch-none flex-col items-center justify-center gap-2.5 transition-[scale,filter] duration-150 hover:brightness-125 active:scale-[0.97] ${
                off ? "opacity-45" : ""
              }`}
              onFocus={() => setActive(index)}
              onPointerDown={(event) => {
                dragged.current = false;
                if (event.button !== 0) return;
                pressed.current = { x: event.clientX, y: event.clientY, id, tile: event.currentTarget };
              }}
              onClick={() => {
                if (!dragged.current) onPick(item);
                dragged.current = false;
              }}
            >
              <Face item={item} />
              {copied && (
                <ClipboardCopy size={13} strokeWidth={1.9} className="text-ink-muted absolute top-2.5 right-2.5" aria-hidden="true" />
              )}
              {arranging &&
                (off ? (
                  <EyeOff size={14} strokeWidth={1.9} className="text-ink-muted absolute top-2.5 right-2.5" />
                ) : (
                  <Eye size={14} strokeWidth={1.9} className="text-accent absolute top-2.5 right-2.5" />
                ))}
            </button>
          </motion.li>
        );
      })}
      {held && (
        <li
          aria-hidden="true"
          className="menu pointer-events-none absolute top-0 left-0 z-10 flex h-[98px] scale-105 flex-col items-center justify-center gap-2.5"
          style={{ width: drag.width, translate: `${drag.at.x}px ${drag.at.y}px` }}
        >
          <Face item={held} />
        </li>
      )}
    </ul>
  );
}

function Face({ item }: { item: Assistant }) {
  return (
    <>
      <Logo id={item.id} size={32} />
      <span className="max-w-full truncate px-2 font-medium">{item.name}</span>
    </>
  );
}
