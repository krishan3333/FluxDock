import { Keyboard } from "lucide-react";
import { useEffect, useState } from "react";
import { useDockStore } from "../../stores/dockStore";
import { useLauncherStore } from "../../stores/launcherStore";
import { shortcutFrom } from "../../utils/shortcut";

type Name = "launcherShortcut" | "clipboardShortcut";

const READY = { launcherShortcut: "shortcutReady", clipboardShortcut: "clipboardShortcutReady" } as const;

/** Shows a global shortcut and records a new one. */
export function ShortcutButton({ name = "launcherShortcut" }: { name?: Name }) {
  const shortcut = useDockStore((state) => state.preferences[name]);
  const setPreferences = useDockStore((state) => state.setPreferences);
  const available = useLauncherStore((state) => state[READY[name]]);
  const [recording, setRecording] = useState(false);

  useEffect(() => {
    if (!recording) return;
    const onKey = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopPropagation();
      if (event.key === "Escape") return setRecording(false);
      const keys = shortcutFrom(event);
      if (!keys) return;
      setRecording(false);
      setPreferences({ [name]: keys }).then(
        () => useLauncherStore.setState({ [READY[name]]: true, problem: null }),
        (error: unknown) => useLauncherStore.setState({ problem: String(error) }),
      );
    };
    // Before the search box sees it.
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [name, recording, setPreferences]);

  return (
    <button
      type="button"
      aria-label={recording ? "Press the new shortcut" : `Change the shortcut, now ${shortcut}`}
      className={`flex h-8 items-center gap-2 rounded-lg px-2.5 text-[11px] transition-colors duration-100 hover:bg-tint/8 ${
        recording ? "text-accent" : available ? "text-ink-muted" : "text-warning"
      }`}
      onClick={() => setRecording(!recording)}
    >
      <Keyboard size={15} strokeWidth={1.75} />
      {recording ? "Press new shortcut" : available ? shortcut : `${shortcut} is taken`}
    </button>
  );
}
