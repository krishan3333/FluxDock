import { Sun, SunDim } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { useLevelSender } from "../../../hooks/useLevelSender";
import { useMuffled } from "../../../hooks/useMuffled";
import { usePoll } from "../../../hooks/usePoll";
import { controls } from "../../../services/controls";
import { on } from "../../../services/dock";
import { system } from "../../../services/system";
import type { ScreenLevel } from "../../../types/ipc";
import { Slider } from "../../common/Slider";
import { Tile } from "../parts";

const BUILT_IN = "built-in";
/** Keys on the keyboard change that one. Asking the others is slow. */
const INTERVAL = 2000;
/** An answer this soon after a change may still be from before it. */
const SETTLE_MS = 1000;

let last: ScreenLevel[] | null = null;

/** The screens that let programs change how bright they are. */
function useScreens() {
  const [screens, setScreens] = useState(last);
  const [failed, setFailed] = useState(false);
  const touched = useRef(-SETTLE_MS);
  const send = useLevelSender(controls.setScreen);

  const show = useCallback((change: (screens: ScreenLevel[] | null) => ScreenLevel[] | null) => {
    setScreens((screens) => (last = change(screens)));
  }, []);

  useEffect(() => {
    let current = true;
    const look = async () => {
      const asked = performance.now();
      try {
        const next = await controls.screens();
        if (current && touched.current < asked) show(() => next);
      } catch (error) {
        console.warn("No answer about the brightness", error);
        if (current) show((screens) => screens ?? []);
      }
    };
    void look();
    const listening = on("dock:displays", () => void look());
    return () => {
      current = false;
      void listening.then((stop) => stop());
    };
  }, [show]);

  const level = (id: string, level: number) =>
    show((screens) => screens && screens.map((screen) => (screen.id === id ? { ...screen, level } : screen)));

  usePoll(async () => {
    const asked = performance.now();
    if (!last?.some(({ id }) => id === BUILT_IN) || asked - touched.current < SETTLE_MS) return;
    const next = await system.brightness().catch(() => null);
    if (next !== null && touched.current < asked) level(BUILT_IN, next);
  }, INTERVAL);

  const change = (id: string, next: number) => {
    touched.current = performance.now();
    level(id, next);
    setFailed(false);
    send(id, next).catch((error: unknown) => {
      console.error("The brightness did not change", error);
      setFailed(true);
    });
  };
  return { screens, failed, change };
}

/** One slider for each screen. */
export function BrightnessTile() {
  const { screens, failed, change } = useScreens();
  useMuffled("brightness");
  const only = screens?.length === 1 ? screens[0] : undefined;
  const none = screens?.length === 0;
  return (
    <Tile className="px-3.5 pt-2.5 pb-3">
      <div className={`mb-1 flex h-7 items-center justify-between gap-3 ${none ? "opacity-45" : ""}`}>
        <h3 className="text-[13px] font-medium">Brightness</h3>
        {only && <span className="text-ink-muted truncate text-[11px]">{only.name}</span>}
      </div>
      {none && (
        <p className="text-ink-muted flex min-h-8 items-center leading-4">Your screen can only be changed with its own buttons</p>
      )}
      {/* Keeps the height while the screens are asked. */}
      {!screens && <div className="h-8" />}
      {screens?.map(({ id, name, level }) => {
        const Icon = level < 50 ? SunDim : Sun;
        return (
          <div key={id}>
            {!only && <div className="text-ink-muted mt-0.5 -mb-0.5 truncate text-[11px]">{name}</div>}
            <div className="flex items-center gap-2.5">
              <span className="-ml-1.5 grid size-8 shrink-0 place-items-center">
                <Icon size={17} strokeWidth={1.75} />
              </span>
              <Slider
                thick
                label={only ? "Brightness" : `Brightness of ${name}`}
                value={level}
                onChange={(next) => change(id, next)}
              />
              <span className="w-8 text-right font-semibold tabular-nums">{level}%</span>
            </div>
          </div>
        );
      })}
      {failed && (
        <p role="status" className="text-warning text-[11px]">
          The brightness could not be changed
        </p>
      )}
    </Tile>
  );
}
