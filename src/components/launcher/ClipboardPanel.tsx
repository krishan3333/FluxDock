import { ArrowLeft, ClipboardList, Copy, File, Link, Pin, PinOff, Trash2, Type } from "lucide-react";
import { type KeyboardEvent, memo, useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import { useDragOut } from "../../hooks/useDragOut";
import { clipboard } from "../../services/clipboard";
import { clearClips, dragClip, pickClip, pinClip, removeClip, useClipboardStore } from "../../stores/clipboardStore";
import { useDockStore } from "../../stores/dockStore";
import { closeLauncher, openLauncher, useLauncherStore } from "../../stores/launcherStore";
import type { Clip } from "../../types/ipc";
import { CLIP_FILTERS, type ClipFilter, describeClip, findClips, formatAge, lookOf } from "../../utils/clips";
import { Panel, SearchBox } from "./Panel";
import { ShortcutButton } from "./ShortcutButton";

const LIST = "clipboard-list";
const clipId = (id: number) => `clip-${id}`;

const FILTER_NAMES: Record<ClipFilter, string> = {
  all: "All",
  text: "Text",
  links: "Links",
  images: "Pictures",
  files: "Files",
  pinned: "Pinned",
};

/** What was copied lately, to be pasted again. */
export function ClipboardPanel() {
  const on = useDockStore((state) => state.preferences.clipboard);
  return on ? <History /> : <Invitation />;
}

function BackButton() {
  return (
    <button
      type="button"
      aria-label="Back to the launcher"
      className="text-ink-muted hover:text-ink grid size-8 shrink-0 place-items-center rounded-lg transition-colors duration-100 hover:bg-tint/8"
      onClick={() => openLauncher()}
    >
      <ArrowLeft size={16} strokeWidth={1.75} />
    </button>
  );
}

/** Nothing is remembered before the user agrees to it. */
function Invitation() {
  const setPreferences = useDockStore((state) => state.setPreferences);
  const problem = useLauncherStore((state) => state.problem);
  return (
    <Panel label="Clipboard history" onKeyDown={(event) => closeOnEscape(event)}>
      <div className="p-3">
        <BackButton />
      </div>
      <div className="flex flex-1 flex-col items-center justify-center gap-3 px-20 pb-16 text-center">
        <ClipboardList size={36} strokeWidth={1.25} className="text-accent" />
        <h2 className="text-[17px] font-semibold">Keep what you copy</h2>
        <p className="text-ink-muted text-[13px] leading-5">
          Pick from the texts, pictures and files you copied lately. They stay in memory on this computer until
          FluxDock closes. Only texts you pin are stored, encrypted for your Windows account. Anything a password
          manager marks as private is left out.
        </p>
        <button
          type="button"
          autoFocus
          className="bg-accent text-on-accent mt-2 h-9 rounded-full px-5 font-semibold transition duration-150 hover:brightness-110 active:scale-95"
          onClick={() => {
            setPreferences({ clipboard: true }).catch((error: unknown) => {
              useLauncherStore.setState({ problem: String(error) });
            });
          }}
        >
          Turn on clipboard history
        </button>
        <p role="status" className="text-warning h-4 text-[11px]">
          {problem}
        </p>
      </div>
    </Panel>
  );
}

function closeOnEscape(event: KeyboardEvent): boolean {
  if (event.key !== "Escape") return false;
  event.stopPropagation();
  closeLauncher();
  return true;
}

function History() {
  const clips = useClipboardStore((state) => state.clips);
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<ClipFilter>("all");
  const [selected, setSelected] = useState(0);
  const [now] = useState(Date.now);
  const search = useDeferredValue(query);
  const found = useMemo(() => findClips(clips, search, filter), [clips, search, filter]);
  const current = Math.min(selected, found.length - 1);
  const clip = found[current];

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing || closeOnEscape(event)) return;
    const typing = event.target instanceof HTMLInputElement;
    const step = { ArrowDown: 1, ArrowUp: -1, PageDown: 6, PageUp: -6 }[event.key];
    if (step) {
      event.preventDefault();
      setSelected(Math.max(0, Math.min(found.length - 1, current + step)));
    } else if (event.key === "Tab" && event.ctrlKey) {
      event.preventDefault();
      const by = event.shiftKey ? CLIP_FILTERS.length - 1 : 1;
      setFilter(CLIP_FILTERS[(CLIP_FILTERS.indexOf(filter) + by) % CLIP_FILTERS.length]!);
      setSelected(0);
    } else if (!clip || !typing) {
      return;
    } else if (event.key === "Enter") {
      event.preventDefault();
      pickClip(clip.id, !event.ctrlKey);
    } else if (event.key.toLowerCase() === "p" && event.ctrlKey) {
      event.preventDefault();
      pinClip(clip);
    } else if (event.key === "Delete" && !query) {
      removeClip(clip.id);
    }
  };

  return (
    <Panel label="Clipboard history" onKeyDown={onKeyDown}>
      <SearchBox
        label="Search what you copied"
        list={LIST}
        active={clip && clipId(clip.id)}
        value={query}
        onChange={(event) => {
          setQuery(event.target.value);
          setSelected(0);
        }}
      >
        <BackButton />
      </SearchBox>
      <div role="radiogroup" aria-label="Show" className="flex shrink-0 gap-1 px-4 pt-2.5">
        {CLIP_FILTERS.map((name) => (
          <button
            key={name}
            type="button"
            role="radio"
            aria-checked={name === filter}
            className={`h-7 rounded-full px-3 transition-colors duration-100 ${
              name === filter ? "bg-accent text-on-accent font-semibold" : "text-ink-muted hover:text-ink hover:bg-tint/8"
            }`}
            onPointerDown={(event) => event.preventDefault()}
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => {
              setFilter(name);
              setSelected(0);
            }}
          >
            {FILTER_NAMES[name]}
          </button>
        ))}
      </div>
      <div
        id={LIST}
        role="listbox"
        aria-label="Copied"
        className="menu-scroll min-h-0 flex-1 overflow-y-auto px-3 pt-2 pb-3"
      >
        {found.map((clip, index) => (
          <ClipRow key={clip.id} clip={clip} selected={index === current} now={now} />
        ))}
        {found.length === 0 && (
          <p className="text-ink-muted pt-20 text-center">
            {clips.length === 0 ? "What you copy from now on appears here" : "Nothing you copied matches"}
          </p>
        )}
      </div>
      <ClipFooter empty={!clips.some(({ pinned }) => !pinned)} />
    </Panel>
  );
}

