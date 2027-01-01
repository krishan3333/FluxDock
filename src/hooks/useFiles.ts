import { useEffect, useState } from "react";
import { files } from "../services/files";
import type { FoundFile } from "../types/ipc";

/** Long enough that not every letter asks anew. */
const DELAY = 120;
const NONE: FoundFile[] = [];

/** Files with names like this. The last ones stay until the next are there. */
export function useFoundFiles(query: string): FoundFile[] {
  const wanted = query.trim();
  const [found, setFound] = useState(NONE);
  useEffect(() => {
    if (wanted.length < 2) return setFound(NONE);
    let current = true;
    const timer = setTimeout(() => {
      files
        .find(wanted)
        .catch((error: unknown) => {
          console.error("Could not look for files", error);
          return NONE;
        })
        .then((found) => current && setFound(found));
    }, DELAY);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [wanted]);
  return found;
}

/** Those opened lately, read once. */
export function useRecentFiles(): FoundFile[] {
  const [recent, setRecent] = useState(NONE);
  useEffect(() => {
    let current = true;
    files
      .recent()
      .then((found) => current && setRecent(found))
      .catch((error: unknown) => console.error("Could not read the recent files", error));
    return () => {
      current = false;
    };
  }, []);
  return recent;
}
