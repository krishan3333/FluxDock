import { CalendarDays, Check, Music2, Pause, Play, SkipBack, SkipForward } from "lucide-react";
import { useMemo } from "react";
import { useIslandStore } from "../../stores/islandStore";
import { openHub, useLauncherStore } from "../../stores/launcherStore";
import { useSystemStore } from "../../stores/systemStore";
import { useTodoStore } from "../../stores/todoStore";
import { useWeatherStore } from "../../stores/weatherStore";
import { useDockStore } from "../../stores/dockStore";
import type { Media } from "../../types/ipc";
import { formatTime } from "../../utils/clock";
import { formatDue, sortTodos } from "../../utils/reminders";
import { greeting, skyAt } from "../../utils/sky";
import { conditionName, degrees, usesFahrenheit } from "../../utils/weather";
import { IconButton } from "../common/IconButton";
import { weatherIcon } from "../widgets/icons";

/** The time of day, and beside it what is playing or what comes next. */
export function Hero({ now }: { now: Date }) {
  const media = useIslandStore((state) => state.media);
  return (
    <div className="grid h-35 shrink-0 grid-cols-[1fr_286px] gap-3 px-4 pt-4">
      <Sky now={now} />
      {media ? <NowPlaying media={media} /> : <Upcoming now={now} />}
    </div>
  );
}

function Sky({ now }: { now: Date }) {
  const region = useSystemStore((state) => state.region);
  const name = useLauncherStore((state) => state.userName.split(" ")[0]);
  const { colors, hills, orb, x, y, night } = skyAt(now);
  return (
    <section
      aria-label="Now"
      className="relative overflow-hidden rounded-[18px] text-white"
      style={{ background: `linear-gradient(${colors[0]}, ${colors[1]} 55%, ${colors[2]})` }}
    >
      <span
        className="absolute size-9 -translate-1/2 rounded-full"
        style={{ left: `${x}%`, top: `${y}%`, background: orb, boxShadow: `0 0 ${night ? 26 : 54}px ${night ? 4 : 14}px ${orb}66` }}
      />
      <svg aria-hidden viewBox="0 0 540 124" preserveAspectRatio="none" className="absolute inset-0 size-full">
        <path fill={hills[0]} d="M0 92Q80 62 170 84T330 74T470 82T540 70V124H0Z" />
        <path fill={hills[1]} d="M0 104Q110 78 220 100T420 92T540 96V124H0Z" />
        <path fill={hills[2]} d="M0 116Q140 98 270 112T540 108V124H0Z" />
      </svg>
      {/* Words stay readable in front of a bright sky. */}
      <div className="absolute inset-0 bg-linear-to-r from-black/45 via-black/15 to-black/10" />
      <div className="absolute inset-0 flex items-end justify-between gap-4 px-5 py-4">
        <div className="min-w-0">
          <div className="truncate text-[13px] font-semibold">
            {greeting(now)}
            {name && `, ${name}`}
          </div>
          <div className="text-[44px] leading-[50px] font-light tracking-tight tabular-nums">{formatTime(now, region)}</div>
          <div className="truncate text-[12px] text-white/85">
            {now.toLocaleDateString(region?.locale, { weekday: "long", day: "numeric", month: "long" })}
          </div>
        </div>
        <Weather />
      </div>
    </section>
  );
}

function Weather() {
  const place = useDockStore((state) => state.preferences.weatherPlace);
  const unit = useDockStore((state) => state.preferences.temperatureUnit);
  const region = useSystemStore((state) => state.region);
  const forecast = useWeatherStore((state) => state.view?.forecast);
  if (!place || !forecast) return null;
  const Icon = weatherIcon(forecast.code, forecast.day);
  return (
    <div className="shrink-0 text-right">
      <div className="flex items-center justify-end gap-2 text-[24px] leading-8 font-light tabular-nums">
        <Icon size={24} strokeWidth={1.5} />
        {degrees(forecast.temperature, usesFahrenheit(unit, region))}
      </div>
      <div className="max-w-40 truncate text-[11px] text-white/85">
        {conditionName(forecast.code)} · {place.name}
      </div>
    </div>
  );
}