const LOOK_ICONS = { text: Type, link: Link, files: File };

function Thumbnail({ clip }: { clip: Clip }) {
  const element = useRef<HTMLSpanElement>(null);
  const [url, setUrl] = useState<string | null>(null);

  // Read when it scrolls into view, and let go of with the row.
  useEffect(() => {
    let current: string | null | undefined = null;
    const observer = new IntersectionObserver(([entry]) => {
      if (!entry?.isIntersecting) return;
      observer.disconnect();
      clipboard.picture(clip.id).then(
        (bytes) => {
          if (current === undefined) return;
          current = URL.createObjectURL(new Blob([bytes], { type: "image/png" }));
          setUrl(current);
        },
        (error: unknown) => console.warn("No picture for the clip", error),
      );
    });
    observer.observe(element.current!);
    return () => {
      observer.disconnect();
      if (current) URL.revokeObjectURL(current);
      current = undefined;
    };
  }, [clip.id]);

  return (
    <span ref={element} className="bg-tint/6 grid h-20 w-36 place-items-center overflow-hidden rounded-lg">
      {url && <img src={url} alt="" draggable={false} className="max-h-full max-w-full object-contain" />}
    </span>
  );
}

const ClipRow = memo(function ClipRow({ clip, selected, now }: { clip: Clip; selected: boolean; now: number }) {
  const element = useRef<HTMLDivElement>(null);
  const look = lookOf(clip);
  const text = describeClip(clip);
  const about = [clip.source, formatAge(clip.at, now)].filter(Boolean).join(" · ");
  const Icon = look === "color" || look === "image" ? null : LOOK_ICONS[look];

  useEffect(() => {
    if (selected) element.current?.scrollIntoView({ block: "nearest" });
  }, [selected]);

  const dragOut = useDragOut(clip.kind === "text" ? null : () => void dragClip(clip.id));

  const actions = [
    { label: "Copy without pasting", icon: Copy, run: () => pickClip(clip.id, false) },
    { label: clip.pinned ? "Unpin" : "Pin", icon: clip.pinned ? PinOff : Pin, run: () => pinClip(clip) },
    { label: "Remove", icon: Trash2, run: () => removeClip(clip.id) },
  ];

  return (
    <div
      ref={element}
      id={clipId(clip.id)}
      role="option"
      aria-selected={selected}
      aria-label={[text.slice(0, 200), clip.pinned && "pinned", about].filter(Boolean).join(", ")}
      className={`group/clip relative flex gap-3 rounded-xl px-3 py-2.5 transition-colors duration-100 ${
        selected ? "bg-tint/12" : "hover:bg-tint/7"
      }`}
      onPointerDown={(event) => event.preventDefault()}
      onMouseDown={(event) => event.preventDefault()}
      onClick={() => pickClip(clip.id, true)}
      {...dragOut}
    >
      <span className="mt-0.5 grid size-5 shrink-0 place-items-center">
        {look === "color" && (
          <span className="border-line size-4.5 rounded-md border" style={{ background: clip.text.trim() }} />
        )}
        {Icon && <Icon size={15} strokeWidth={1.75} className="text-ink-muted" />}
      </span>
      <div className="min-w-0 flex-1">
        {look === "image" ? (
          <Thumbnail clip={clip} />
        ) : (
          <div className="line-clamp-3 text-[13px] leading-[18px] break-words whitespace-pre-wrap">{text}</div>
        )}
        <div className="text-ink-muted mt-1 flex items-center gap-1.5 text-[11px]">
          {clip.pinned && <Pin size={11} className="text-accent" fill="currentColor" />}
          <span className="truncate">
            {[about, look === "image" && `${clip.width} × ${clip.height}`].filter(Boolean).join(" · ")}
          </span>
        </div>
      </div>
      <div
        className={`flex gap-0.5 ${selected ? "opacity-100" : "opacity-0 group-hover/clip:opacity-100"}`}
        onClick={(event) => event.stopPropagation()}
      >
        {actions.map(({ label, icon: Icon, run }) => (
          <button
            key={label}
            type="button"
            tabIndex={-1}
            aria-label={label}
            title={label}
            className="text-ink-muted hover:text-ink grid size-7 place-items-center rounded-md transition duration-100 hover:bg-tint/12 active:scale-90"
            onClick={run}
          >
            <Icon size={14} strokeWidth={1.75} />
          </button>
        ))}
      </div>
    </div>
  );
});

function ClipFooter({ empty }: { empty: boolean }) {
  const problem = useLauncherStore((state) => state.problem);
  return (
    <footer className="border-line flex h-13 shrink-0 items-center gap-1 border-t px-3">
      <p role="status" className={`min-w-0 flex-1 truncate px-2 text-[11px] ${problem ? "text-warning" : "text-ink-muted"}`}>
        {problem ?? "Enter pastes · Ctrl+Enter copies · Ctrl+P pins · Delete removes"}
      </p>
      <ShortcutButton name="clipboardShortcut" />
      <button
        type="button"
        disabled={empty}
        className="text-ink-muted enabled:hover:text-ink h-8 rounded-lg px-2.5 text-[11px] transition-colors duration-100 enabled:hover:bg-tint/8 disabled:opacity-40"
        onClick={clearClips}
      >
        Clear
      </button>
    </footer>
  );
}
