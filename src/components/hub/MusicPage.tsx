import { Music2, Pause, Play, Repeat, Repeat1, Shuffle, SkipBack, SkipForward } from "lucide-react";
import { useState } from "react";
import { useMediaSources } from "../../hooks/useMediaSources";
import { music } from "../../services/music";
import { useIslandStore } from "../../stores/islandStore";
import type { Media, MediaSource, Repeat as RepeatMode } from "../../types/ipc";
import { AppImage } from "../common/AppImage";
import { IconButton } from "../common/IconButton";
import { SeekBar } from "../common/SeekBar";
import { Slider } from "../common/Slider";
import { Artwork } from "../dynamic-island/Artwork";
import { Cover } from "../dynamic-island/Cover";
import { volumeIcon } from "../dynamic-island/icons";
import { LyricsTile } from "./music/LyricsTile";
import { Empty, Problem } from "./parts";

const ARTWORK = 168;

export default function MusicPage() {
  const media = useIslandStore((state) => state.media);
  if (!media) {
    return (
      <Empty icon={Music2} title="Nothing is playing">
        Start a song or a video in any application or in your browser, and it shows up here.
      </Empty>
    );
  }
  return (
    <div className="flex h-full min-h-[440px] flex-col gap-3">
      <Cover>
        <Player media={media} />
        <LyricsTile media={media} />
      </Cover>
    </div>
  );
}

function Player({ media }: { media: Media }) {
  const artwork = useIslandStore((state) => state.artwork);
  return (
    <section aria-label="Player" className="tile shrink-0 overflow-hidden p-4">
      {artwork && <Glow image={artwork} />}
      <div className="relative flex gap-5">
        <div className="shrink-0 rounded-[18px] shadow-[0_10px_28px_rgb(0_0_0/var(--shade))]">
          <Artwork size={ARTWORK} radius={18} />
        </div>
        <div className="flex min-w-0 flex-1 flex-col">
          <Sources />
          <div className="my-auto py-1">
            <div className="line-clamp-2 pb-0.5 text-[21px] leading-[27px] font-semibold break-words select-text">
              {media.title || "Unknown title"}
            </div>
            {media.artist && <div className="text-ink-muted mt-0.5 truncate text-[13px] select-text">{media.artist}</div>}
          </div>
          {media.durationMs !== null && media.durationMs > 0 && (
            <SeekBar media={media} duration={media.durationMs} height={20} tall />
          )}
          <Transport media={media} />
        </div>
      </div>
    </section>
  );
}

/** Light in the colours of the picture. It is drawn once, as it does not move. */
function Glow({ image }: { image: string }) {
  return (
    <div aria-hidden="true" className="glow absolute inset-0 overflow-hidden rounded-[16px]">
      <img
        key={image}
        src={image}
        alt=""
        draggable={false}
        className="absolute -top-1/2 -left-[10%] h-[200%] w-[120%] object-cover blur-[56px] saturate-150"
      />
    </div>
  );
}

/** Which program plays, and the others that could. */
function Sources() {
  const sources = useMediaSources();
  const [problem, setProblem] = useState<string | null>(null);
  const run = (action: Promise<void>) => {
    setProblem(null);
    action.catch((error: unknown) => setProblem(String(error)));
  };
  return (
    <>
      <div role="group" aria-label="Players" className="-ml-1 flex h-8 items-center gap-1.5 overflow-hidden">
        {sources.map((source) => (
          <SourceChip
            key={source.key}
            source={source}
            alone={sources.length === 1}
            onClick={() => run(source.current ? music.show(source.key) : music.choose(source.key))}
          />
        ))}
      </div>
      {problem && <Problem>{problem}</Problem>}
    </>
  );
}

