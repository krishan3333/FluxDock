import { type MouseEvent, useRef } from "react";
import { type CardKind, useDockStore } from "../stores/dockStore";

/** What a button needs to open the card above it, and to close it again. */
export function useOpenCard(card: CardKind) {
  const open = useDockStore(({ menu }) => menu?.kind === "card" && menu.card === card);
  // Pressing anywhere closes an open card, so by the time the click arrives it
  // is already shut and must not be opened again.
  const wasOpen = useRef(false);
  const handlers = {
    onPointerDown: () => void (wasOpen.current = open),
    onClick: (event: MouseEvent<HTMLElement>) => {
      const closing = wasOpen.current;
      wasOpen.current = false;
      if (closing) return;
      const { openMenu, closeMenu } = useDockStore.getState();
      // Screen readers click without pressing.
      if (open) return closeMenu();
      const box = event.currentTarget.getBoundingClientRect();
      openMenu({ kind: "card", card, anchor: box.left + box.width / 2 });
    },
  };
  return { open, handlers };
}
