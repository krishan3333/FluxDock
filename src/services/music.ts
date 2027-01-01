import { invoke } from "@tauri-apps/api/core";
import type { Lyrics, MediaSource } from "../types/ipc";

/** Typed wrappers around the commands of the Music page. */
export const music = {
  sources: () => invoke<MediaSource[] | null>("media_sources"),
  /** Shows that program's player from now on. */
  choose: (key: number) => invoke<void>("choose_media_source", { key }),
  /** Brings the program to the front. */
  show: (key: number) => invoke<void>("show_media_source", { key }),
  /** Of what is playing now. Uses the internet, and only while the user wants it. */
  lyrics: () => invoke<Lyrics | null>("lyrics"),
};
