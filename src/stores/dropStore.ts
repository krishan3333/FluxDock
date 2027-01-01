import { create } from "zustand";
import { files } from "../services/files";
import type { Landing } from "../types/ipc";

/** Long enough to read a sentence twice. */
const PROBLEM_TIME = 5_000;

interface DropStore {
  /** What the files that are held over the dock would land on. */
  target: Landing | null;
  /** Why the last ones could not land there. */
  problem: { on: Landing; text: string } | null;
}

export const useDropStore = create<DropStore>()(() => ({ target: null, problem: null }));

const { getState, setState } = useDropStore;

const same = (a: Landing | null, b: Landing | null) =>
  a?.kind === b?.kind && (a?.kind !== "app" || (b?.kind === "app" && a.id === b.id));

/** Parts of the dock that do something with files say so with an attribute. */
export function landingAt(element: Element | null): Landing {
  const target = element?.closest<HTMLElement>("[data-app], [data-bin]");
  if (!target) return { kind: "shelf" };
  return target.dataset.app ? { kind: "app", id: target.dataset.app } : { kind: "bin" };
}

export function aimAt(target: Landing | null) {
  if (!same(getState().target, target)) setState({ target });
}

let forgetting: ReturnType<typeof setTimeout> | undefined;
export function tellProblem(on: Landing, error: unknown) {
  clearTimeout(forgetting);
  setState({ problem: { on, text: String(error) } });
  forgetting = setTimeout(setState, PROBLEM_TIME, { problem: null });
}

export async function land(ticket: number, landing: Landing) {
  setState({ target: null, problem: null });
  try {
    await files.finishDrop(ticket, landing);
  } catch (error) {
    console.warn("The files could not land there", error);
    tellProblem(landing, error);
  }
}
