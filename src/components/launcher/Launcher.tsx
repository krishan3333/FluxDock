import {
  ArrowLeft,
  ChevronRight,
  ClipboardList,
  Download,
  FileText,
  Image,
  LayoutGrid,
  type LucideIcon,
  Music,
  Settings2,
  UserRound,
} from "lucide-react";
import { type KeyboardEvent, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { dock } from "../../services/dock";
import { useDockStore } from "../../stores/dockStore";
import { useIslandStore } from "../../stores/islandStore";
import { runRow, showFile } from "../../stores/launcherActions";
import {
  closeLauncher,
  focusDock,
  launchFromLauncher,
  openHub,
  openLauncher,
  useLauncherStore,
} from "../../stores/launcherStore";
import { useSystemStore } from "../../stores/systemStore";
import { launcher } from "../../services/launcher";
import type { SystemPage } from "../../types/ipc";
import { useClock } from "../../hooks/useClock";
import { useFoundFiles, useRecentFiles } from "../../hooks/useFiles";
import { type Direction, moveSelection } from "../../utils/grid";
import { useDoubt } from "../../utils/confirm";
import { countOf, fileRow, findAll, indexOfKey, keyAt, type Row, type Section, withFiles } from "../../utils/palette";
import { ActionRow } from "./ActionRow";
import { AppTile, tileId } from "./AppTile";
import { Hero } from "./Hero";
import { Panel, SearchBox } from "./Panel";
import { PowerMenu } from "./PowerMenu";
import { ShortcutButton } from "./ShortcutButton";

/** As large as the hub, which may take its place. */
const WIDTH = 860;
const HEIGHT = 592;
/** Of the applications on the Start page, and of all others. */
const START_COLUMNS = 6;
const COLUMNS = 8;
/** Tiles built at a time. The rest follow when they are scrolled to. */
const BATCH = COLUMNS * 7;
const RESULTS = "launcher-results";
const RECENT_FILES = "Recent files";
const MOST_FILES = 5;
/** After this, tiles that appear are results, not part of the entrance. */
const ENTRANCE_MS = 700;

export function Launcher() {
  const { apps, recent, problem } = useLauncherStore(
    useShallow(({ apps, recent, problem }) => ({ apps, recent, problem })),
  );
  const docked = useDockStore((state) => state.apps);
  const keepsFiles = useDockStore((state) => state.preferences.recentFiles);
  const webSearch = useDockStore((state) => state.preferences.webSearch);
  const muted = useIslandStore((state) => state.volume?.muted ?? false);
  const awake = useIslandStore((state) => state.awake);
  const locale = useSystemStore((state) => state.region?.locale);
  const hour24 = useSystemStore((state) => state.region?.hour24);
  const now = useClock();
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState(-1);
  /** The entry that was gone to. It stays selected when others come before it. */
  const [picked, setPicked] = useState<string | null>(null);
  const doubt = useDoubt();
  /** The row that waits to be chosen a second time. */
  const [asking, setAsking] = useState<string | null>(null);
  const [entering, setEntering] = useState(true);
  const [batches, setBatches] = useState(1);
  const [showsAll, setShowsAll] = useState(false);
  const [fresh, setFresh] = useState<string[]>([]);
  const found = useFoundFiles(query);
  const recentFiles = useRecentFiles();
  /** Nothing is searched for, and not every application is listed. */
  const start = !query.trim() && !showsAll;
  const end = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const timer = setTimeout(() => setEntering(false), ENTRANCE_MS);
    return () => clearTimeout(timer);
  }, []);

  useEffect(() => {
    let current = true;
    launcher
      .newApps()
      .then((ids) => current && setFresh(ids))
      .catch((error: unknown) => console.error("Could not find out what is new", error));
    return () => {
      current = false;
    };
    // Again once it is known what is installed.
  }, [apps]);

  const pinned = useMemo(
    () => docked.filter((app) => app.pinned).map(({ id, name }) => ({ id, name })),
    [docked],
  );
  const pinnedIds = useMemo(() => new Set(pinned.map(({ id }) => id)), [pinned]);

  const sections = useMemo<Section[]>(() => {
    if (!apps) return [];
    const known = new Map([...apps, ...pinned].map((app) => [app.id, app]));
    if (query.trim()) {
      const all = findAll({ query, apps: [...known.values()], docked, muted, awake, webSearch, locale, hour24, now: new Date() });
      return withFiles(all, found);
    }
    const some = (ids: readonly string[]) => ids.flatMap((id) => known.get(id) ?? []).slice(0, START_COLUMNS);
    const all: Section[] = showsAll
      ? [{ kind: "apps", title: "All apps", apps }]
      : [
          { kind: "apps", title: "Pinned", apps: pinned },
          { kind: "apps", title: "Recently added", apps: some(fresh) },
          { kind: "apps", title: "Recently used", apps: some(recent) },
          { kind: "rows", title: RECENT_FILES, rows: recentFiles.slice(0, MOST_FILES).map(fileRow) },
        ];
    return all.filter((section) => countOf(section) > 0);
  }, [apps, pinned, recent, query, docked, muted, awake, webSearch, locale, hour24, now, found, showsAll, fresh, recentFiles]);
  const columns = start ? START_COLUMNS : COLUMNS;
  const total = sections.reduce((sum, section) => sum + countOf(section), 0);
  const at = picked === null ? -1 : indexOfKey(sections, picked);
  const current = at >= 0 ? at : Math.min(selected, total - 1);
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
  }, [more, batches, query, showsAll]);

  const choose = useCallback(
    (row: Row) => {
      if (row.confirm && asking !== row.id) {
        doubt.ask();
        return setAsking(row.id);
      }
      if (row.confirm && doubt.isTooSoon()) return;
      setAsking(null);
      void runRow(row);
    },
    [asking, doubt],
  );

  const open = (elevated: boolean, inFolder: boolean) => {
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
        if (row?.action.kind === "file" && inFolder) void showFile(row.action.id);
        else if (row) choose(row);
      }
      return;
    }
  };

  const showAll = (showsAll: boolean) => {
    setShowsAll(showsAll);
    setSelected(-1);
    setPicked(null);
    setBatches(1);
    document.querySelector<HTMLElement>(`[aria-controls="${RESULTS}"]`)?.focus();
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === "Escape") {
      event.stopPropagation();
      if (asking) setAsking(null);
      else if (showsAll && !query) showAll(false);
      else closeLauncher();
    } else if (event.key === "F6") {
      // Windows' own key for moving between parts of a program.
      event.preventDefault();
      event.stopPropagation();
      focusDock();
    } else if (event.key === "Enter") {
      // The buttons around the results have a use of their own for it. A key
      // that is held down must not answer the question it has just raised.
      if (event.target instanceof HTMLInputElement && !event.repeat) open(event.ctrlKey && event.shiftKey, event.ctrlKey && !event.shiftKey);
    } else if (event.key === "ArrowUp" || event.key === "ArrowDown" || (current >= 0 && !query && isSideways(event.key))) {
      event.preventDefault();
      setAsking(null);
      const next = moveSelection(
        sections.map((section) => ({ count: countOf(section), columns: section.kind === "apps" ? columns : 1 })),
        current,
        event.key as Direction,
      );
      setSelected(next);
      setPicked(keyAt(sections, next));
    }
  };

  let index = 0;
  const draw = (section: Section) => {
    if (index >= limit) return null;
    const stacked = start && section.title === RECENT_FILES;
    return (
      <div key={section.title} role="group" aria-label={section.title} className="mb-1">
        <div className={`text-ink-muted flex items-center px-2 text-[11px] font-semibold ${start ? "h-7" : "h-8"}`}>
          {section.title}
        </div>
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
                stacked={stacked}
                onChoose={choose}
              />
            );
          })
        ) : (
          <div className={`grid gap-1 ${start ? "grid-cols-6" : "grid-cols-8"}`}>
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
                  compact={start}
                />
              );
            })}
          </div>
        )}
      </div>
    );
  };
  // Drawn in this order, which is the one they are numbered in.
  const main = sections.filter(({ title }) => !start || title !== RECENT_FILES).map(draw);
  const aside = start ? sections.filter(({ title }) => title === RECENT_FILES).map(draw) : null;

  return (
    <Panel label="Launcher" width={WIDTH} height={HEIGHT} onKeyDown={onKeyDown}>
      <SearchBox
        label="Search apps, files, windows and settings, or type a sum"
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
          setPicked(null);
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

      {start && <Hero now={now} />}

      <div
        id={RESULTS}
        role="listbox"
        aria-label="Results"
        // Starts again from the top for every new search.
        key={query ? "results" : showsAll ? "all" : "start"}
        className={start ? "grid min-h-0 flex-1 grid-cols-[1fr_286px] gap-3 px-4 pt-2" : "menu-scroll min-h-0 flex-1 overflow-y-auto px-4 pt-1 pb-3"}
      >
        {start ? (
          <>
            <div className="menu-scroll relative min-h-0 overflow-y-auto pb-3">
              <AllButton icon={ChevronRight} name="All apps" onClick={() => showAll(true)} />
              {main}
            </div>
            <div className="flex min-h-0 flex-col pb-3">
              <div className="min-h-0 flex-1 overflow-hidden">
                {aside?.length ? aside : keepsFiles && <p className="text-ink-muted px-2 pt-2 leading-relaxed">Files you open will be listed here.</p>}
              </div>
              <Folders />
            </div>
          </>
        ) : (
          <div className="relative">
            {!query && <AllButton icon={ArrowLeft} name="Start" onClick={() => showAll(false)} />}
            {main}
          </div>
        )}
        {more && !start && <div ref={end} />}
      </div>

      <Footer problem={problem} />
    </Panel>
  );
}

