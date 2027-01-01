import { Pin, PinOff } from "lucide-react";
import { memo, useEffect, useRef, useState } from "react";
import { dock } from "../../services/dock";
import { launchFromLauncher } from "../../stores/launcherStore";
import type { LauncherApp } from "../../types/ipc";
import { AppImage } from "../common/AppImage";

/** Only this many tiles, about one screenful, arrive one after the other. */
const STAGGERED = 30;

interface AppTileProps {
  app: LauncherApp;
  index: number;
  /** Including the ones that are not built yet. */
  total: number;
  selected: boolean;
  pinned: boolean;
  stagger: boolean;
  compact?: boolean;
}

export const tileId = (index: number) => `launcher-app-${index}`;

export const AppTile = memo(function AppTile({ app, index, total, selected, pinned, stagger, compact }: AppTileProps) {
  const element = useRef<HTMLDivElement>(null);
  const [seen, setSeen] = useState(false);

  // Icons are extracted as they scroll into view, not all at once.
  useEffect(() => {
    if (!element.current) return;
    const observer = new IntersectionObserver(
      ([entry]) => {
        if (!entry?.isIntersecting) return;
        setSeen(true);
        observer.disconnect();
      },
      { rootMargin: "120px" },
    );
    observer.observe(element.current);
    return () => observer.disconnect();
  }, []);

  // Most tiles are never scrolled to, so they stay empty until then.
  const shown = seen || selected;

  useEffect(() => {
    if (selected) element.current?.scrollIntoView({ block: "nearest" });
  }, [selected]);

  return (
    <div
      ref={element}
      id={tileId(index)}
      role="option"
      aria-selected={selected}
      aria-posinset={index + 1}
      aria-setsize={total}
      aria-label={app.name}
      className={`group/tile relative flex scroll-my-9 flex-col items-center rounded-xl px-1.5 transition-colors duration-100 active:bg-tint/12 ${compact ? "h-[78px] gap-1.5 pt-2" : "h-24 gap-2 pt-3"} ${
        selected ? "bg-tint/12" : "hover:bg-tint/7"
      } ${stagger && index < STAGGERED ? "tile-enter" : ""}`}
      style={{ animationDelay: `${index * 9}ms` }}
      // Keeps the text cursor in the search box.
      onPointerDown={(event) => event.preventDefault()}
      onMouseDown={(event) => event.preventDefault()}
      onClick={() => void launchFromLauncher(app)}
    >
      {shown && (
        <>
          <AppImage id={app.id} size={36} />
          <span className="line-clamp-2 w-full text-center text-[11px] leading-[14px] break-words">
            {app.name}
          </span>
          <button
            type="button"
            tabIndex={-1}
            aria-label={pinned ? `Unpin ${app.name}` : `Pin ${app.name}`}
            className={`text-ink-muted hover:text-ink absolute top-1 right-1 grid size-6 place-items-center rounded-md transition duration-100 hover:bg-tint/12 active:scale-90 ${
              selected ? "opacity-100" : "opacity-0 group-hover/tile:opacity-100"
            }`}
            onClick={(event) => {
              event.stopPropagation();
              dock.setPinned(app.id, !pinned).catch((error: unknown) => {
                console.error("Could not change the pin", error);
              });
            }}
          >
            {pinned ? <PinOff size={13} /> : <Pin size={13} />}
          </button>
        </>
      )}
    </div>
  );
});
