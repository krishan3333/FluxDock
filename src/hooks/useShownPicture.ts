import { type RefObject, useEffect, useRef, useState } from "react";
import type { Pictures } from "../utils/pictures";

/**
 * `undefined` while loading, `null` when there is none. With `near`, only once
 * that element comes into view.
 */
export function useShownPicture<K>(pictures: Pictures<K>, key: K, name: string, near?: RefObject<HTMLElement | null>) {
  const [, refresh] = useState(0);
  const wanted = useRef(key);
  wanted.current = key;
  useEffect(() => {
    if (pictures.get(wanted.current) !== undefined) return;
    let leave: (() => void) | undefined;
    const load = () => {
      leave ??= pictures.load(wanted.current, () => refresh((count) => count + 1));
    };
    const element = near?.current;
    if (!element) {
      load();
      return () => leave?.();
    }
    const observer = new IntersectionObserver(
      ([entry]) => {
        if (entry?.isIntersecting) load();
        else {
          leave?.();
          leave = undefined;
        }
      },
      { rootMargin: "120px" },
    );
    observer.observe(element);
    return () => {
      observer.disconnect();
      leave?.();
    };
  }, [pictures, name, near]);
  return pictures.get(key);
}
