import { useEffect, useState } from "react";
import { dock } from "../services/dock";
import { applicationId } from "../utils/apps";

/** Icons are extracted once per application and kept for the session. */
const pending = new Map<string, Promise<void>>();
const loaded = new Map<string, string | null>();

/** Tray icons get a new id with every new picture: `tray:icon:picture`. */
const latest = new Map<string, string>();
const trayIcon = (id: string) => /^tray:\d+/.exec(id)?.[0];

/** The old picture is shown until the new one is there, and then let go. */
function replaceOlder(id: string) {
  const icon = trayIcon(id);
  if (!icon) return;
  const old = latest.get(icon);
  latest.set(icon, id);
  if (!old || old === id) return;
  const url = loaded.get(old);
  if (url) URL.revokeObjectURL(url);
  loaded.delete(old);
  pending.delete(old);
}

function loadIcon(id: string): Promise<void> {
  const known = pending.get(id);
  if (known) return known;
  const loading = dock
    .icon(id)
    .then((bytes) => URL.createObjectURL(new Blob([bytes], { type: "image/png" })))
    .catch((error: unknown) => {
      console.warn("No icon for", id, error);
      return null;
    })
    .then((url) => {
      loaded.set(id, url);
      replaceOlder(id);
    });
  pending.set(id, loading);
  return loading;
}

/**
 * `undefined` while loading, `null` when the application has no icon. Nothing
 * is loaded until `wanted`.
 */
export function useAppIcon(iconId: string, wanted = true): string | null | undefined {
  const id = applicationId(iconId);
  const [, refresh] = useState(0);
  useEffect(() => {
    if (!wanted || loaded.has(id)) return;
    let current = true;
    void loadIcon(id).then(() => current && refresh((count) => count + 1));
    return () => {
      current = false;
    };
  }, [id, wanted]);
  return loaded.get(loaded.has(id) ? id : (latest.get(trayIcon(id) ?? "") ?? id));
}
