import { useState } from "react";

/** About as long as the two halves of a double click may be apart. */
const TOO_SOON_MS = 400;

export function createDoubt(now: () => number = () => performance.now()) {
  let askedAt = -Infinity;
  return {
    /** To be called with every question. */
    ask: () => void (askedAt = now()),
    isTooSoon: () => now() - askedAt < TOO_SOON_MS,
    /** For the button itself. */
    onKeyDown: (event: { repeat: boolean; preventDefault: () => void }) => {
      if (event.repeat) event.preventDefault();
    },
  };
}

/**
 * For a button that asks before it does something, and is chosen again to
 * answer. A double click, or a key that is held down, must not answer the
 * question it has just raised.
 */
export function useDoubt() {
  const [doubt] = useState(() => createDoubt());
  return doubt;
}
