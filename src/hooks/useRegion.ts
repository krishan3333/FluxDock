import { type RefObject, useLayoutEffect } from "react";
import { type RegionOptions, trackRegion } from "../services/regions";

/** Registers part of the dock for hit testing and auto-hide. */
export function useRegion(ref: RefObject<HTMLElement | null>, { radius, blur }: RegionOptions) {
  useLayoutEffect(() => {
    if (!ref.current) return;
    return trackRegion(ref.current, { radius, blur, dockPart: true });
  }, [ref, radius, blur]);
}
