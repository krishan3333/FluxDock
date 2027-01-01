import { ArrowDownUp, BrainCircuit, Cpu, Gpu, HardDrive, MemoryStick } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { activity } from "../../services/activity";
import { useIslandStore } from "../../stores/islandStore";
import type { Activity, Drive } from "../../types/ipc";
import { bytes, percent, rate, topOf } from "../../utils/activity";
import { Drives } from "./activity/Drives";
import { INTERVAL, Meter, READINGS } from "./activity/Meter";
import { Programs } from "./activity/Programs";
import { Problem } from "./parts";

type Reading = Omit<Activity, "programs" | "drives">;

/** Below this, a graph of rates would make a mountain of a molehill. */
const LEAST_RATE = 1024 ** 2;

/** Measures while the page is open and can be seen, one reading at a time. */
function useReadings() {
  const visible = useIslandStore((state) => state.visible);
  const [readings, setReadings] = useState<Reading[]>([]);
  const [latest, setLatest] = useState<Activity | null>(null);
  /** Why the last reading failed. */
  const [failed, setFailed] = useState<string | null>(null);

  useEffect(() => {
    if (!visible) return;
    let current = true;
    let timer: ReturnType<typeof setTimeout>;
    const read = async () => {
      try {
        const next = await activity.read();
        if (!current) return;
        setLatest(next);
        setFailed(null);
        setReadings((readings) => [...readings.slice(1 - READINGS), next]);
      } catch (error) {
        console.error("Could not measure", error);
        if (current) setFailed(String(error));
      }
      if (current) timer = setTimeout(() => (reading = read()), INTERVAL);
    };
    let reading = read();
    return () => {
      current = false;
      clearTimeout(timer);
      // One that is on its way would start it all again.
      void reading.then(activity.stop).catch((error: unknown) => console.warn("Could not stop measuring", error));
    };
  }, [visible]);

  return { readings, latest, failed };
}

export default function ActivityPage() {
  const { readings, latest, failed } = useReadings();
  const [trouble, setProblem] = useState<string | null>(null);
  const problem = trouble ?? failed;
  const [drives, setDrives] = useState<Drive[]>([]);
  const letters = latest?.drives;
  const asked = useRef(0);

  useEffect(() => {
    if (letters === undefined) return;
    const current = ++asked.current;
    activity.drives().then(
      (drives) => current === asked.current && setDrives(drives),
      (error: unknown) => console.error("Could not read the drives", error),
    );
  }, [letters]);

  if (!latest) return problem ? <Problem>{problem}</Problem> : <Waiting />;
  const values = (key: keyof Reading) => readings.map((reading) => reading[key]);
  const both = readings.map(({ received, sent }) => (received === null || sent === null ? null : received + sent));
  const neural = latest.neural !== null;
  // Five share two rows evenly, and so do six.
  const last = neural ? "col-span-2" : "col-span-3";
  return (
    <>
      {problem && <Problem>{problem}</Problem>}
      <div className="mb-4 grid grid-cols-6 gap-2.5">
        <div className="col-span-2">
          <Meter icon={Cpu} name="Processor" values={values("processor")} top={100} format={percent} />
        </div>
        <div className="col-span-2">
          <Meter
            icon={MemoryStick}
            name="Memory"
            values={values("memoryUsed").map((used) => ((used ?? 0) / Math.max(1, latest.memoryTotal)) * 100)}
            top={100}
            format={percent}
            detail={`${bytes(latest.memoryUsed)} of ${bytes(latest.memoryTotal)}`}
          />
        </div>
        <div className="col-span-2">
          <Meter
            icon={Gpu}
            name="Graphics"
            values={values("graphics")}
            top={100}
            format={percent}
            detail={latest.graphicsHeat !== null ? `${latest.graphicsHeat} °C` : null}
          />
        </div>
        {neural && (
          <div className="col-span-2">
            <Meter icon={BrainCircuit} name="AI processor" values={values("neural")} top={100} format={percent} />
          </div>
        )}
        <div className={last}>
          <Meter icon={HardDrive} name="Disk" values={values("disk")} top={topOf(values("disk"), LEAST_RATE)} format={rate} />
        </div>
        <div className={last}>
          <Meter
            icon={ArrowDownUp}
            name="Network"
            values={both}
            top={topOf(both, LEAST_RATE / 8)}
            format={rate}
            detail={
              latest.received !== null && latest.sent !== null
                ? `↓ ${rate(latest.received)}  ↑ ${rate(latest.sent)}`
                : null
            }
          />
        </div>
      </div>
      <Programs programs={latest.programs} onProblem={setProblem} />
      <Drives
        drives={drives}
        onOpen={(letter) => {
          setProblem(null);
          activity.openDrive(letter).catch((error: unknown) => setProblem(String(error)));
        }}
      />
    </>
  );
}

/** The first reading takes half a second; the page keeps its shape meanwhile. */
function Waiting() {
  return (
    <div role="status" aria-label="Measuring" className="grid grid-cols-6 gap-2.5">
      {[2, 2, 2, 3, 3].map((span, index) => (
        <div key={index} className="tile h-[108px] opacity-60" style={{ gridColumn: `span ${span}` }} />
      ))}
    </div>
  );
}
