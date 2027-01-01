import { useShallow } from "zustand/react/shallow";
import { useDockStore } from "../stores/dockStore";
import { useIslandStore } from "../stores/islandStore";
import { ringingTodo, useTodoStore } from "../stores/todoStore";
import { describeUse, type IslandMode, islandMode, islandSize } from "../utils/island";
import { useShape } from "./useShape";

/** What the island shows now and the size it is heading for. */
export function useIslandLayout(): { mode: IslandMode; width: number; height: number } {
  const shows = useDockStore((state) => state.preferences.island);
  const lyrics = useDockStore(({ preferences }) => preferences.lyrics && preferences.lyricsOnIsland);
  const { height } = useShape();
  const reminding = useTodoStore((state) => ringingTodo(state) !== undefined);
  return useIslandStore(
    useShallow((state) => {
      const mode = islandMode({ ...state, reminding, shows });
      const size = islandSize(mode, state, {
        hasVolume: state.volume !== null,
        microphoneMuted: state.microphoneMuted === true,
        awake: state.awake,
        inUse: describeUse(state.inUse) !== null,
        notices: state.notices.length,
        reminding,
        lyrics,
        height,
      });
      return { mode, ...size };
    }),
  );
}
