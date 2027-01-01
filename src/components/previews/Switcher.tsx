import { X } from "lucide-react";
import { useIsPresent } from "motion/react";
import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import { useLivePictures, usePictureSizes } from "../../hooks/useLivePictures";
import { useDockStore } from "../../stores/dockStore";
import { closeLauncher } from "../../stores/launcherStore";
import { chooseWindow, closeChosen, stepWindow, switchToChosen, useSwitcherStore } from "../../stores/switcherStore";
import { layoutSwitcher, SWITCHER_GAP, SWITCHER_PADDING } from "../../utils/switcher";
import { shortcutFrom } from "../../utils/shortcut";
import { AppImage } from "../common/AppImage";
import { Panel } from "../launcher/Panel";

/** The dock and the space around the panel. */
const AROUND = 120;
/** The panel has grown to its full size by then. */
const STILL_MS = 260;

/** Every open window, live, to choose from with the keys still held. */
export function Switcher() {
  const windows = useSwitcherStore((state) => state.windows);
  const index = useSwitcherStore((state) => state.index);
  const shortcut = useDockStore((state) => state.preferences.switcherShortcut);
  const sizes = usePictureSizes(windows.map(({ handle }) => handle));
  const grid = useRef<HTMLDivElement>(null);
  const isPresent = useIsPresent();
  const [still, setStill] = useState(false);
  const layout = layoutSwitcher(
    windows.map(({ handle }) => sizes.get(handle) ?? null),
    { width: Math.min(window.innerWidth - 48, 1320), height: window.innerHeight - AROUND },
  );
  // Those that do not fit are still reached with the keys: the list moves on.
  const first = Math.max(0, index - layout.shown + 1);
  const shown = windows.slice(first, first + layout.shown);

  useEffect(() => {
    grid.current?.focus();
    const timer = setTimeout(() => setStill(true), STILL_MS);
    return () => clearTimeout(timer);
  }, []);

  useLivePictures(grid, still && isPresent, JSON.stringify([first, layout.columns, layout.card, [...sizes]]));

  const onKeyDown = (event: KeyboardEvent) => {
    const keys = shortcutFrom(event.nativeEvent);
    const by = {
      ArrowRight: 1,
      ArrowLeft: -1,
      ArrowDown: layout.columns,
      ArrowUp: -layout.columns,
      Tab: event.shiftKey ? -1 : 1,
    }[event.key];
    if (by) stepWindow(by);
    // The same keys with Shift go back, as with Alt+Tab.
    else if (event.shiftKey && keys?.replace("Shift+", "") === shortcut) stepWindow(-1);
    else if (event.key === "Enter") void switchToChosen();
    else if (event.key === "Delete") closeChosen();
    else if (event.key === "Escape") closeLauncher();
    else return;
    event.preventDefault();
    event.stopPropagation();
  };

  const rows = Math.ceil(shown.length / layout.columns);
  const along = (count: number, size: number) => count * size + (count - 1) * SWITCHER_GAP + SWITCHER_PADDING * 2;
  return (
    <Panel
      label="Switch windows"
      centered
      width={along(layout.columns, layout.card.width)}
      height={along(rows, layout.card.height)}
      onKeyDown={onKeyDown}
    >
      <div
        ref={grid}
        role="listbox"
        aria-label="Open windows"
        aria-activedescendant={`switcher-${windows[index]?.handle}`}
        tabIndex={0}
        className="flex flex-wrap justify-center outline-none"
        style={{ gap: SWITCHER_GAP, padding: SWITCHER_PADDING }}
      >
        {shown.map((item, position) => {
          const place = first + position;
          const selected = place === index;
          const picture = layout.pictures[place]!;
          const live = !!sizes.get(item.handle);
          return (
            <div
              key={item.handle}
              id={`switcher-${item.handle}`}
              role="option"
              aria-selected={selected}
              aria-label={`${item.title}, ${item.appName}`}
              className={`group/card relative flex flex-col rounded-xl p-1.5 transition-colors duration-100 ${
                selected ? "bg-accent/22 ring-accent ring-2" : "hover:bg-tint/7"
              }`}
              style={layout.card}
              onClick={() => {
                chooseWindow(place);
                void switchToChosen();
              }}
            >
              <div className="flex h-7 shrink-0 items-center gap-2 px-1.5">
                <AppImage id={item.appId} size={16} />
                <span className="min-w-0 flex-1 truncate text-[11.5px]">{item.title}</span>
                <button
                  type="button"
                  tabIndex={-1}
                  aria-label={`Close ${item.title}`}
                  className={`text-ink-muted hover:text-ink grid size-5 place-items-center rounded-md hover:bg-tint/12 ${
                    selected ? "" : "opacity-0 group-hover/card:opacity-100"
                  }`}
                  onClick={(event) => {
                    event.stopPropagation();
                    chooseWindow(place);
                    closeChosen();
                  }}
                >
                  <X size={12} />
                </button>
              </div>
              <div className="grid min-h-0 flex-1 place-items-center">
                {live ? (
                  <div data-picture={item.handle} className="rounded-[4px] bg-tint/5" style={picture} />
                ) : (
                  <div className="flex flex-col items-center gap-2">
                    <AppImage id={item.appId} size={40} />
                    {item.minimized && <span className="text-ink-muted text-[11px]">Minimised</span>}
                  </div>
                )}
              </div>
            </div>
          );
        })}
      </div>
    </Panel>
  );
}
