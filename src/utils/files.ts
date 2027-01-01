/** The drive and the last two names, which is what tells places apart. */
export function shortFolder(folder: string): string {
  const [drive, ...names] = folder.split("\\").filter(Boolean);
  if (!drive) return "";
  if (names.length === 0) return `${drive}\\`;
  return names.length <= 2 ? `${drive}\\${names.join("\\")}` : `${drive}\\…\\${names.slice(-2).join("\\")}`;
}

const UNITS = ["bytes", "KB", "MB", "GB", "TB"];

/** Counted in 1024s, as File Explorer does. */
export function formatSize(bytes: number, locale?: string): string {
  let unit = 0;
  let size = bytes;
  // 1023.5 KB would be written as 1,024 KB.
  while (size >= 999.5 && unit < UNITS.length - 1) {
    size /= 1024;
    unit++;
  }
  const maximumFractionDigits = unit > 0 && size < 10 ? 1 : 0;
  return `${size.toLocaleString(locale, { maximumFractionDigits })} ${UNITS[unit]}`;
}
