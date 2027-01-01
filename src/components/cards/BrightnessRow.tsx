import { Sun } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useLevelSender } from "../../hooks/useLevelSender";
import { useMuffled } from "../../hooks/useMuffled";
import { system } from "../../services/system";
import { Slider } from "../common/Slider";

/** The keys on the keyboard change it too, so the open card looks now and then. */
const INTERVAL = 2000;
/** An answer this soon after a change may still be from before it. */
const SETTLE_MS = 1000;

const send = (_: string, level: number) => system.setBrightness(level);

/** Nothing on screens whose brightness programs cannot change. */
export function BrightnessRow() {
  const [level, setLevel] = useState<number | null>(null);
  const [failed, setFailed] = useState(false);
  const touched = useRef(-SETTLE_MS);
  const sendLevel = useLevelSender(send);
  useMuffled("brightness");

  useEffect(() => {
    let current = true;
    const look = async () => {
      const asked = performance.now();
      if (asked - touched.current < SETTLE_MS) return;
      try {
        const next = await system.brightness();
        if (current && touched.current < asked) setLevel(next);
      } catch (error) {
        console.warn("No answer about the brightness", error);
      }
    };
    void look();
    const timer = setInterval(() => void look(), INTERVAL);
    return () => {
      current = false;
      clearInterval(timer);
    };
  }, []);

  if (level === null) return null;
  return (
    <>
      <div className="mt-2 flex items-center gap-2">
        <Sun size={16} strokeWidth={1.75} className="text-ink-muted shrink-0" />
        <Slider
          label="Brightness"
          value={level}
          onChange={(next) => {
            touched.current = performance.now();
            setLevel(next);
            setFailed(false);
            sendLevel("screen", next).catch((error: unknown) => {
              console.error("The brightness did not change", error);
              touched.current = -SETTLE_MS;
              setFailed(true);
            });
          }}
        />
        <span className="w-9 text-right font-semibold tabular-nums">{level}%</span>
      </div>
      {failed && (
        <p role="status" className="text-warning mt-1 text-[11px]">
          The brightness could not be changed
        </p>
      )}
    </>
  );
}
