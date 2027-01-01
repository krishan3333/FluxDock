import { invoke } from "@tauri-apps/api/core";
import type { Converting, FileFormat, Shot, ShotAction } from "../types/ipc";

/** Typed wrappers around the tools' commands. Files go by their names, never by a path. */
export const tools = {
  converting: () => invoke<Converting>("converting"),
  /** Answers whether anything was chosen. */
  chooseFiles: (from: "dialog" | "shelf") => invoke<boolean>("choose_files", { from }),
  /** Progress and the outcome arrive as events. */
  convert: (to: FileFormat) => invoke<void>("convert_files", { to }),
  stop: () => invoke<void>("stop_converting"),
  clear: () => invoke<void>("clear_converting"),
  showConverted: () => invoke<void>("show_converted"),

  /** Latest first. */
  screenshots: () => invoke<Shot[]>("screenshots"),
  screenshotPicture: (name: string) => invoke<ArrayBuffer>("screenshot_picture", { name }),
  useScreenshot: (name: string, action: ShotAction) => invoke<void>("use_screenshot", { name, action }),
  /** Waits until the hub is gone, and answers the new one's name. */
  captureScreen: () => invoke<string>("capture_screen"),

  /** Written like `#a78bfa`; `null` when the user changed their mind. */
  pickColor: () => invoke<string | null>("pick_color"),
  /** `null` when no picture was chosen. */
  readText: (from: "dialog" | "clipboard" | "screenshot") => invoke<string | null>("read_text", { from }),
};
