import { type RefObject, useEffect, useLayoutEffect, useState } from "react";
import { dock } from "../services/dock";
import { refreshRegions } from "../services/regions";
import type { Size } from "../types/ipc";

const report = (action: Promise<void>) => {
  action.catch((error: unknown) => console.error("Could not show the windows", error));
};

/** The size of each window's picture, `null` where there is none. */
export function usePictureSizes(handles: readonly number[]): Map<number, Size | null> {
  const [sizes, setSizes] = useState(new Map<number, Size | null>());
  const key = handles.join();
  useEffect(() => {
    if (!key) return;
    let current = true;
    const wanted = key.split(",").map(Number);
    dock
      .previewSizes(wanted)
      .catch((error: unknown) => {
        console.error("Could not measure the windows", error);
        return wanted.map(() => null);
      })
      .then((found) => {
        if (current) setSizes(new Map(wanted.map((handle, i) => [handle, found[i] ?? null])));
      });
    return () => {
      current = false;
    };
  }, [key]);
  return sizes;
}

/**
 * Lets Windows draw live windows over the elements with `data-picture`. They lie
 * above the page and do not move with it, so they are shown only while `still`.
 * `places` changes whenever one of them does.
 */
export function useLivePictures(element: RefObject<HTMLElement | null>, still: boolean, places: string) {
  useLayoutEffect(() => {
    if (!still || !element.current) return;
    const scale = window.devicePixelRatio;
    const pictures = [...element.current.querySelectorAll<HTMLElement>("[data-picture]")].map((place) => {
      const box = place.getBoundingClientRect();
      return {
        handle: Number(place.dataset.picture),
        x: box.left * scale,
        y: box.top * scale,
        width: box.width * scale,
        height: box.height * scale,
      };
    });
    report(dock.showPreviews(pictures));
    refreshRegions();
  }, [element, still, places]);
  useEffect(() => {
    if (!still) return;
    return () => report(dock.showPreviews([]));
  }, [still]);
}
