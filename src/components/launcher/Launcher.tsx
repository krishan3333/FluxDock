import { Search, Settings2, UserRound } from "lucide-react";
import { motion, useIsPresent } from "motion/react";
import { type KeyboardEvent, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { useMotionTokens } from "../../hooks/useShape";
import { dock } from "../../services/dock";
import { refreshRegions, trackRegion } from "../../services/regions";
import { useDockStore } from "../../stores/dockStore";
import { closeLauncher, focusDock, launchFromLauncher, useLauncherStore } from "../../stores/launcherStore";
import type { LauncherApp } from "../../types/ipc";
import { search } from "../../utils/fuzzy";
import { type Direction, moveSelection } from "../../utils/grid";
import { AppTile, tileId } from "./AppTile";
import { ShortcutButton } from "./ShortcutButton";

const COLUMNS = 6;
const WIDTH = 640;
const HEIGHT = 528;
const RADIUS = 20;
/** Tiles built at a time. The rest follow when they are scrolled to. */
const BATCH = COLUMNS * 7;
const RESULTS = "launcher-results";
/** After this, tiles that appear are results, not part of the entrance. */
const ENTRANCE_MS = 700;

/** Above the dock, wherever that is. */
const PLACES = {
  left: { left: 12 },
  center: { left: `calc(50% - ${WIDTH / 2}px)` },
  right: { right: 12 },
};

interface Section {
  title: string;
  apps: LauncherApp[];
}

export function Launcher() {
  const element = useRef<HTMLElement>(null);
  const isPresent = useIsPresent();
  const { fade } = useMotionTokens();
  // Above its button when that is at the edge of the screen.
  const alignment = useDockStore(({ preferences: { places, alignment } }) =>
    places.left.includes("launcher") ? "left" : places.right.includes("launcher") ? "right" : alignment,
  );
  const { apps, recent, problem } = useLauncherStore(
    useShallow(({ apps, recent, problem }) => ({ apps, recent, problem })),
  );
  const docked = useDockStore((state) => state.apps);
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState(-1);
  const [entering, setEntering] = useState(true);
  const [batches, setBatches] = useState(1);
  const end = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const timer = setTimeout(() => setEntering(false), ENTRANCE_MS);
    return () => clearTimeout(timer);
  }, []);

  // Stops accepting the mouse as soon as it begins to close.
  useLayoutEffect(() => {
    if (!isPresent || !element.current) return;
    return trackRegion(element.current, { radius: RADIUS, blur: false });
  }, [isPresent]);

  const pinned = useMemo(
    () => docked.filter((app) => app.pinned).map(({ id, name }) => ({ id, name })),
    [docked],
  );
  const pinnedIds = useMemo(() => new Set(pinned.map(({ id }) => id)), [pinned]);

  const sections = useMemo<Section[]>(() => {
    if (!apps) return [];
    const known = new Map([...apps, ...pinned].map((app) => [app.id, app]));
    if (query.trim()) {
      return [{ title: "Results", apps: search(query, [...known.values()]) }];
    }
    return [
      { title: "Pinned", apps: pinned },
      { title: "Recent", apps: recent.flatMap((id) => known.get(id) ?? []).slice(0, COLUMNS) },
      { title: "All apps", apps },
    ].filter((section) => section.apps.length > 0);
  }, [apps, pinned, recent, query]);
  const entries = useMemo(() => sections.flatMap((section) => section.apps), [sections]);
  const current = Math.min(selected, entries.length - 1);
  // The keyboard may be ahead of the scrolling.
  const limit = Math.max(batches * BATCH, current + BATCH);
  const more = limit < entries.length;

  useEffect(() => {
    if (!more || !end.current) return;
    const observer = new IntersectionObserver(
      ([entry]) => entry?.isIntersecting && setBatches((count) => count + 1),
      { rootMargin: "300px" },
    );
    observer.observe(end.current);
    return () => observer.disconnect();
  }, [more, batches, query]);

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === "Escape") {
      event.stopPropagation();
      closeLauncher();
    } else if (event.key === "F6") {
      // Windows' own key for moving between parts of a program.
      event.preventDefault();
      event.stopPropagation();
      focusDock();
    } else if (event.key === "Enter") {
      const app = entries[current];
      if (app) void launchFromLauncher(app);
    } else if (event.key === "ArrowUp" || event.key === "ArrowDown" || (current >= 0 && !query && isSideways(event.key))) {
      event.preventDefault();
      setSelected(
        moveSelection(
          sections.map((section) => section.apps.length),
          COLUMNS,
          current,
          event.key as Direction,
        ),
      );
    }
  };

  let index = 0;
  return (
    <motion.section
      ref={element}
      role="dialog"
      aria-label="Launcher"
      data-launcher
      className="menu fixed z-20 flex flex-col overflow-hidden"
      style={{
        ...PLACES[alignment],
        width: WIDTH,
        height: HEIGHT,
        maxHeight: "calc(100% - var(--dock-top) - 24px)",
        bottom: "calc(var(--dock-top) + 12px)",
        borderRadius: RADIUS,
        originY: 1,
      }}
      initial={{ opacity: 0, scale: 0.96, y: 18 }}
      animate={{ opacity: 1, scale: 1, y: 0 }}
      exit={{ opacity: 0, scale: 0.98, y: 10, transition: fade }}
      onAnimationComplete={refreshRegions}
      onKeyDown={onKeyDown}
    >
      <label className="border-line flex h-14 shrink-0 items-center gap-3 border-b px-5">
        <Search size={18} strokeWidth={1.75} className="text-ink-muted shrink-0" />
        <input
          autoFocus
          type="text"
          role="combobox"
          aria-label="Search applications"
          aria-expanded
          aria-controls={RESULTS}
          aria-activedescendant={current >= 0 ? tileId(current) : undefined}
          autoComplete="off"
          spellCheck={false}
          placeholder="Search applications"
          value={query}
          className="placeholder:text-ink-muted min-w-0 flex-1 bg-transparent text-[15px] outline-none"
          onChange={(event) => {
            setQuery(event.target.value);
            setBatches(1);
            // The best match is ready to be opened.
            setSelected(event.target.value.trim() ? 0 : -1);
          }}
        />
      </label>

      <div
        id={RESULTS}
        role="listbox"
        aria-label="Applications"
        // Starts again from the top for every new search.
        key={query ? "results" : "all"}
        className="menu-scroll min-h-0 flex-1 overflow-y-auto px-3 pb-3"
      >
        {sections.map((section) => {
          if (index >= limit) return null;
          return (
            <div key={section.title} role="group" aria-label={section.title}>
              <div className="text-ink-muted px-2 pt-3 pb-1.5 text-[11px]">{section.title}</div>
              <div className="grid grid-cols-6 gap-1">
                {section.apps.map((app) => {
                  const position = index++;
                  if (position >= limit) return null;
                  return (
                    <AppTile
                      key={app.id}
                      app={app}
                      index={position}
                      total={entries.length}
                      selected={position === current}
                      pinned={pinnedIds.has(app.id)}
                      stagger={entering && !query}
                    />
                  );
                })}
              </div>
            </div>
          );
        })}
        {more && <div ref={end} />}
        {apps && entries.length === 0 && (
          <p className="text-ink-muted pt-16 text-center">No applications match “{query.trim()}”</p>
        )}
      </div>

      <Footer problem={problem} />
    </motion.section>
  );
}

