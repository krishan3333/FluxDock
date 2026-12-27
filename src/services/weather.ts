import { invoke } from "@tauri-apps/api/core";
import type { WeatherPlace, WeatherView } from "../types/ipc";

/** Typed wrappers around the weather's commands. */
export const weather = {
  state: () => invoke<WeatherView>("weather_state"),
  /** Asks for a newer forecast, which arrives as an event. False if it is not time for one. */
  refresh: () => invoke<boolean>("refresh_weather"),
  /** Sends the name to the weather service. */
  findPlaces: (name: string) => invoke<WeatherPlace[]>("find_places", { name }),
};
