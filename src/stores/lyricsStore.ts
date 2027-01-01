import { useEffect, useMemo, useReducer } from "react";
import { create } from "zustand";
import { useOnScreen } from "../hooks/useAutoHide";
import { music } from "../services/music";
import type { LyricsLine, Media } from "../types/ipc";
import { positionAt } from "../utils/island";
import { lineAt, untilNextLine } from "../utils/lyrics";
import { useDockStore } from "./dockStore";
import { useIslandStore } from "./islandStore";

/** Someone who skips through songs does not need the words of each. */
const WAIT_MS = 400;

interface LyricsStore {
  /** The song this is about. */
  song: string | null;
  state: "loading" | "ready" | "failed";
  lines: LyricsLine[];
  problem: string | null;
}

export const useLyricsStore = create<LyricsStore>()(() => ({
  song: null,
  state: "loading",
  lines: [],
  problem: null,
}));

const { getState, setState } = useLyricsStore;

/** Players often tell the length a moment after the name. */
const songOf = (media: Media | null) =>
  media && `${media.title}\n${media.artist}\n${media.durationMs === null ? "" : Math.round(media.durationMs / 2000)}`;

let waiting: ReturnType<typeof setTimeout> | undefined;

function load(song: string, delay = WAIT_MS) {
  const known = getState();
  if (known.song === song && known.state !== "failed") return;
  clearTimeout(waiting);
  setState({ song, state: "loading", lines: [], problem: null });
  waiting = setTimeout(() => {
    const isCurrent = () => getState().song === song;
    music.lyrics().then(
      (answer) => {
        if (!isCurrent()) return;
        const { media } = useIslandStore.getState();
        // It answers for what played by then. The next song asks for itself.
        const same = !answer || (answer.title === media?.title && answer.artist === media.artist);
        setState({ state: "ready", lines: same ? (answer?.lines ?? []) : [] });
      },
      (error: unknown) => {
        console.warn("Could not load the lyrics", error);
        if (isCurrent()) setState({ state: "failed", problem: String(error) });
      },
    );
  }, delay);
}

export function retryLyrics() {
  const { song } = getState();
  if (song !== null) load(song, 0);
}

let readers = 0;

/** Keeps the words of what plays at hand while it is used, if the user wants them at all. */
export function useLyrics(wanted = true): LyricsStore {
  const on = useDockStore((state) => state.preferences.lyrics) && wanted;
  const song = useIslandStore((state) => songOf(state.media));
  const lyrics = useLyricsStore();
  useEffect(() => {
    if (on && song !== null) load(song);
  }, [on, song]);
  useEffect(() => {
    if (!on) return;
    readers++;
    return () => {
      if (--readers === 0) forgetUnloaded();
    };
  }, [on]);
  return lyrics;
}

/** Nobody waits for the answer any more, so it is not asked for. */
function forgetUnloaded() {
  if (getState().state !== "loading") return;
  clearTimeout(waiting);
  setState({ song: null });
}

/** The line being sung, renewed exactly when the next one begins. */
export function useCurrentLine(lines: LyricsLine[]): number {
  const media = useIslandStore((state) => state.media);
  const mediaAt = useIslandStore((state) => state.mediaAt);
  const onScreen = useOnScreen();
  const [tick, next] = useReducer((count: number) => count + 1, 0);
  const position = media ? positionAt(media, performance.now() - mediaAt) : 0;
  const line = useMemo(() => lineAt(lines, position), [lines, position]);
  useEffect(() => {
    if (!media?.playing || !onScreen) return;
    const wait = untilNextLine(lines, positionAt(media, performance.now() - mediaAt), media.rate);
    if (wait === null) return;
    const timeout = setTimeout(next, wait + 10);
    return () => clearTimeout(timeout);
  }, [lines, media, mediaAt, onScreen, tick]);
  return line;
}
