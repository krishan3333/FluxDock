import { type RefObject, useLayoutEffect } from "react";
import { type RegionOptions, trackRegion } from "../services/regions";

/** Makes an element clickable by registering its shape with the native window. */
export function useRegion(ref: RefObject<HTMLElement | null>, { radius, blur }: RegionOptions) {
  useLayoutEffect(() => {
    if (!ref.current) return;
    return trackRegion(ref.current, { radius, blur });
  }, [ref, radius, blur]);
}
