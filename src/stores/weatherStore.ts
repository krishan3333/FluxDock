import { create } from "zustand";
import { on } from "../services/dock";
import { weather } from "../services/weather";
import type { WeatherView } from "../types/ipc";

interface WeatherStore {
  /** Replaced whenever something about it changed. `null` until known. */
  view: WeatherView | null;
}

export const useWeatherStore = create<WeatherStore>()(() => ({ view: null }));

/** Subscribes before reading the initial state so no change can be missed. */
export async function connectWeather(): Promise<void> {
  const { setState } = useWeatherStore;
  await on("weather:view", (view) => setState({ view }));
  setState({ view: await weather.state() });
}