function AllButton({ icon: Icon, name, onClick }: { icon: LucideIcon; name: string; onClick: () => void }) {
  return (
    <button
      type="button"
      className="absolute top-0.5 right-1 z-1 flex h-6 items-center gap-1 rounded-full bg-tint/8 px-2.5 text-[11px] font-semibold transition-colors duration-100 hover:bg-tint/14"
      onClick={onClick}
    >
      {Icon === ArrowLeft && <Icon size={12} strokeWidth={2.2} />}
      {name}
      {Icon !== ArrowLeft && <Icon size={12} strokeWidth={2.2} />}
    </button>
  );
}

const FOLDERS: { page: SystemPage; name: string; icon: LucideIcon }[] = [
  { page: "documents", name: "Documents", icon: FileText },
  { page: "downloads", name: "Downloads", icon: Download },
  { page: "pictures", name: "Pictures", icon: Image },
  { page: "music", name: "Music", icon: Music },
];

function Folders() {
  return (
    <div role="group" aria-label="Folders" className="tile mt-2 grid shrink-0 grid-cols-4 p-1">
      {FOLDERS.map(({ page, name, icon: Icon }) => (
        <button
          key={page}
          type="button"
          className="text-ink-muted hover:text-ink flex h-13 flex-col items-center justify-center gap-1 rounded-xl text-[10.5px] transition duration-100 hover:bg-tint/8 active:scale-95"
          onClick={() => void runRow({ id: page, title: name, hint: "", action: { kind: "page", page } })}
        >
          <Icon size={18} strokeWidth={1.75} className="text-accent" />
          {name}
        </button>
      ))}
    </div>
  );
}

