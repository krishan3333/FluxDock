import { ClipboardList, Settings2, UserRound } from "lucide-react";
import { type KeyboardEvent, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { dock } from "../../services/dock";
import { useDockStore } from "../../stores/dockStore";
import { useIslandStore } from "../../stores/islandStore";
import { runRow } from "../../stores/launcherActions";
import {
  closeLauncher,
  focusDock,
  launchFromLauncher,
  openLauncher,
  useLauncherStore,
} from "../../stores/launcherStore";
import { useSystemStore } from "../../stores/systemStore";
import { useClock } from "../../hooks/useClock";
import { type Direction, moveSelection } from "../../utils/grid";
import { countOf, findAll, type Row, type Section } from "../../utils/palette";
import { ActionRow } from "./ActionRow";
import { AppTile, tileId } from "./AppTile";
import { Panel, SearchBox } from "./Panel";
import { ShortcutButton } from "./ShortcutButton";

const COLUMNS = 6;
/** Tiles built at a time. The rest follow when they are scrolled to. */
const BATCH = COLUMNS * 7;
const RESULTS = "launcher-results";
/** After this, tiles that appear are results, not part of the entrance. */
const ENTRANCE_MS = 700;

export function Launcher() {
  const { apps, recent, problem } = useLauncherStore(
    useShallow(({ apps, recent, problem }) => ({ apps, recent, problem })),
  );
  const docked = useDockStore((state) => state.apps);
  const webSearch = useDockStore((state) => state.preferences.webSearch);
  const muted = useIslandStore((state) => state.volume?.muted ?? false);
  const awake = useIslandStore((state) => state.awake);
  const locale = useSystemStore((state) => state.region?.locale);
  const hour24 = useSystemStore((state) => state.region?.hour24);
  const now = useClock();
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState(-1);
  /** The row that waits to be chosen a second time. */
  const [asking, setAsking] = useState<string | null>(null);
  const [entering, setEntering] = useState(true);
  const [batches, setBatches] = useState(1);
  const end = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const timer = setTimeout(() => setEntering(false), ENTRANCE_MS);
    return () => clearTimeout(timer);
  }, []);

  const pinned = useMemo(
    () => docked.filter((app) => app.pinned).map(({ id, name }) => ({ id, name })),
    [docked],
  );
  const pinnedIds = useMemo(() => new Set(pinned.map(({ id }) => id)), [pinned]);

  const sections = useMemo<Section[]>(() => {
    if (!apps) return [];
    const known = new Map([...apps, ...pinned].map((app) => [app.id, app]));
    if (query.trim()) {
      return findAll({ query, apps: [...known.values()], docked, muted, awake, webSearch, locale, hour24, now: new Date() });
    }
    const all: Section[] = [
      { kind: "apps", title: "Pinned", apps: pinned },
      { kind: "apps", title: "Recent", apps: recent.flatMap((id) => known.get(id) ?? []).slice(0, COLUMNS) },
      { kind: "apps", title: "All apps", apps },
    ];
    return all.filter((section) => countOf(section) > 0);
  }, [apps, pinned, recent, query, docked, muted, awake, webSearch, locale, hour24, now]);
  const total = sections.reduce((sum, section) => sum + countOf(section), 0);
  const current = Math.min(selected, total - 1);
  // The keyboard may be ahead of the scrolling.
  const limit = Math.max(batches * BATCH, current + BATCH);
  const more = limit < total;

  useEffect(() => {
    if (!more || !end.current) return;
    const observer = new IntersectionObserver(
      ([entry]) => entry?.isIntersecting && setBatches((count) => count + 1),
      { rootMargin: "300px" },
    );
    observer.observe(end.current);
    return () => observer.disconnect();
  }, [more, batches, query]);

  const choose = useCallback(
    (row: Row) => {
      if (row.confirm && asking !== row.id) return setAsking(row.id);
      setAsking(null);
      void runRow(row);
    },
    [asking],
  );

  const open = (elevated: boolean) => {
    let index = current;
    if (index < 0) return;
    for (const section of sections) {
      const count = countOf(section);
      if (index >= count) {
        index -= count;
        continue;
      }
      if (section.kind === "apps") {
        const app = section.apps[index];
        if (app) void launchFromLauncher(app, elevated);
      } else {
        const row = section.rows[index];
        if (row) choose(row);
      }
      return;
    }
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === "Escape") {
      event.stopPropagation();
      if (asking) setAsking(null);
      else closeLauncher();
    } else if (event.key === "F6") {
      // Windows' own key for moving between parts of a program.
      event.preventDefault();
      event.stopPropagation();
      focusDock();
    } else if (event.key === "Enter") {
      // The buttons around the results have a use of their own for it. A key
      // that is held down must not answer the question it has just raised.
      if (event.target instanceof HTMLInputElement && !event.repeat) open(event.ctrlKey && event.shiftKey);
    } else if (event.key === "ArrowUp" || event.key === "ArrowDown" || (current >= 0 && !query && isSideways(event.key))) {
      event.preventDefault();
      setAsking(null);
      setSelected(
        moveSelection(
          sections.map((section) => ({ count: countOf(section), columns: section.kind === "apps" ? COLUMNS : 1 })),
          current,
          event.key as Direction,
        ),
      );
    }
  };

  let index = 0;
  return (
    <Panel label="Launcher" onKeyDown={onKeyDown}>
      <SearchBox
        label="Search apps, windows and settings, or type a sum"
        list={RESULTS}
        active={current >= 0 ? tileId(current) : undefined}
        value={query}
        onChange={(event) => {
          setQuery(event.target.value);
          useLauncherStore.setState({ problem: null });
          setBatches(1);
          setAsking(null);
          // The best match is ready to be opened.
          setSelected(event.target.value.trim() ? 0 : -1);
        }}
      >
        <button
          type="button"
          aria-label="Clipboard history"
          title="Clipboard history"
          className="text-ink-muted hover:text-ink grid size-8 shrink-0 place-items-center rounded-lg transition-colors duration-100 hover:bg-tint/8"
          onClick={() => openLauncher("clipboard")}
        >
          <ClipboardList size={16} strokeWidth={1.75} />
        </button>
      </SearchBox>

      <div
        id={RESULTS}
        role="listbox"
        aria-label="Results"
        // Starts again from the top for every new search.
        key={query ? "results" : "all"}
        className="menu-scroll min-h-0 flex-1 overflow-y-auto px-3 pb-3"
      >
        {sections.map((section) => {
          if (index >= limit) return null;
          return (
            <div key={section.title} role="group" aria-label={section.title}>
              <div className="text-ink-muted px-2 pt-3 pb-1.5 text-[11px]">{section.title}</div>
              {section.kind === "rows" ? (
                section.rows.map((row) => {
                  const position = index++;
                  return (
                    <ActionRow
                      key={row.id}
                      row={row}
                      index={position}
                      total={total}
                      selected={position === current}
                      asking={asking === row.id}
                      onChoose={choose}
                    />
                  );
                })
              ) : (
                <div className="grid grid-cols-6 gap-1">
                  {section.apps.map((app) => {
                    const position = index++;
                    if (position >= limit) return null;
                    return (
                      <AppTile
                        key={app.id}
                        app={app}
                        index={position}
                        total={total}
                        selected={position === current}
                        pinned={pinnedIds.has(app.id)}
                        stagger={entering && !query}
                      />
                    );
                  })}
                </div>
              )}
            </div>
          );
        })}
        {more && <div ref={end} />}
      </div>

      <Footer problem={problem} />
    </Panel>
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
