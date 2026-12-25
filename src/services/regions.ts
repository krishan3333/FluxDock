import type { Region } from "../types/ipc";
import { dock } from "./dock";

export interface RegionOptions {
  radius: number;
  blur: boolean;
}

const elements = new Map<HTMLElement, RegionOptions>();
const observer = new ResizeObserver(() => refreshRegions());
let frame = 0;
let lastSent = "";
let ready = false;

function measure(): Region[] {
  const scale = window.devicePixelRatio;
  return [...elements].map(([element, { radius, blur }]) => {
    const box = element.getBoundingClientRect();
    return {
      x: box.left * scale,
      y: box.top * scale,
      width: box.width * scale,
      height: box.height * scale,
      radius: radius * scale,
      blur,
    };
  });
}

/** Reports the dock's shapes, at most once per frame and only when changed. */
export function refreshRegions(): void {
  if (frame) return;
  frame = requestAnimationFrame(() => {
    frame = 0;
    const regions = measure();
    const key = JSON.stringify(regions);
    if (key === lastSent) return;
    lastSent = key;
    dock
      .setRegions(regions)
      .then(() => {
        if (ready || regions.length === 0) return;
        ready = true;
        return dock.ready();
      })
      .catch((error: unknown) => {
        lastSent = "";
        console.error("Could not update dock regions", error);
      });
  });
}

export function trackRegion(element: HTMLElement, options: RegionOptions): () => void {
  elements.set(element, options);
  observer.observe(element);
  refreshRegions();
  return () => {
    elements.delete(element);
    observer.unobserve(element);
    refreshRegions();
  };
}

window.addEventListener("resize", refreshRegions);
