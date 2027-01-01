import { type MouseEvent, type PointerEvent, useRef } from "react";

/** A press that moves less than this is a click. */
const DEAD_ZONE = 6;

/**
 * Lets the user drag files out of an element into other programs. Windows takes the
 * mouse over from the page, which neither sees it let go nor gets a click.
 */
export function useDragOut(drag: (() => void) | null) {
  const press = useRef<{ x: number; y: number } | null>(null);
  const dragged = useRef(false);
  const begin = () => {
    press.current = null;
    dragged.current = true;
    drag?.();
  };
  return {
    onPointerDownCapture: (event: PointerEvent) => {
      dragged.current = false;
      press.current = drag && event.button === 0 ? { x: event.clientX, y: event.clientY } : null;
    },
    onPointerMove: ({ buttons, clientX, clientY }: PointerEvent) => {
      if (buttons !== 1) press.current = null;
      const from = press.current;
      if (from && Math.hypot(clientX - from.x, clientY - from.y) >= DEAD_ZONE) begin();
    },
    // A quick hand is gone before it has moved far enough within.
    onPointerLeave: ({ buttons }: PointerEvent) => {
      if (press.current && buttons === 1) begin();
      press.current = null;
    },
    onPointerUpCapture: () => void (press.current = null),
    onClickCapture: (event: MouseEvent) => {
      if (!dragged.current) return;
      dragged.current = false;
      event.preventDefault();
      event.stopPropagation();
    },
  };
}