const isSideways = (key: string) => key === "ArrowLeft" || key === "ArrowRight";

function Footer({ problem }: { problem: string | null }) {
  const userName = useLauncherStore((state) => state.userName);
  const picture = useLauncherStore((state) => state.picture);
  const shortcutReady = useLauncherStore((state) => state.shortcutReady);
  const [power, setPower] = useState(false);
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
      {!power && (
        <>
          <p role="status" className="text-warning min-w-0 flex-1 truncate px-2 text-center text-[11px]">
            {problem}
          </p>
          {/* Otherwise it is in the settings, and only needed once. */}
          {!shortcutReady && <ShortcutButton />}
          <button
            type="button"
            aria-label="Hub"
            title="Hub"
            className="text-ink-muted hover:text-ink grid size-9 place-items-center rounded-full transition-colors duration-100 hover:bg-tint/8"
            onClick={() => openHub()}
          >
            <LayoutGrid size={16} strokeWidth={1.9} />
          </button>
          <button
            type="button"
            aria-label="FluxDock settings"
            className="text-ink-muted hover:text-ink grid size-9 place-items-center rounded-full transition-colors duration-100 hover:bg-tint/8"
            onClick={() => {
              closeLauncher(false);
              dock.openSettings().catch((error: unknown) => console.error("Could not open the settings", error));
            }}
          >
            <Settings2 size={16} strokeWidth={1.75} />
          </button>
        </>
      )}
      <PowerMenu open={power} onOpen={setPower} />
    </footer>
  );
}
