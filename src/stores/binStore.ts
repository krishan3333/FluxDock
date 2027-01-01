import { create } from "zustand";
import { bin } from "../services/bin";
import { on } from "../services/dock";
import { useDockStore } from "./dockStore";

/** Whether anything is in the Recycle Bin. Only kept up to date while it is on the dock. */
export const useBinStore = create<{ full: boolean }>()(() => ({ full: false }));

/** Subscribes before reading the initial state so no change can be missed. */
export async function connectBin(): Promise<void> {
  await on("dock:bin", (full) => useBinStore.setState({ full }));
  const read = async () => {
    if (useDockStore.getState().preferences.bin) useBinStore.setState({ full: !!(await bin.full()) });
  };
  useDockStore.subscribe(({ loaded }, before) => {
    if (loaded && !before.loaded) {
      read().catch((error: unknown) => console.warn("Could not look into the Recycle Bin", error));
    }
  });
}
