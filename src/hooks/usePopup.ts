import { useIsPresent } from "motion/react";
import { type RefObject, useLayoutEffect } from "react";
import { trackRegion } from "../services/regions";

const FOCUSABLE = "button:not(:disabled), [tabindex='0']";

/** For menus and cards above the dock: takes the mouse, and the keyboard if it is in use. */
export function usePopup(element: RefObject<HTMLElement | null>) {
  const isPresent = useIsPresent();

  // Stops accepting the mouse as soon as it begins to close.
  useLayoutEffect(() => {
    if (!isPresent || !element.current) return;
    return trackRegion(element.current, { radius: 14, blur: false });
  }, [element, isPresent]);

  // Takes the keyboard only from someone who is using it, and hands it back.
  useLayoutEffect(() => {
    if (!isPresent) return;
    const popup = element.current;
    const opener = document.activeElement;
    if (!(opener instanceof HTMLElement) || !document.hasFocus() || opener === document.body) return;
    popup?.querySelector<HTMLElement>(FOCUSABLE)?.focus();
    return () => {
      if (document.activeElement === document.body || popup?.contains(document.activeElement)) {
        opener.focus();
      }
    };
  }, [element, isPresent]);
}
