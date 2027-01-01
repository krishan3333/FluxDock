import type { Program } from "../types/ipc";

const UNITS = ["KB", "MB", "GB", "TB"];

/** Such as `1.2 GB`. Three digits are enough to tell things apart. */
export function bytes(value: number): string {
  let amount = value / 1024;
  let unit = 0;
  while (amount >= 999.5 && unit < UNITS.length - 1) {
    amount /= 1024;
    unit++;
  }
  const digits = unit > 0 && amount < 99.95 ? 1 : 0;
  return `${amount.toFixed(digits)} ${UNITS[unit]}`;
}

export const rate = (value: number) => `${bytes(value)}/s`;

export const percent = (value: number) => `${Math.round(value)}%`;

export type SortKey = "name" | "processor" | "memory" | "transferred";

export interface Sort {
  key: SortKey;
  /** The other way around: from Z to A, or from the least. */
  reversed: boolean;
}

export function sortPrograms(programs: readonly Program[], { key, reversed }: Sort): Program[] {
  const by = (a: Program, b: Program) => {
    const first = key === "name" ? 0 : b[key] - a[key];
    return first || (key === "processor" ? b.memory - a.memory : 0) || a.name.localeCompare(b.name);
  };
  const sorted = [...programs].sort(by);
  return reversed ? sorted.reverse() : sorted;
}

/** By name or file, without regard to case. */
export function findPrograms(programs: readonly Program[], text: string): Program[] {
  const wanted = text.trim().toLocaleLowerCase();
  if (!wanted) return [...programs];
  return programs.filter(({ id, name }) => name.toLocaleLowerCase().includes(wanted) || id.includes(wanted));
}

/**
 * Keeps an earlier order, so that nothing moves away from under the pointer.
 * New ones come last.
 */
export function inOrder(programs: readonly Program[], order: readonly string[]): Program[] {
  const place = new Map(order.map((id, index) => [id, index]));
  const at = ({ id }: Program) => place.get(id) ?? order.length;
  return [...programs].sort((a, b) => at(a) - at(b));
}

/** The top of a graph of rates, which has no natural one. */
export function topOf(values: readonly (number | null)[], least: number): number {
  return Math.max(least, ...values.map((value) => value ?? 0)) * 1.1;
}
