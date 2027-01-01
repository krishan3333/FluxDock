import { HardDrive, Network, Usb } from "lucide-react";
import type { Drive } from "../../../types/ipc";
import { bytes } from "../../../utils/activity";
import { Section } from "../parts";

const ICONS = { fixed: HardDrive, removable: Usb, network: Network };
/** Windows itself warns at this point. */
const NEARLY_FULL = 0.9;

interface DrivesProps {
  drives: Drive[];
  onOpen: (letter: string) => void;
}

/** Each opens in File Explorer. */
export function Drives({ drives, onOpen }: DrivesProps) {
  if (drives.length === 0) return null;
  return (
    <Section title="Drives">
      <div className="grid grid-cols-2 gap-2.5">
        {drives.map(({ letter, kind, name, space }) => {
          const Icon = ICONS[kind];
          const [free, total] = space ?? [0, 0];
          const used = total > 0 ? 1 - free / total : 0;
          const full = used >= NEARLY_FULL;
          const detail = space ? `${bytes(free)} free of ${bytes(total)}` : "Does not answer";
          return (
            <button
              key={letter}
              type="button"
              aria-label={`Open ${name} (${letter}:) in File Explorer, ${detail}${full ? ", nearly full" : ""}`}
              className="tile group flex items-center gap-3 p-3 text-left transition duration-150 odd:last:col-span-2 hover:brightness-110 active:scale-[0.985]"
              onClick={() => onOpen(letter)}
            >
              <span className="bg-accent/14 text-accent grid size-9 shrink-0 place-items-center rounded-xl">
                <Icon size={17} strokeWidth={1.9} />
              </span>
              <span className="min-w-0 flex-1">
                <span className="flex items-baseline gap-1.5">
                  <span className="truncate text-[13px] font-medium">{name}</span>
                  <span className="text-ink-muted">{letter}:</span>
                  {space && (
                    <span className={`ml-auto tabular-nums ${full ? "text-warning font-semibold" : "text-ink-muted"}`}>
                      {full ? `Nearly full, ${Math.floor(used * 100)}%` : `${Math.round(used * 100)}%`}
                    </span>
                  )}
                </span>
                <span className="mt-1.5 block h-1.5 overflow-hidden rounded-full bg-tint/10">
                  <span
                    className={`block h-full rounded-full transition-[width] duration-500 ease-out ${
                      full ? "bg-warning" : "from-accent-2 to-accent bg-linear-to-r"
                    }`}
                    style={{ width: `${used * 100}%` }}
                  />
                </span>
                <span className="text-ink-muted mt-1 block truncate text-[11px] tabular-nums">{detail}</span>
              </span>
            </button>
          );
        })}
      </div>
    </Section>
  );
}