function NowPlaying({ media }: { media: Media }) {
  const artwork = useIslandStore((state) => state.artwork);
  const controlMedia = useIslandStore((state) => state.controlMedia);
  return (
    <section aria-label="Now playing" className="relative overflow-hidden rounded-[18px] bg-[#1d1830] text-white">
      {artwork ? (
        <img src={artwork} alt="" draggable={false} className="absolute inset-0 size-full scale-110 object-cover blur-[22px]" />
      ) : (
        <div className="from-accent to-accent-2 absolute inset-0 bg-linear-to-br opacity-50" />
      )}
      <div className="absolute inset-0 bg-black/48" />
      <div className="absolute inset-0 flex items-center gap-3.5 p-3.5">
        <button
          type="button"
          aria-label="Open the music page"
          className="grid aspect-square h-full shrink-0 place-items-center overflow-hidden rounded-xl bg-white/12 shadow-lg shadow-black/35 transition-transform duration-150 hover:scale-[1.03]"
          onClick={() => openHub("music")}
        >
          {artwork ? (
            <img src={artwork} alt="" draggable={false} className="size-full object-cover" />
          ) : (
            <Music2 size={32} strokeWidth={1.5} />
          )}
        </button>
        <div className="flex min-w-0 flex-1 flex-col">
          <div className="line-clamp-2 text-[13.5px] leading-[18px] font-semibold">{media.title || "Unknown title"}</div>
          <div className="mt-0.5 truncate text-[11.5px] text-white/80">{media.artist}</div>
          <div className="mt-2 -ml-1.5 flex items-center gap-1">
            <IconButton icon={SkipBack} label="Previous track" size={16} filled disabled={!media.canPrevious} onClick={() => controlMedia("previous")} />
            <IconButton
              icon={media.playing ? Pause : Play}
              label={media.playing ? "Pause" : "Play"}
              size={16}
              filled
              disabled={!media.canToggle}
              className="size-9 bg-white text-[#17131f] enabled:hover:bg-white/85"
              onClick={() => controlMedia("toggle")}
            />
            <IconButton icon={SkipForward} label="Next track" size={16} filled disabled={!media.canNext} onClick={() => controlMedia("next")} />
          </div>
        </div>
      </div>
    </section>
  );
}

/** The next things to do, while nothing plays. */
function Upcoming({ now }: { now: Date }) {
  const items = useTodoStore((state) => state.items);
  const change = useTodoStore((state) => state.change);
  const region = useSystemStore((state) => state.region);
  const next = useMemo(() => sortTodos(items.filter(({ done }) => !done)).slice(0, 3), [items]);
  return (
    <section aria-label="To do" className="tile flex min-h-0 flex-col rounded-[18px] p-3.5">
      <h3 className="text-ink-muted mb-1 flex items-center gap-2 px-1 text-[11px] font-semibold">
        <CalendarDays size={14} strokeWidth={1.9} />
        To do
      </h3>
      {next.length === 0 ? (
        <p className="text-ink-muted flex flex-1 items-center px-1 leading-relaxed">
          Nothing to do. Type “todo call Sam at 5” to be reminded.
        </p>
      ) : (
        next.map((todo) => (
          <div key={todo.id} className="group/todo flex h-[26px] shrink-0 items-center gap-2.5 px-1">
            <button
              type="button"
              aria-label={`Done: ${todo.text}`}
              className="border-ink-muted hover:border-accent hover:bg-accent hover:text-on-accent grid size-4 shrink-0 place-items-center rounded-full border-[1.5px] text-transparent transition-colors duration-100"
              onClick={() => void change({ kind: "setDone", id: todo.id, done: true })}
            >
              <Check size={10} strokeWidth={3.5} />
            </button>
            <span className="min-w-0 flex-1 truncate">{todo.text}</span>
            {todo.due && <span className="text-ink-muted shrink-0 text-[11px]">{formatDue(todo.due, { now, region })}</span>}
          </div>
        ))
      )}
    </section>
  );
}
