import { Check, Copy, Pipette } from "lucide-react";
import { useState } from "react";
import { useDockStore } from "../../../stores/dockStore";
import { copyText, pickColor, useToolsStore } from "../../../stores/toolsStore";
import { colorTexts } from "../../../utils/colors";
import { HubButton, Tile } from "../parts";
import { Notice } from "./Notice";

const WAYS = ["hex", "rgb", "hsl"] as const;

/** Any colour on the screen, written in the usual ways. */
export function ColorTile() {
  const colors = useDockStore((state) => state.preferences.recentColors);
  const notice = useToolsStore((state) => state.notice);
  const [chosen, setChosen] = useState<string | null>(null);
  const [copied, setCopied] = useState<string | null>(null);
  const color = chosen && colors.includes(chosen) ? chosen : colors[0];
  const failed = notice?.tool === "color" && notice.problem;
  const justCopied = notice?.tool === "color" && !notice.problem ? copied : null;
  return (
    <Tile className="flex h-full flex-col p-3.5">
      <div className="flex items-center justify-between gap-2">
        <h3 className="text-[13px] font-semibold">Colour picker</h3>
        <HubButton primary={!color} icon={Pipette} className="h-8!" onClick={() => void pickColor()}>
          Pick
        </HubButton>
      </div>
      {color ? (
        <>
          <div className="mt-3 flex gap-3">
            <div
              role="img"
              aria-label={`The colour ${color}`}
              className="ring-line w-[84px] shrink-0 rounded-[14px] ring-1 transition-colors duration-200"
              style={{ background: color }}
            />
            <div className="min-w-0 flex-1">
              {WAYS.map((way) => {
                const text = colorTexts(color)[way];
                return (
                  <button
                    key={way}
                    type="button"
                    aria-label={`Copy ${text}`}
                    className="group/way flex h-8 w-full items-center gap-2 rounded-[10px] px-2 text-left transition-colors duration-100 hover:bg-tint/8"
                    onClick={() => {
                      setCopied(text);
                      void copyText("color", text);
                    }}
                  >
                    <span className="text-ink-muted w-7 shrink-0 text-[10px] font-semibold tracking-wide">{way.toUpperCase()}</span>
                    <span className="min-w-0 flex-1 truncate tabular-nums">{text}</span>
                    {justCopied === text ? (
                      <Check size={13} strokeWidth={2.4} className="text-accent shrink-0" />
                    ) : (
                      <Copy size={13} strokeWidth={1.9} className="text-ink-muted shrink-0 opacity-50 group-hover/way:opacity-100" />
                    )}
                  </button>
                );
              })}
            </div>
          </div>
          {colors.length > 1 && (
            <div role="group" aria-label="Picked before" className="mt-3 flex gap-2">
              {colors.map((known) => (
                <button
                  key={known}
                  type="button"
                  aria-label={known}
                  aria-pressed={known === color}
                  title={known.toUpperCase()}
                  className={`size-6 rounded-full ring-1 transition duration-150 hover:scale-110 active:scale-95 ${
                    known === color ? "ring-accent ring-offset-surface ring-2 ring-offset-2" : "ring-line"
                  }`}
                  style={{ background: known }}
                  onClick={() => setChosen(known)}
                />
              ))}
            </div>
          )}
        </>
      ) : (
        <p className="text-ink-muted mt-2 leading-relaxed">
          Point anywhere on the screen. A magnifier shows every single dot, and the arrow keys move by one.
        </p>
      )}
      {failed ? <Notice tool="color" className="mt-2" /> : <span role="status" className="sr-only">{justCopied && `Copied ${justCopied}`}</span>}
    </Tile>
  );
}
