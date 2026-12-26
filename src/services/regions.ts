import type { Region } from "../types/ipc";
import { dock } from "./dock";

export interface RegionOptions {
  radius: number;
  blur: boolean;
  /** The dock itself keeps auto-hide open, even without a background. */
  dockPart?: boolean;
}

const elements = new Map<HTMLElement, RegionOptions>();
const observer = new ResizeObserver(() => refreshRegions());
let frame = 0;
let lastSent = "";
let ready = false;

type AutoHide = "off" | "out" | "tucked";
let autoHide: AutoHide = "off";
/** How close to the dock counts as near, and how thick the edge is. */
const NEAR = 10;
const EDGE = 2;

export function setAutoHide(state: AutoHide): void {
  autoHide = state;
  refreshRegions();
}

/** The bottom edge while the dock is away, otherwise the dock down to there. */
function nearZone(capsules: Region[]): Region | null {
  if (autoHide === "off") return null;
  const scale = window.devicePixelRatio;
  const bottom = window.innerHeight * scale;
  if (autoHide === "tucked") {
    return { x: 0, y: bottom - EDGE, width: window.innerWidth * scale, height: EDGE, radius: 0, blur: false };
  }
  if (!capsules.length) return null;
  const x = Math.min(...capsules.map((capsule) => capsule.x)) - NEAR;
  const y = Math.min(...capsules.map((capsule) => capsule.y)) - NEAR;
  const right = Math.max(...capsules.map((capsule) => capsule.x + capsule.width)) + NEAR;
  return { x, y, width: right - x, height: Math.max(EDGE, bottom - y), radius: 0, blur: false };
}

function measure() {
  const scale = window.devicePixelRatio;
  const capsules: Region[] = [];
  const regions = [...elements].map(([element, { radius, blur, dockPart }]) => {
    const box = element.getBoundingClientRect();
    const region = {
      x: box.left * scale,
      y: box.top * scale,
      width: box.width * scale,
      height: box.height * scale,
      radius: radius * scale,
      blur,
    };
    if (dockPart) capsules.push(region);
    return region;
  });
  return { regions, near: nearZone(capsules) };
}

/** Reports the dock's shapes, at most once per frame and only when changed. */
export function refreshRegions(): void {
  if (frame) return;
  frame = requestAnimationFrame(() => {
    frame = 0;
    const { regions, near } = measure();
    const key = JSON.stringify([regions, near]);
    if (key === lastSent) return;
    lastSent = key;
    dock
      .setRegions(regions, near)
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
