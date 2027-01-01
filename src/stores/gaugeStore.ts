import { create } from "zustand";
import { on } from "../services/dock";
import { gauges } from "../services/gauges";
import type { Language, NetworkSpeed } from "../types/ipc";

interface GaugeStore {
  language: Language;
  speed: NetworkSpeed;
}

export const useGaugeStore = create<GaugeStore>()(() => ({
  language: { current: 0, layouts: [] },
  speed: { down: 0, up: 0 },
}));

const { getState, setState } = useGaugeStore;

/** Shown at once; the next look confirms or corrects it. */
export function chooseLanguage(id: number) {
  const { language } = getState();
  setState({ language: { ...language, current: id } });
  gauges.chooseLanguage(id).catch((error: unknown) => {
    console.error("Could not change the keyboard language", error);
    setState({ language });
  });
}

/** Subscribes before reading the initial state so no change can be missed. */
export async function connectGauges(): Promise<void> {
  await Promise.all([
    on("gauges:language", (language) => setState({ language })),
    on("gauges:speed", (speed) => setState({ speed })),
  ]);
  const language = await gauges.language();
  if (language) setState({ language });
}
