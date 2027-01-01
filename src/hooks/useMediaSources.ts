import { useEffect, useState } from "react";
import { on } from "../services/dock";
import { music } from "../services/music";
import type { MediaSource } from "../types/ipc";

/** The programs that play something, for as long as someone looks. */
export function useMediaSources(): MediaSource[] {
  const [sources, setSources] = useState<MediaSource[]>([]);
  useEffect(() => {
    let latest = 0;
    const load = () => {
      const current = ++latest;
      music.sources().then(
        (sources) => current === latest && setSources(sources ?? []),
        (error: unknown) => console.error("Could not list the players", error),
      );
    };
    const stop = on("music:sources", load);
    load();
    return () => {
      latest = -1;
      void stop.then((unlisten) => unlisten());
    };
  }, []);
  return sources;
}
