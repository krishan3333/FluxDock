import { useShallow } from "zustand/react/shallow";
import { useIslandStore } from "../stores/islandStore";
import { type IslandMode, islandMode, islandSize } from "../utils/island";

/** What the island shows now and the size it is heading for. */
export function useIslandLayout(): { mode: IslandMode; width: number; height: number } {
  return useIslandStore(
    useShallow((state) => {
      const mode = islandMode(state);
      const size = islandSize(mode, state, {
        hasVolume: state.volume !== null,
        microphoneMuted: state.microphoneMuted === true,
      });
      return { mode, ...size };
    }),
  );
}
