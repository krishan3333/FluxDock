import { type FocusEvent, type KeyboardEvent, useState } from "react";

/**
 * Lets the marks of a chart be looked at one by one, with the mouse or the
 * arrow keys. The chart takes a single stop of the Tab key.
 */
export function useMarks(count: number, initial: number, columns = 0) {
  const [active, setActive] = useState<number | null>(null);
  const [last, setLast] = useState<number | null>(null);
  const stop = Math.min(last ?? initial, count - 1);

  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    const from = active ?? stop;
    const to = {
      ArrowLeft: from - 1,
      ArrowRight: from + 1,
      ArrowUp: from - columns,
      ArrowDown: from + columns,
      Home: 0,
      End: count - 1,
    }[event.key];
    if (to === undefined || to === from) return;
    event.preventDefault();
    event.currentTarget.querySelector<HTMLElement>(`[data-mark="${Math.max(0, Math.min(to, count - 1))}"]`)?.focus();
  };

  return {
    active,
    chart: {
      onKeyDown,
      onPointerLeave: () => setActive(null),
      onBlur: (event: FocusEvent<HTMLElement>) => {
        if (!event.currentTarget.contains(event.relatedTarget)) setActive(null);
      },
    },
    mark: (index: number) => ({
      "data-mark": index,
      tabIndex: index === stop ? 0 : -1,
      onPointerEnter: () => setActive(index),
      onFocus: () => {
        setActive(index);
        setLast(index);
      },
    }),
  };
}
