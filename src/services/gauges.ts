import { invoke } from "@tauri-apps/api/core";
import type { Language } from "../types/ipc";

/** What the small widgets for the keyboard, the network speed and the microphone need. */
export const gauges = {
  /** Which of them are on screen. Nothing is measured for the others. */
  watch: (language: boolean, speed: boolean) => invoke<void>("watch_gauges", { language, speed }),
  language: () => invoke<Language | null>("language"),
  chooseLanguage: (id: number) => invoke<void>("choose_language", { id }),
  setMicrophoneMuted: (muted: boolean) => invoke<void>("set_microphone_muted", { muted }),
};
