type Keys = Pick<KeyboardEvent, "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">;

/**
 * Writes a key press the way `settings/shortcut.rs` reads it, or `null` while
 * only modifiers are held or the key is not supported.
 */
export function shortcutFrom({ code, ctrlKey, altKey, shiftKey, metaKey }: Keys): string | null {
  const key = /^(?:Key([A-Z])|Digit(\d)|(F\d{1,2})|(Space))$/.exec(code)?.slice(1).find(Boolean);
  if (!key) return null;
  if (!ctrlKey && !altKey && !metaKey && !/^F\d/.test(key)) return null;
  return [ctrlKey && "Ctrl", altKey && "Alt", shiftKey && "Shift", metaKey && "Win", key]
    .filter(Boolean)
    .join("+");
}
