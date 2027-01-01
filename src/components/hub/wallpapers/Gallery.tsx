import { CalendarSync, Check, Images } from "lucide-react";
import { useEffect, useRef } from "react";
import { usePreferences } from "../../../stores/settingsStore";
import { openSection, useWallpaperStore } from "../../../stores/wallpaperStore";
import type { Wallpaper, WallpaperSection } from "../../../types/ipc";
import { largeSide, sectionName, shownOn, wallpaperSize, wallpaperTitle, WALLPAPER_SECTIONS } from "../../../utils/wallpapers";
import { Switch } from "../../settings/controls";
import { Empty, HubButton, Problem } from "../parts";
import { ON_PICTURE, Picture } from "./Picture";

/** Keeps the page from jumping while the pictures are being looked for. */
const PLACEHOLDERS = 9;

const LARGE = { left: "col-span-2 row-span-2", right: "col-span-2 col-start-2 row-span-2" };

/** Today's pictures of a section. Asks for nothing before the user wants it to. */
export function Gallery({ onOpen }: { onOpen: (picture: Wallpaper, from: HTMLElement) => void }) {
  const [{ onlineWallpapers, dailyWallpaper }, change] = usePreferences();
  const section = useWallpaperStore((state) => state.section);
  const list = useWallpaperStore((state) => state.lists[section]);
  const problem = useWallpaperStore((state) => state.problem);

  useEffect(() => {
    if (onlineWallpapers) void openSection(useWallpaperStore.getState().section);
  }, [onlineWallpapers]);

  if (!onlineWallpapers) return <Offer onAccept={() => change({ onlineWallpapers: true })} />;
  return (
    <>
      <Sections section={section} />
      <Daily section={section} daily={dailyWallpaper} onChange={(dailyWallpaper) => change({ dailyWallpaper })} />
      {problem && !list && (
        <div className="grid justify-items-center gap-3 py-8 text-center">
          <Problem>{problem}</Problem>
          <HubButton onClick={() => void openSection(section)}>Try again</HubButton>
        </div>
      )}
      {(list || !problem) && (
        <ul
          key={section}
          aria-label={sectionName(section)}
          aria-busy={!list}
          className="grid auto-rows-[108px] grid-flow-row-dense grid-cols-3 gap-2.5"
        >
          {list
            ? list.map((picture, index) => (
                <Card key={picture.id} picture={picture} index={index} count={list.length} onOpen={onOpen} />
              ))
            : Array.from({ length: PLACEHOLDERS }, (_, index) => (
                <li
                  key={index}
                  className={`bg-tint/7 animate-pulse rounded-[16px] ${index === 0 ? LARGE.left : ""}`}
                />
              ))}
        </ul>
      )}
    </>
  );
}

function Offer({ onAccept }: { onAccept: () => void }) {
  return (
    <div className="tile px-6 py-7">
      <Empty icon={Images} title="Fresh pictures, every day">
        <p>Calm, Nature, Space, City and more, cut to fit your display.</p>
        <HubButton primary className="mt-4 mb-4" onClick={onAccept}>
          Turn on online wallpapers
        </HubButton>
      </Empty>
      <p className="text-ink-muted mx-auto max-w-[440px] text-center text-[11px] leading-relaxed">
        The pictures come from Wallhaven (only those marked safe for work), Bing, and Unsplash through Picsum. They see
        your IP address, which section or picture you open and the size of your display, and nothing else about you.
        Until you turn this on, none of them is asked for anything.
      </p>
    </div>
  );
}