function SourceChip({ source, alone, onClick }: { source: MediaSource; alone: boolean; onClick: () => void }) {
  const { name, app, playing, current } = source;
  const label = current ? `Open ${name}` : `Switch to ${name}${playing ? ", playing" : ""}`;
  return (
    <button
      type="button"
      aria-label={label}
      aria-current={!alone && current ? "true" : undefined}
      title={label}
      className={`flex h-7 min-w-0 items-center gap-1.5 rounded-full pr-2.5 pl-1.5 transition duration-150 active:scale-95 ${
        current ? "bg-tint/12 hover:bg-tint/18 font-medium" : "text-ink-muted hover:text-ink hover:bg-tint/10"
      }`}
      onClick={onClick}
    >
      {app ? <AppImage id={app} size={17} /> : <Music2 size={15} strokeWidth={1.9} className="mx-px shrink-0" />}
      <span className="truncate">{name}</span>
      {!current && playing && <span className="bg-running size-1.5 shrink-0 rounded-full" />}
    </button>
  );
}

const NEXT_REPEAT: Record<RepeatMode, RepeatMode> = { off: "list", list: "track", track: "off" };
const REPEATS: Record<RepeatMode, string> = {
  off: "Repeat is off",
  list: "Repeats everything",
  track: "Repeats this one",
};

function Transport({ media }: { media: Media }) {
  const { playing, shuffle, repeat } = media;
  const controlMedia = useIslandStore((state) => state.controlMedia);
  return (
    <div className="mt-1 flex items-center gap-1">
      <div className="-ml-2 flex flex-1 items-center gap-1">
        <IconButton icon={SkipBack} label="Previous track" filled disabled={!media.canPrevious} onClick={() => controlMedia("previous")} />
        <button
          type="button"
          aria-label={playing ? "Pause" : "Play"}
          disabled={!media.canToggle}
          className="from-accent to-accent-2 text-on-accent grid size-10 shrink-0 place-items-center rounded-full bg-linear-to-br transition duration-150 enabled:hover:brightness-110 enabled:active:scale-90 disabled:opacity-35"
          onClick={() => controlMedia("toggle")}
        >
          {playing ? (
            <Pause size={18} fill="currentColor" strokeWidth={1.75} />
          ) : (
            <Play size={18} fill="currentColor" strokeWidth={1.75} className="ml-0.5" />
          )}
        </button>
        <IconButton icon={SkipForward} label="Next track" filled disabled={!media.canNext} onClick={() => controlMedia("next")} />
        {shuffle !== null && shuffle !== undefined && (
          <Toggle icon={Shuffle} label="Shuffle" on={shuffle} onClick={() => controlMedia({ shuffle: !shuffle })} />
        )}
        {repeat && (
          <Toggle
            icon={repeat === "track" ? Repeat1 : Repeat}
            label={REPEATS[repeat]}
            on={repeat !== "off"}
            onClick={() => controlMedia({ repeat: NEXT_REPEAT[repeat] })}
          />
        )}
      </div>
      <Volume />
    </div>
  );
}

function Toggle({ icon: Icon, label, on, onClick }: { icon: typeof Shuffle; label: string; on: boolean; onClick: () => void }) {
  return (
    <button
      type="button"
      aria-label={label}
      aria-pressed={on}
      title={label}
      className={`relative grid size-8 shrink-0 place-items-center rounded-full transition duration-150 hover:bg-tint/10 active:scale-90 ${
        on ? "text-accent" : "text-ink-muted hover:text-ink"
      }`}
      onClick={onClick}
    >
      <Icon size={16} strokeWidth={1.9} />
      {on && <span className="bg-accent absolute bottom-0.5 size-1 rounded-full" />}
    </button>
  );
}

function Volume() {
  const volume = useIslandStore((state) => state.volume);
  const setVolume = useIslandStore((state) => state.setVolume);
  const setMuted = useIslandStore((state) => state.setMuted);
  if (!volume) return null;
  return (
    <div className="flex w-32 shrink-0 items-center gap-1">
      <IconButton
        icon={volumeIcon(volume)}
        size={16}
        label={volume.muted ? "Unmute" : "Mute"}
        onClick={() => setMuted(!volume.muted)}
      />
      <Slider label="Volume" value={volume.level} dimmed={volume.muted} onChange={setVolume} />
    </div>
  );
}
