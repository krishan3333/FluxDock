import type { KeyboardLayout, Language } from "../types/ipc";

const UNITS = ["KB/s", "MB/s", "GB/s"];

/** Short enough for the dock: "0 KB/s", "9.4 MB/s", "120 MB/s". */
export function formatSpeed(bytes: number): string {
  let value = bytes / 1024;
  let unit = 0;
  while (value >= 999.5 && unit < UNITS.length - 1) {
    value /= 1024;
    unit++;
  }
  const text = unit > 0 && value < 9.95 ? value.toFixed(1) : String(Math.round(value));
  return `${text} ${UNITS[unit]}`;
}

/** The layout in use, as far as it is known. */
export const currentLayout = ({ current, layouts }: Language): KeyboardLayout | undefined =>
  layouts.find(({ id }) => id === current) ?? layouts[0];

/** With two there is nothing to choose: a click changes to the other one. */
export function otherLayout(language: Language): KeyboardLayout | undefined {
  if (language.layouts.length !== 2) return undefined;
  return language.layouts.find((layout) => layout !== currentLayout(language));
}

/** What fits into the little circle on an icon. */
export const badgeText = (count: number) => (count > 99 ? "99+" : String(count));
