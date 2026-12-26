import { create } from "zustand";
import { on } from "../services/dock";
import { system } from "../services/system";
import type { Battery, ClockFormat, Metrics, Network } from "../types/ipc";

/** One minute at one reading every two seconds. */
export const HISTORY = 30;

interface SystemStore {
  metrics: Metrics | null;
  /** Processor load, oldest first. */
  history: number[];
  /** `undefined` until known, `null` when offline. */
  network: Network | null | undefined;
  battery: Battery | null;
  /** Replaced whenever the clock has to be read again. */
  region: ClockFormat | null;
}

export const useSystemStore = create<SystemStore>()(() => ({
  metrics: null,
  history: [],
  network: undefined,
  battery: null,
  region: null,
}));

/** Subscribes before reading the initial state so no change can be missed. */
export async function connectSystem(): Promise<void> {
  const { setState } = useSystemStore;
  await Promise.all([
    on("system:metrics", (metrics) =>
      setState(({ history }) => ({
        metrics,
        history: [...history.slice(1 - HISTORY), metrics.cpu],
      })),
    ),
    on("system:network", (network) => setState({ network })),
    on("system:battery", (battery) => setState({ battery })),
    on("system:clock", (region) => setState({ region })),
  ]);
  setState(await system.state());
}
