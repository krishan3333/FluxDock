import { useState } from "react";
import type { AppTime } from "../../../types/ipc";
import { timeText } from "../../../utils/screenTime";
import { AppImage } from "../../common/AppImage";
import { HubButton, Section, Tile } from "../parts";

const FEW = 6;
const MINUTE = 60_000;

/** The applications of a period, the most used first. */
export function AppTimes({ apps }: { apps: AppTime[] }) {
  const [all, setAll] = useState(false);
  const counted = apps.filter(({ front, behind }) => front >= MINUTE || behind >= MINUTE);
  const shown = all ? counted : counted.slice(0, FEW);
  const most = Math.max(1, ...counted.map(({ front }) => front));
  if (counted.length === 0) return null;
  return (
    <Section
      title="Applications"
      aside={
        counted.length > FEW && (
          <HubButton className="h-6! px-2.5! text-[11px]" aria-expanded={all} onClick={() => setAll(!all)}>
            {all ? "Show fewer" : `Show all ${counted.length}`}
          </HubButton>
        )
      }
    >
      <Tile className="p-1.5">
        <ul>
          {shown.map(({ id, name, front, behind }) => (
            <li
              key={name}
              className="flex h-12 items-center gap-3 rounded-[10px] px-2.5 transition-colors duration-100 hover:bg-tint/7"
            >
              <AppImage id={id} size={26} />
              <span className="w-44 min-w-0 shrink-0">
                <span className="block truncate text-[13px]">{name}</span>
                {behind >= MINUTE && (
                  <span className="text-ink-muted block truncate text-[11px] tabular-nums">
                    {timeText(behind)} in the background
                  </span>
                )}
              </span>
              <span aria-hidden className="h-1.5 flex-1 overflow-hidden rounded-full bg-tint/8">
                <span
                  className="from-accent-2 to-accent block h-full rounded-full bg-linear-to-r transition-[width] duration-300 ease-out"
                  style={{ width: front > 0 ? `max(6px, ${(front / most) * 100}%)` : 0 }}
                />
              </span>
              <span className={`w-20 shrink-0 text-right tabular-nums ${front > 0 ? "text-[13px]" : "text-ink-muted"}`}>
                {timeText(front)}
              </span>
            </li>
          ))}
        </ul>
      </Tile>
    </Section>
  );
}
