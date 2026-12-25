import { useEffect, useState } from "react";
import { dock } from "../services/dock";

/** Icons are extracted once per application and kept for the session. */
const cache = new Map<string, Promise<string | null>>();

function loadIcon(id: string): Promise<string | null> {
  const cached = cache.get(id);
  if (cached) return cached;
  const pending = dock
    .icon(id)
    .then((bytes) => URL.createObjectURL(new Blob([bytes], { type: "image/png" })))
    .catch((error: unknown) => {
      console.warn("No icon for", id, error);
      return null;
    });
  cache.set(id, pending);
  return pending;
}

/** `undefined` while loading, `null` when the application has no icon. */
export function useAppIcon(id: string): string | null | undefined {
  const [url, setUrl] = useState<string | null>();
  useEffect(() => {
    let current = true;
    void loadIcon(id).then((next) => current && setUrl(next));
    return () => {
      current = false;
    };
  }, [id]);
  return url;
}