const isSideways = (key: string) => key === "ArrowLeft" || key === "ArrowRight";

function Footer({ problem }: { problem: string | null }) {
  const userName = useLauncherStore((state) => state.userName);
  const picture = useLauncherStore((state) => state.picture);
  return (
    <footer className="border-line flex h-13 shrink-0 items-center gap-1 border-t px-3">
      <button
        type="button"
        aria-label={`${userName}, account settings`}
        className="flex h-9 min-w-0 items-center gap-2.5 rounded-lg pr-3 pl-1.5 transition-colors duration-100 hover:bg-tint/8"
        onClick={() => {
          closeLauncher(false);
          dock.openPage("account").catch((error: unknown) => {
            console.error("Could not open the account settings", error);
          });
        }}
      >
        {picture ? (
          <img src={picture} alt="" draggable={false} className="size-6 rounded-full object-cover" />
        ) : (
          <span className="bg-accent/25 text-accent grid size-6 place-items-center rounded-full">
            <UserRound size={14} />
          </span>
        )}
        <span className="truncate">{userName}</span>
      </button>
      <p role="status" className="text-warning min-w-0 flex-1 truncate px-2 text-center text-[11px]">
        {problem}
      </p>
      <ShortcutButton />
      <button
        type="button"
        aria-label="FluxDock settings"
        className="text-ink-muted hover:text-ink grid size-8 place-items-center rounded-lg transition-colors duration-100 hover:bg-tint/8"
        onClick={() => {
          closeLauncher(false);
          dock.openSettings().catch((error: unknown) => console.error("Could not open the settings", error));
        }}
      >
        <Settings2 size={16} strokeWidth={1.75} />
      </button>
    </footer>
  );
}
