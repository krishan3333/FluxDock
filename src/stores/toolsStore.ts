import { create } from "zustand";
import { dock, on } from "../services/dock";
import { tools } from "../services/tools";
import type { Converting, FileFormat, Screenshot, Shot, ShotAction } from "../types/ipc";
import { withColor } from "../utils/colors";
import { browserPictures } from "../utils/pictures";
import { useDockStore } from "./dockStore";
import { closeLauncher, openHub } from "./launcherStore";

/** What a message is about, which is where it is shown. */
export type Tool = "convert" | "screenshots" | "color" | "text";

interface ToolsStore {
  converting: Converting;
  shots: Shot[];
  /** What a picture said. */
  text: string | null;
  reading: boolean;
  notice: { tool: Tool; text: string; problem: boolean } | null;
}

export const useToolsStore = create<ToolsStore>()(() => ({
  converting: { chosen: null, running: null, outcome: null },
  shots: [],
  text: null,
  reading: false,
  notice: null,
}));

const { setState } = useToolsStore;

export const shotPictures = browserPictures<string>({
  name: (name) => name,
  fetch: tools.screenshotPicture,
  most: 40,
});

/** Long enough to read a sentence twice. */
const NOTICE_TIME = 8_000;
let silence: ReturnType<typeof setTimeout> | undefined;

function tell(tool: Tool, text: string, problem = false) {
  clearTimeout(silence);
  setState({ notice: { tool, text, problem } });
  silence = setTimeout(setState, NOTICE_TIME, { notice: null });
}

/** Says why it did not work, and answers whether it did. */
async function attempt(tool: Tool, action: () => Promise<unknown>): Promise<boolean> {
  clearTimeout(silence);
  setState({ notice: null });
  try {
    await action();
    return true;
  } catch (error) {
    console.error("A tool could not do that", error);
    tell(tool, String(error), true);
    return false;
  }
}

/** Gets the hub out of the way first, and brings it back with the result. */
async function aside(tool: Tool, action: () => Promise<unknown>) {
  closeLauncher(false);
  await attempt(tool, action);
  openHub("tools");
}

const refreshShots = async () => setState({ shots: await tools.screenshots() });

/** Keeps the page current until the returned function is called. */
export function watchTools(): () => void {
  const report = (error: unknown) => console.error("Could not look at the tools", error);
  const listening = on("tools:converting", (converting) => setState({ converting }));
  // Listens before it asks, so that no change can be missed.
  void listening
    .then(tools.converting)
    .then((converting) => setState({ converting }))
    .catch(report);
  refreshShots().catch(report);
  return () => void listening.then((stop) => stop());
}

export const chooseFiles = () => aside("convert", () => tools.chooseFiles("dialog"));
export const takeFromShelf = () => attempt("convert", () => tools.chooseFiles("shelf"));
export const convertTo = (to: FileFormat) => attempt("convert", () => tools.convert(to));
export const stopConverting = () => attempt("convert", tools.stop);
export const clearConverting = () => attempt("convert", tools.clear);

export async function showConverted() {
  if (await attempt("convert", tools.showConverted)) closeLauncher(false);
}

/** Windows' own tool takes over, and keeps the picture with the others. */
export function startScreenshot(kind: Screenshot) {
  closeLauncher(false);
  void attempt("screenshots", () => dock.screenshot(kind));
}

export const captureScreen = () =>
  aside("screenshots", async () => {
    await tools.captureScreen();
    tell("screenshots", "Kept with the others, and copied");
  });

const DONE: Partial<Record<ShotAction, string>> = { copy: "Copied", putOnShelf: "It is on the shelf now" };

export async function useShot(name: string, action: ShotAction) {
  const done = await attempt("screenshots", () => tools.useScreenshot(name, action));
  const text = DONE[action];
  if (!done) await refreshShots().catch(() => undefined);
  else if (text) tell("screenshots", text);
  else closeLauncher(false);
}

export const pickColor = () =>
  aside("color", async () => {
    const color = await tools.pickColor();
    if (color) await rememberColor(color);
  });

export function rememberColor(color: string) {
  const { preferences, setPreferences } = useDockStore.getState();
  return setPreferences({ recentColors: withColor(preferences.recentColors, color) });
}

export async function copyText(tool: Tool, text: string) {
  if (await attempt(tool, () => dock.copyText(text))) tell(tool, "Copied");
}

export async function readText(from: "dialog" | "clipboard" | "screenshot") {
  const read = async () => {
    setState({ reading: true });
    try {
      const text = await tools.readText(from);
      if (text === null) return;
      setState({ text: text || null });
      if (!text) return tell("text", "There is no text in that picture", true);
      await dock.copyText(text);
      tell("text", "Copied. You can also select a part of it");
    } finally {
      setState({ reading: false });
    }
  };
  if (from === "dialog") await aside("text", read);
  else await attempt("text", read);
}

export const clearText = () => setState({ text: null });
