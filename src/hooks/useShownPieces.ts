import { useCallback } from "react";
import { useDockStore } from "../stores/dockStore";
import { useIslandStore } from "../stores/islandStore";
import { useSystemStore } from "../stores/systemStore";
import type { Piece } from "../types/ipc";
import { isShown } from "../utils/places";

/** Leaves out what this computer has nothing to show for. */
export function useAvailable(): (piece: Piece) => boolean {
  const hasBattery = useSystemStore((state) => state.battery !== null);
  const hasVolume = useIslandStore((state) => state.volume !== null);
  return useCallback(
    (piece) => (piece !== "battery" || hasBattery) && (piece !== "volume" || hasVolume),
    [hasBattery, hasVolume],
  );
}

export function useShownPieces(): (piece: Piece) => boolean {
  const preferences = useDockStore((state) => state.preferences);
  const available = useAvailable();
  return useCallback((piece) => available(piece) && isShown(preferences, piece), [preferences, available]);
}
