import { Keyboard, X } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useDockStore } from "../../stores/dockStore";
import { useLauncherStore } from "../../stores/launcherStore";
import type { ShortcutsReady } from "../../types/ipc";
import { shortcutFrom } from "../../utils/shortcut";

type Name = "launcherShortcut" | "clipboardShortcut" | "hubShortcut" | "switcherShortcut" | "previewShortcut";

/** Whether another program has the keys. */
const READY: Record<Name, keyof ShortcutsReady> = {
  launcherShortcut: "shortcutReady",
  clipboardShortcut: "clipboardShortcutReady",
  hubShortcut: "hubShortcutReady",
  switcherShortcut: "switcherShortcutReady",
  previewShortcut: "previewShortcutReady",
};

interface ShortcutButtonProps {
  name?: Name;
  /** Told why new keys were refused, and `null` once some were taken. In the launcher it has a place of its own. */
  onProblem?: (problem: string | null) => void;
}

const tellLauncher = (problem: string | null) => useLauncherStore.setState({ problem });

/** Shows a global shortcut and records a new one. */
export function ShortcutButton({ name = "launcherShortcut", onProblem = tellLauncher }: ShortcutButtonProps) {
  const shortcut = useDockStore((state) => state.preferences[name]);
  const setPreferences = useDockStore((state) => state.setPreferences);
  const ready = READY[name];
  const available = useLauncherStore((state) => state[ready]);
  const [recording, setRecording] = useState(false);

  const save = useCallback(
    (keys: string) => {
      setPreferences({ [name]: keys }).then(
        () => {
          useLauncherStore.setState({ [ready]: true });
          onProblem(null);
        },
        (error: unknown) => onProblem(String(error)),
      );
    },
    [name, onProblem, ready, setPreferences],
  );

  useEffect(() => {
    if (!recording) return;
    const onKey = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopPropagation();
      if (event.key === "Escape") return setRecording(false);
      const keys = shortcutFrom(event);
      if (!keys) return;
      setRecording(false);
      save(keys);
    };
    // Before the search box sees it.
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [recording, save]);

  const button = (
    <button
      type="button"
      aria-label={recording ? "Press the new shortcut" : shortcut ? `Change the shortcut, now ${shortcut}` : "Set a shortcut"}
      className={`flex h-8 items-center gap-2 rounded-lg px-2.5 text-[11px] transition-colors duration-100 hover:bg-tint/8 ${
        recording ? "text-accent" : available ? "text-ink-muted" : "text-warning"
      }`}
      onClick={() => setRecording(!recording)}
    >
      <Keyboard size={15} strokeWidth={1.75} />
      {recording ? "Press new shortcut" : !shortcut ? "Set a shortcut" : available ? shortcut : `${shortcut} is taken`}
    </button>
  );
  const canDoWithout = name !== "launcherShortcut" && name !== "clipboardShortcut";
  if (!canDoWithout || !shortcut || recording) return button;
  return (
    <div className="flex items-center">
      {button}
      <button
        type="button"
        aria-label={`Remove the shortcut ${shortcut}`}
        className="text-ink-muted hover:text-ink grid size-8 place-items-center rounded-lg transition-colors duration-100 hover:bg-tint/8"
        onClick={() => save("")}
      >
        <X size={14} />
      </button>
    </div>
  );
}
