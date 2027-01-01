import { invoke } from "@tauri-apps/api/core";
import type { AssistantId } from "../types/ipc";

/** Opens an assistant in the browser. Tells whether the question was copied instead of given along. */
export const askAssistant = (assistant: AssistantId, question: string) =>
  invoke<boolean>("ask_assistant", { assistant, question });
