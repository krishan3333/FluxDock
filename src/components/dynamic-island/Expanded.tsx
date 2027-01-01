import {
  BellRing,
  Camera,
  Mic,
  Minus,
  Pause,
  Play,
  Plus,
  RotateCcw,
  SkipBack,
  SkipForward,
  Timer,
  X,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useCountdown } from "../../hooks/useCountdown";
import { useDockStore } from "../../stores/dockStore";
import { useIslandStore } from "../../stores/islandStore";
import type { Media } from "../../types/ipc";
import {
  describeUse,
  EXPANDED_PADDING,
  IN_USE_HEIGHT,
  PROGRESS_HEIGHT,
  SECTION_GAP,
  TIMER_HEIGHT,
  TRACK_HEIGHT,
  TRANSPORT_HEIGHT,
  VOLUME_HEIGHT,
} from "../../utils/island";
import { IconButton } from "../common/IconButton";
import { SeekBar } from "../common/SeekBar";
import { Slider } from "../common/Slider";
import { Artwork } from "./Artwork";
import { Cover } from "./Cover";
import { volumeIcon } from "./icons";
import { NoticeList } from "./Notices";
import { ReminderRow } from "./Reminder";
import { TimerRing } from "./TimerRing";
import { Visualizer } from "./Visualizer";

export function Expanded() {
  const media = useIslandStore((state) => state.media);
  return (
    <div
      className="flex size-full flex-col justify-end"
      style={{ padding: EXPANDED_PADDING, gap: SECTION_GAP }}
    >
      <NoticeList />
      <InUseRow />
      <ReminderRow />
      {media && (
        <Cover>
          <Player media={media} />
        </Cover>
      )}
      <VolumeRow />
      <TimerRow />
    </div>
  );
}

function InUseRow() {
  const inUse = useIslandStore((state) => state.inUse);
  const text = describeUse(inUse);
  if (!text) return null;
  const Icon = inUse.camera.length ? Camera : Mic;
  return (
    <div className="flex shrink-0 items-center gap-2 px-2" style={{ height: IN_USE_HEIGHT }}>
      <Icon size={14} strokeWidth={1.75} className="text-running shrink-0" />
      <span className="text-ink-muted truncate">{text}</span>
    </div>
  );
}

function Player({ media }: { media: Media }) {
  const controlMedia = useIslandStore((state) => state.controlMedia);
  return (
    <>
      <div className="flex shrink-0 items-center gap-3" style={{ height: TRACK_HEIGHT }}>
        <Artwork size={TRACK_HEIGHT} radius={14} />
        <div className="min-w-0 flex-1">
          <div className="truncate text-[14px] font-semibold">{media.title || "Unknown title"}</div>
          {media.artist && <div className="text-ink-muted truncate">{media.artist}</div>}
        </div>
        <Visualizer playing={media.playing} />
      </div>
      {media.durationMs !== null && media.durationMs > 0 && (
        <SeekBar media={media} duration={media.durationMs} height={PROGRESS_HEIGHT} />
      )}
      <div className="flex shrink-0 items-center justify-center gap-5" style={{ height: TRANSPORT_HEIGHT }}>
        <IconButton
          icon={SkipBack}
          label="Previous track"
          filled
          disabled={!media.canPrevious}
          onClick={() => controlMedia("previous")}
        />
        <IconButton
          icon={media.playing ? Pause : Play}
          label={media.playing ? "Pause" : "Play"}
          filled
          disabled={!media.canToggle}
          className="size-9 bg-tint/10"
          onClick={() => controlMedia("toggle")}
        />
        <IconButton
          icon={SkipForward}
          label="Next track"
          filled
          disabled={!media.canNext}
          onClick={() => controlMedia("next")}
        />
      </div>
    </>
  );
}

function VolumeRow() {
  const volume = useIslandStore((state) => state.volume);
  const setVolume = useIslandStore((state) => state.setVolume);
  const setMuted = useIslandStore((state) => state.setMuted);
  if (!volume) return null;
  return (
    <div className="flex shrink-0 items-center gap-2" style={{ height: VOLUME_HEIGHT }}>
      <IconButton
        icon={volumeIcon(volume)}
        label={volume.muted ? "Unmute" : "Mute"}
        onClick={() => setMuted(!volume.muted)}
      />
      <Slider label="Volume" value={volume.level} dimmed={volume.muted} onChange={setVolume} />
      <span className="w-8 text-right tabular-nums">{volume.level}%</span>
    </div>
  );
}

