import { useEffect, useState } from "react";

/** Pictures that other parts of Windows draw, kept for the session. */
const loaded = new Map<string, string>();

/** Anything a browser can show. Most of them are PNG, but not all. */
export function usePicture(key: string | null, load: () => Promise<ArrayBuffer>): string | null {
  const [, refresh] = useState(0);
  useEffect(() => {
    if (!key || loaded.has(key)) return;
    let current = true;
    load()
      .then((bytes) => {
        // Two may have asked for it at once.
        if (!bytes?.byteLength || loaded.has(key)) return;
        loaded.set(key, URL.createObjectURL(new Blob([bytes], { type: "image/png" })));
      })
      .catch((error: unknown) => console.warn("No picture for", key, error))
      .finally(() => current && refresh((count) => count + 1));
    return () => {
      current = false;
    };
    // `load` belongs to the key.
  }, [key]); // eslint-disable-line react-hooks/exhaustive-deps
  return (key && loaded.get(key)) || null;
}
