import type { AssistantId } from "../types/ipc";

export interface Assistant {
  id: AssistantId;
  name: string;
  /** It takes a question in its address. Others need it pasted. */
  asks: boolean;
}

/** In the order they are shown in until the user arranges them. Their addresses are in the backend. */
export const ASSISTANTS: readonly Assistant[] = [
  { id: "chatGpt", name: "ChatGPT", asks: true },
  { id: "claude", name: "Claude", asks: true },
  { id: "gemini", name: "Gemini", asks: false },
  { id: "copilot", name: "Copilot", asks: true },
  { id: "perplexity", name: "Perplexity", asks: true },
  { id: "grok", name: "Grok", asks: true },
  { id: "deepSeek", name: "DeepSeek", asks: false },
  { id: "mistral", name: "Mistral", asks: true },
  { id: "notebookLm", name: "NotebookLM", asks: false },
  { id: "poe", name: "Poe", asks: false },
  { id: "qwen", name: "Qwen", asks: false },
  { id: "kimi", name: "Kimi", asks: false },
  { id: "metaAi", name: "Meta AI", asks: false },
  { id: "huggingFace", name: "Hugging Face", asks: true },
];

/** All of them: those the user moved first, then the others. */
export function arrange(order: readonly AssistantId[]): Assistant[] {
  const moved = order.flatMap((id) => ASSISTANTS.find((assistant) => assistant.id === id) ?? []);
  return [...moved, ...ASSISTANTS.filter((assistant) => !moved.includes(assistant))];
}

/**
 * The order after one was dropped on another. Hidden ones are not on screen, so
 * the places of those that are decide.
 */
export function moveTo(order: readonly AssistantId[], id: AssistantId, target: AssistantId): AssistantId[] {
  const from = order.indexOf(id);
  const to = order.indexOf(target);
  if (from < 0 || to < 0) return [...order];
  const next = order.filter((other) => other !== id);
  next.splice(to, 0, id);
  return next;
}

/** The tile closest to a point, by the middle of each. */
export function nearest(boxes: readonly { left: number; top: number; width: number; height: number }[], x: number, y: number): number {
  let best = -1;
  let least = Infinity;
  boxes.forEach((box, index) => {
    const distance = Math.hypot(box.left + box.width / 2 - x, box.top + box.height / 2 - y);
    if (distance < least) [best, least] = [index, distance];
  });
  return best;
}