function Sections({ section }: { section: WallpaperSection }) {
  const row = useRef<HTMLDivElement>(null);
  return (
    <div
      ref={row}
      role="radiogroup"
      aria-label="Section"
      className="mb-2.5 flex flex-wrap gap-1.5"
      onKeyDown={(event) => {
        const by = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
        if (!by) return;
        event.preventDefault();
        const index = WALLPAPER_SECTIONS.findIndex(({ value }) => value === section);
        const next = (index + by + WALLPAPER_SECTIONS.length) % WALLPAPER_SECTIONS.length;
        void openSection(WALLPAPER_SECTIONS[next]!.value);
        row.current?.querySelectorAll("button")[next]?.focus();
      }}
    >
      {WALLPAPER_SECTIONS.map(({ value, name, about }) => (
        <button
          key={value}
          type="button"
          role="radio"
          title={about}
          aria-checked={value === section}
          tabIndex={value === section ? 0 : -1}
          className={`h-8 rounded-full px-3 transition duration-150 active:scale-95 ${
            value === section
              ? "from-accent to-accent-2 text-on-accent bg-linear-to-br font-semibold"
              : "bg-tint/8 text-ink-muted hover:text-ink hover:bg-tint/13"
          }`}
          onClick={() => void openSection(value)}
        >
          {name}
        </button>
      ))}
    </div>
  );
}

interface DailyProps {
  section: WallpaperSection;
  daily: WallpaperSection | null;
  onChange: (daily: WallpaperSection | null) => void;
}

function Daily({ section, daily, onChange }: DailyProps) {
  return (
    <div className="tile mb-3 flex h-[52px] items-center gap-3 px-3.5">
      <span
        className={`grid size-8 shrink-0 place-items-center rounded-full transition-colors duration-200 ${
          daily ? "from-accent to-accent-2 text-on-accent bg-linear-to-br" : "bg-tint/10"
        }`}
      >
        <CalendarSync size={16} strokeWidth={1.9} />
      </span>
      <div className="min-w-0 flex-1">
        <div className="text-[13px] font-medium">New one every day</div>
        <div className="text-ink-muted truncate text-[11px]">
          {daily
            ? `From ${sectionName(daily)}, on every display`
            : `Puts up today’s picture from ${sectionName(section)}, and another each day`}
        </div>
      </div>
      {daily && daily !== section && (
        <HubButton className="h-7! px-3!" onClick={() => onChange(section)}>
          Use {sectionName(section)} instead
        </HubButton>
      )}
      <Switch label="New one every day" checked={daily !== null} onChange={(on) => onChange(on ? section : null)} />
    </div>
  );
}

interface CardProps {
  picture: Wallpaper;
  index: number;
  count: number;
  onOpen: (picture: Wallpaper, from: HTMLElement) => void;
}

function Card({ picture, index, count, onOpen }: CardProps) {
  const shown = useWallpaperStore((state) => shownOn(state.view, picture.id) !== "none");
  const side = largeSide(index, count);
  const title = wallpaperTitle(picture);
  const detail = picture.title || picture.service === "picsum" ? title : wallpaperSize(picture);
  return (
    <li className={`tile-enter ${side ? LARGE[side] : ""}`} style={{ animationDelay: `${Math.min(index, 12) * 22}ms` }}>
      <button
        type="button"
        data-picture={picture.id}
        aria-label={[title, wallpaperSize(picture), shown && "on your desktop"].filter(Boolean).join(", ")}
        className="group/picture relative block size-full overflow-hidden rounded-[16px] transition duration-200 active:scale-[0.98]"
        onClick={(event) => onOpen(picture, event.currentTarget)}
      >
        <Picture source={{ kind: "picture", id: picture.id, large: false }} version={picture.id} color={picture.color} />
        {shown && (
          <span className="bg-accent text-on-accent absolute top-2 right-2 grid size-6 place-items-center rounded-full">
            <Check size={14} strokeWidth={2.4} />
          </span>
        )}
        {detail && (
          <span
            className={`${ON_PICTURE} absolute bottom-2 left-2 max-w-[calc(100%-16px)] translate-y-1 truncate px-2.5 py-1 text-[11px] font-medium opacity-0 transition duration-200 group-hover/picture:translate-y-0 group-hover/picture:opacity-100 group-focus-visible/picture:translate-y-0 group-focus-visible/picture:opacity-100`}
          >
            {detail}
          </span>
        )}
      </button>
    </li>
  );
}
