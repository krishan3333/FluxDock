import { Plus, Search } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { useDockStore } from "../../stores/dockStore";
import { useLauncherStore } from "../../stores/launcherStore";
import { applicationId } from "../../utils/apps";
import { search } from "../../utils/fuzzy";
import { AppImage } from "../common/AppImage";

/** As many as fit without looking for icons that are never seen. */
const SHOWN = 6;

interface AppPickerProps {
  label: string;
  /** Identifiers that are already on the list. */
  except: readonly string[];
  onPick: (id: string) => void;
}

/** Finds an application among the open and the installed ones. */
export function AppPicker({ label, except, onPick }: AppPickerProps) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const installed = useLauncherStore((state) => state.apps);
  const docked = useDockStore((state) => state.apps);

  const candidates = useMemo(() => {
    const open = docked.map(({ id, name }) => ({ id: applicationId(id), name }));
    const known = new Map([...(installed ?? []), ...open].map((app) => [app.id, app]));
    for (const id of except) known.delete(id);
    return [...known.values()];
  }, [installed, docked, except]);
  const found = useMemo(
    () => (query.trim() ? search(query, candidates) : candidates).slice(0, SHOWN),
    [query, candidates],
  );

  useEffect(() => {
    if (!open) return;
    input.current?.focus();
    panel.current?.scrollIntoView({ block: "nearest" });
  }, [open]);

  const close = () => {
    setOpen(false);
    setQuery("");
  };
  const pick = (id: string) => {
    onPick(id);
    close();
  };

  if (!open) {
    return (
      <button
        type="button"
        className="text-ink-muted hover:text-ink hover:bg-tint/4 flex h-11 w-full items-center gap-2.5 rounded-b-xl px-4 transition-colors duration-150"
        onClick={() => setOpen(true)}
      >
        <Plus size={15} strokeWidth={1.75} />
        {label}
      </button>
    );
  }
  return (
    <div
      ref={panel}
      className="scroll-mb-4 p-2"
      onKeyDown={(event) => {
        if (event.key === "Escape") close();
        if (event.key === "Enter" && event.target === input.current && found[0]) pick(found[0].id);
      }}
    >
      <label className="bg-tint/6 flex h-9 items-center gap-2.5 rounded-lg px-3">
        <Search size={15} strokeWidth={1.75} className="text-ink-muted" />
        <input
          ref={input}
          type="text"
          aria-label={label}
          placeholder="Search applications"
          spellCheck={false}
          value={query}
          className="placeholder:text-ink-muted min-w-0 flex-1 bg-transparent outline-none"
          onChange={(event) => setQuery(event.target.value)}
        />
        <button type="button" className="text-ink-muted hover:text-ink text-[12px]" onClick={close}>
          Cancel
        </button>
      </label>
      <ul className="mt-1">
        {found.map((app) => (
          <li key={app.id}>
            <button
              type="button"
              className="hover:bg-tint/8 flex h-9 w-full items-center gap-2.5 rounded-lg px-3 text-left"
              onClick={() => pick(app.id)}
            >
              <AppImage id={app.id} size={18} />
              <span className="truncate">{app.name}</span>
            </button>
          </li>
        ))}
        {found.length === 0 && <li className="text-ink-muted px-3 py-2">Nothing found</li>}
      </ul>
    </div>
  );
}
