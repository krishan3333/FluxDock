import { MicVocal } from "lucide-react";
import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import { useDockStore } from "../../../stores/dockStore";
import { useIslandStore } from "../../../stores/islandStore";
import { retryLyrics, useCurrentLine, useLyrics } from "../../../stores/lyricsStore";
import type { LyricsLine, Media } from "../../../types/ipc";
import { LYRICS_HINT } from "../../../utils/lyrics";
import { HubButton, Problem } from "../parts";

/** How long someone who scrolled by hand can read before it follows the song again. */
const READING_MS = 4000;

/** The words of the song, or how to have them. */
export function LyricsTile({ media }: { media: Media }) {
  const on = useDockStore((state) => state.preferences.lyrics);
  const setPreferences = useDockStore((state) => state.setPreferences);
  const [problem, setProblem] = useState<string | null>(null);
  const turn = (lyrics: boolean) =>
    void setPreferences({ lyrics }).catch((error: unknown) => setProblem(String(error)));
  return (
    <section aria-label="Lyrics" className="tile flex min-h-0 flex-1 flex-col overflow-hidden">
      {problem && <Problem>{problem}</Problem>}
      {on ? (
        <Words media={media} onTurnOff={() => turn(false)} />
      ) : (
        <div className="m-auto flex max-w-[460px] items-center gap-4 p-4">
          <span className="bg-accent/14 text-accent grid size-12 shrink-0 place-items-center rounded-full">
            <MicVocal size={22} strokeWidth={1.75} />
          </span>
          <div className="flex-1">
            <div className="text-[14px] font-semibold">Read along</div>
            <p className="text-ink-muted mt-0.5 leading-[17px]">{LYRICS_HINT}</p>
          </div>
          <HubButton primary onClick={() => turn(true)}>
            Turn on
          </HubButton>
        </div>
      )}
    </section>
  );
}

function Words({ media, onTurnOff }: { media: Media; onTurnOff: () => void }) {
  const { state, lines, problem } = useLyrics();
  return (
    <>
      {state === "ready" && lines.length > 0 ? (
        <Lines key={`${media.title}\n${media.artist}`} lines={lines} canSeek={media.canSeek} />
      ) : (
        <div role="status" className="text-ink-muted m-auto flex flex-col items-center gap-2.5 px-8 text-center text-[13px]">
          {state === "loading" && "Looking for the words…"}
          {state === "ready" && "There are no timed words for this one"}
          {state === "failed" && (
            <>
              {problem}
              <HubButton onClick={retryLyrics}>Try again</HubButton>
            </>
          )}
        </div>
      )}
      <div className="text-ink-muted absolute right-2.5 bottom-2 flex items-center gap-1 text-[11px]">
        LRCLIB
        <button
          type="button"
          aria-label="Turn off the lyrics"
          className="hover:text-ink h-6 rounded-full px-2 transition-colors duration-150 hover:bg-tint/10"
          onClick={onTurnOff}
        >
          Turn off
        </button>
      </div>
    </>
  );
}

/** How strongly a line shows, by its distance from the one being sung. */
const FADES = ["", "opacity-50", "opacity-35", "opacity-25"];

function Lines({ lines, canSeek }: { lines: LyricsLine[]; canSeek: boolean }) {
  const seek = useIslandStore((state) => state.seek);
  const calm = useDockStore((state) => state.preferences.reduceMotion);
  const current = useCurrentLine(lines);
  const list = useRef<HTMLDivElement>(null);
  const first = useRef(true);
  /** When the user last scrolled by hand. */
  const read = useRef(-Infinity);
  const [resumed, setResumed] = useState(0);
  const resume = useRef<ReturnType<typeof setTimeout>>(undefined);

  useEffect(() => () => clearTimeout(resume.current), []);
  useEffect(() => {
    const container = list.current;
    if (!container || performance.now() - read.current < READING_MS) return;
    const line = container.children[Math.max(0, current)] as HTMLElement | undefined;
    if (!line) return;
    const top = line.offsetTop - (container.clientHeight - line.clientHeight) / 2;
    const still = first.current || calm || matchMedia("(prefers-reduced-motion: reduce)").matches;
    container.scrollTo({ top, behavior: still ? "instant" : "smooth" });
    first.current = false;
  }, [current, calm, resumed]);

  const scrolled = () => {
    read.current = performance.now();
    clearTimeout(resume.current);
    resume.current = setTimeout(() => setResumed((count) => count + 1), READING_MS + 20);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const by = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!by) return;
    event.preventDefault();
    scrolled();
    const from = [...list.current!.children].indexOf(document.activeElement as Element);
    (list.current!.children[from + by] as HTMLElement | undefined)?.focus();
  };

  return (
    <div
      ref={list}
      role="group"
      aria-label="Words"
      className="lyrics relative min-h-0 flex-1 overflow-y-auto px-5 py-[96px]"
      onWheel={scrolled}
      onPointerDown={scrolled}
      onKeyDown={onKeyDown}
    >
      {lines.map(({ at, text }, index) => {
        const distance = Math.abs(index - Math.max(0, current));
        const sung = index === current;
        return (
          <button
            key={index}
            type="button"
            aria-current={sung ? "true" : undefined}
            aria-label={text || "Music"}
            aria-disabled={!canSeek}
            tabIndex={distance === 0 ? 0 : -1}
            className={`block w-full origin-left rounded-lg px-2 py-1 text-left text-[20px] leading-[26px] font-semibold transition duration-300 ${
              sung ? "" : `scale-[0.86] ${FADES[Math.min(distance, FADES.length - 1)] || "opacity-50"}`
            } ${canSeek ? "hover:opacity-90" : "cursor-default"}`}
            onClick={() => {
              if (!canSeek) return;
              read.current = -Infinity;
              seek(at);
            }}
          >
            {text || "♪"}
          </button>
        );
      })}
    </div>
  );
}
