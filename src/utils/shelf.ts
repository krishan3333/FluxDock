import type { ShelfItem } from "../types/ipc";

/** "1 file was", "3 files were": how many, as the beginning of a sentence. */
export const countFiles = (count: number) => (count === 1 ? "1 file was" : `${count} files were`);

/** For screen readers, who cannot see the icon. */
export function describeItem({ name, folder, kind }: ShelfItem): string {
  const what = { file: "file", folder: "folder", missing: "missing" }[kind];
  return [name, what, folder && `in ${folder}`].filter(Boolean).join(", ");
}
