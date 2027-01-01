import { type KeyboardEvent, type PointerEvent, useId, useRef, useState } from "react";
import { useOnScreen } from "../../hooks/useAutoHide";
import { useSecondTick } from "../../hooks/useSecondTick";
import { useIslandStore } from "../../stores/islandStore";
import type { Media } from "../../types/ipc";
import { formatClock, positionAt } from "../../utils/island";

const KEY_STEP_MS = 5000;
/** How long one wave is, in pixels; also in `styles/index.css`. */
const WAVE = 24;

interface SeekBarProps {
  media: Media;
  duration: number;
  height: number;
  /** Puts the times under the line instead of beside it. */
  tall?: boolean;
}

/** How far a song is, which can be dragged if the player lets others do that. */
export function SeekBar({ media, duration, height, tall = false }: SeekBarProps) {
  const mediaAt = useIslandStore((state) => state.mediaAt);
  const seek = useIslandStore((state) => state.seek);
  const moving = useOnScreen() && media.playing;
  const track = useRef<HTMLDivElement>(null);
  /** Where the thumb is held, in milliseconds. */
  const [held, setHeld] = useState<number | null>(null);
  const pattern = useId();
  useSecondTick(media.playing, mediaAt - media.positionMs);
  const position = held ?? positionAt(media, performance.now() - mediaAt);
  const played = Math.min(100, (position / duration) * 100);
  const { canSeek } = media;

  const pointed = (event: PointerEvent) => {
    const box = track.current!.getBoundingClientRect();
    return Math.max(0, Math.min(1, (event.clientX - box.left) / box.width)) * duration;
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const to = {
      ArrowRight: position + KEY_STEP_MS,
      ArrowUp: position + KEY_STEP_MS,
      ArrowLeft: position - KEY_STEP_MS,
      ArrowDown: position - KEY_STEP_MS,
      Home: 0,
    }[event.key];
    if (to === undefined) return;
    event.preventDefault();
    seek(to);
  };

  const now = <span className={tall ? "" : "shrink-0"}>{formatClock(position / 1000)}</span>;
  const end = <span className={tall ? "" : "shrink-0"}>{formatClock(duration / 1000)}</span>;
  const line = (
    <div
      role={canSeek ? "slider" : "progressbar"}
      tabIndex={canSeek ? 0 : undefined}
      aria-label="Playback position"
      aria-valuemin={0}
      aria-valuemax={Math.round(duration / 1000)}
      aria-valuenow={Math.round(position / 1000)}
      aria-valuetext={`${formatClock(position / 1000)} of ${formatClock(duration / 1000)}`}
      className="group/seek relative flex min-w-0 flex-1 touch-none items-center rounded-full"
      style={{ height }}
      onKeyDown={canSeek ? onKeyDown : undefined}
      onPointerDown={(event) => {
        if (!canSeek || event.button !== 0) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        setHeld(pointed(event));
      }}
      onPointerMove={(event) => held !== null && setHeld(pointed(event))}
      onPointerUp={(event) => {
        if (held !== null) seek(pointed(event));
        setHeld(null);
      }}
      onPointerCancel={() => setHeld(null)}
      onLostPointerCapture={() => setHeld(null)}
    >
      <div ref={track} className="relative h-3 w-full">
        <div
          className="absolute top-1/2 right-0 h-[3px] -translate-y-1/2 rounded-full bg-tint/18"
          style={{ left: `calc(${played}% + 5px)` }}
        />
        {/* Waves while it plays, and a straight line while it does not. */}
        <div className="text-accent absolute inset-y-0 left-0 overflow-hidden" style={{ width: `${played}%` }}>
          <svg
            aria-hidden="true"
            data-moving={moving || undefined}
            className={`wave absolute inset-y-0 left-0 h-full transition-opacity duration-300 ${media.playing ? "" : "opacity-0"}`}
            style={{ width: `calc(100% + ${WAVE}px)` }}
          >
            <pattern id={pattern} width={WAVE} height={12} patternUnits="userSpaceOnUse">
              <path
                d={`M${-WAVE / 2} 6q${WAVE / 4}-6 ${WAVE / 2} 0t${WAVE / 2} 0 ${WAVE / 2} 0 ${WAVE / 2} 0`}
                fill="none"
                stroke="currentColor"
                strokeWidth={2.6}
              />
            </pattern>
            <rect width="100%" height="100%" fill={`url(#${pattern})`} />
          </svg>
          <div
            className={`bg-accent absolute top-1/2 left-0 h-[3px] w-full -translate-y-1/2 rounded-full transition-opacity duration-300 ${
              media.playing ? "opacity-0" : ""
            }`}
          />
        </div>
        <div
          className={`bg-accent absolute top-1/2 h-3 w-1 -translate-1/2 rounded-full transition-transform duration-150 ${
            canSeek ? "group-hover/seek:scale-x-150 group-hover/seek:scale-y-125" : ""
          } ${held !== null ? "scale-x-150 scale-y-125" : ""}`}
          style={{ left: `${played}%` }}
        />
      </div>
    </div>
  );
  if (!tall) {
    return (
      <div className="text-ink-muted flex shrink-0 items-center gap-2.5 text-[11px] tabular-nums" style={{ height }}>
        {now}
        {line}
        {end}
      </div>
    );
  }
  return (
    <div>
      {line}
      <div className="text-ink-muted flex justify-between text-[11px] leading-4 tabular-nums">
        {now}
        {end}
      </div>
    </div>
  );
}
