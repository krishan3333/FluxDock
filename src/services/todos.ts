import { invoke } from "@tauri-apps/api/core";
import type { TodoAction, Todos } from "../types/ipc";

/** Typed wrappers around the to-do list's commands. */
export const todos = {
  list: () => invoke<Todos>("todos"),
  change: (action: TodoAction) => invoke<void>("change_todos", { action }),
};
