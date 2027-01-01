import { Power, X } from "lucide-react";
import { type KeyboardEvent, useRef, useState } from "react";
import { runRow } from "../../stores/launcherActions";
import type { PowerAction } from "../../types/ipc";
import { useDoubt } from "../../utils/confirm";
import { POWER_ICONS } from "./ActionRow";

const ACTIONS: { action: PowerAction; name: string; /** Open programs may have unsaved work. */ ends?: boolean }[] = [
  { action: "lock", name: "Lock" },
  { action: "sleep", name: "Sleep" },
  { action: "hibernate", name: "Hibernate" },
  { action: "signOut", name: "Sign out", ends: true },
  { action: "restart", name: "Restart", ends: true },
  { action: "shutDown", name: "Shut down", ends: true },
];

interface PowerMenuProps {
  open: boolean;
  onOpen: (open: boolean) => void;
}

/** Takes the place of the rest of the footer while it is open. */
export function PowerMenu({ open, onOpen }: PowerMenuProps) {
  const [asking, setAsking] = useState<PowerAction | null>(null);
  const doubt = useDoubt();
  /** Its button gets the keyboard back. */
  const closed = useRef(false);
  const close = () => {
    closed.current = true;
    onOpen(false);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== "Escape") return;
    event.stopPropagation(); // It would close the launcher.
    if (asking) setAsking(null);
    else close();
  };
  if (!open) {
    return (
      <button
        type="button"
        autoFocus={closed.current}
        aria-label="Power"
        title="Power"
        aria-expanded={false}
        className="text-ink-muted hover:text-ink grid size-9 place-items-center rounded-full transition-colors duration-100 hover:bg-tint/8"
        onClick={() => {
          setAsking(null);
          onOpen(true);
        }}
      >
        <Power size={17} strokeWidth={1.9} />
      </button>
    );
  }
  return (
    <div role="group" aria-label="Power" className="tile-enter flex flex-1 items-center justify-end gap-1" onKeyDown={onKeyDown}>
      {ACTIONS.map(({ action, name, ends }) => {
        const Icon = POWER_ICONS[action];
        const asks = asking === action;
        return (
          <button
            key={action}
            type="button"
            autoFocus={action === "lock"}
            className={`flex h-9 items-center gap-2 rounded-full px-3 text-[12px] transition duration-100 active:scale-95 ${
              asks ? "bg-warning/18 text-warning font-semibold" : "hover:bg-tint/10"
            }`}
            onKeyDown={doubt.onKeyDown}
            onClick={() => {
              if (ends && !asks) {
                doubt.ask();
                return setAsking(action);
              }
              if (asks && doubt.isTooSoon()) return;
              onOpen(false);
              void runRow({ id: action, title: name, hint: "", action: { kind: "power", action } });
            }}
          >
            <Icon size={15} strokeWidth={1.9} className={asks ? "" : "text-ink-muted"} />
            {asks ? `${name}? Click again` : name}
          </button>
        );
      })}
      <button
        type="button"
        aria-label="Close the power menu"
        className="text-ink-muted hover:text-ink ml-1 grid size-9 place-items-center rounded-full transition-colors duration-100 hover:bg-tint/8"
        onClick={close}
      >
        <X size={16} strokeWidth={1.9} />
      </button>
    </div>
  );
}
