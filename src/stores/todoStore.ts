import { create } from "zustand";
import { on } from "../services/dock";
import { todos } from "../services/todos";
import type { Todo, TodoAction } from "../types/ipc";

interface TodoStore {
  items: Todo[];
  /** Something the user should know, such as a change that was refused. */
  problem: string | null;
  /** Never rejects; the problem is kept for whoever shows the list. */
  change: (action: TodoAction) => Promise<boolean>;
}

export const useTodoStore = create<TodoStore>()((set) => ({
  items: [],
  problem: null,
  change: async (action) => {
    try {
      await todos.change(action);
      set({ problem: null });
      return true;
    } catch (error) {
      console.error("Could not change the to-do list", error);
      set({ problem: String(error) });
      return false;
    }
  },
}));

/** The reminder to answer first. */
export const ringingTodo = ({ items }: Pick<TodoStore, "items">) => items.find(({ ringing }) => ringing);
export const countRinging = ({ items }: Pick<TodoStore, "items">) => items.filter(({ ringing }) => ringing).length;

/** Subscribes before reading the initial state so no change can be missed. */
export async function connectTodos(): Promise<void> {
  await on("todos:changed", ({ items }) => useTodoStore.setState({ items }));
  useTodoStore.setState(await todos.list());
}