function TimerRow() {
  const phase = useIslandStore((state) => state.timer.phase);
  return (
    <div className="flex shrink-0 items-center gap-2" style={{ height: TIMER_HEIGHT }}>
      {phase === "idle" && <TimerSetup />}
      {(phase === "running" || phase === "paused") && <TimerProgress />}
      {phase === "finished" && <TimerFinished />}
    </div>
  );
}

const MAX_MINUTES = 180;

function TimerSetup() {
  const saved = useDockStore((state) => state.preferences.timerMinutes);
  const setPreferences = useDockStore((state) => state.setPreferences);
  const controlTimer = useIslandStore((state) => state.controlTimer);
  const [minutes, setMinutes] = useState(saved);
  const change = (by: number) =>
    setMinutes((current) => Math.max(1, Math.min(MAX_MINUTES, current + by)));

  return (
    <>
      <div className="grid size-8 place-items-center">
        <Timer size={17} strokeWidth={1.75} />
      </div>
      <div
        className="flex flex-1 items-center gap-1"
        onWheel={(event) => {
          event.stopPropagation(); // Elsewhere the wheel changes the volume.
          if (event.deltaY !== 0) change(event.deltaY < 0 ? 1 : -1);
        }}
      >
        <StepButton icon={Minus} label="Shorter" onStep={(by) => change(-by)} />
        <span className="w-14 text-center tabular-nums">{minutes} min</span>
        <StepButton icon={Plus} label="Longer" onStep={change} />
      </div>
      <button
        type="button"
        className="bg-accent h-8 rounded-full px-4 font-semibold text-on-accent transition duration-150 hover:brightness-110 active:scale-95"
        onClick={() => {
          if (minutes !== saved) {
            setPreferences({ timerMinutes: minutes }).catch((error: unknown) => {
              console.error("Could not remember the duration", error);
            });
          }
          controlTimer({ kind: "start", minutes });
        }}
      >
        Start
      </button>
    </>
  );
}

/** Steps once per press, and keeps going, faster, while held. */
function StepButton({
  icon: Icon,
  label,
  onStep,
}: {
  icon: typeof Plus;
  label: string;
  onStep: (by: number) => void;
}) {
  const timeout = useRef<ReturnType<typeof setTimeout>>(undefined);
  const stop = () => clearTimeout(timeout.current);
  useEffect(() => () => clearTimeout(timeout.current), []);

  const repeat = (count: number) => {
    onStep(count > 10 ? 5 : 1);
    timeout.current = setTimeout(() => repeat(count + 1), count === 0 ? 400 : 90);
  };

  return (
    <button
      type="button"
      aria-label={label}
      className="grid size-8 place-items-center rounded-full transition duration-150 hover:bg-tint/10 active:scale-90"
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        repeat(0);
      }}
      onLostPointerCapture={stop}
      // A click without a press comes from a keyboard or screen reader.
      onClick={(event) => event.detail === 0 && onStep(1)}
    >
      <Icon size={15} strokeWidth={2} />
    </button>
  );
}

function TimerProgress() {
  const { phase, text, left } = useCountdown();
  const controlTimer = useIslandStore((state) => state.controlTimer);
  const paused = phase === "paused";
  return (
    <>
      <TimerRing size={36} left={left} paused={paused} />
      <span className={`flex-1 pl-1 text-[17px] font-semibold tabular-nums ${paused ? "text-ink-muted" : ""}`}>
        {text}
      </span>
      <IconButton
        icon={paused ? Play : Pause}
        label={paused ? "Resume timer" : "Pause timer"}
        filled
        onClick={() => controlTimer({ kind: paused ? "resume" : "pause" })}
      />
      <IconButton icon={RotateCcw} label="Reset timer" onClick={() => controlTimer({ kind: "reset" })} />
    </>
  );
}

function TimerFinished() {
  const durationMs = useIslandStore((state) => state.timer.durationMs);
  const controlTimer = useIslandStore((state) => state.controlTimer);
  return (
    <>
      <div className="text-accent grid size-8 place-items-center">
        <BellRing size={17} strokeWidth={1.75} />
      </div>
      <span className="flex-1">Time is up</span>
      <IconButton
        icon={RotateCcw}
        label="Start again"
        onClick={() => controlTimer({ kind: "start", minutes: Math.round(durationMs / 60_000) })}
      />
      <IconButton icon={X} label="Dismiss" onClick={() => controlTimer({ kind: "reset" })} />
    </>
  );
}
