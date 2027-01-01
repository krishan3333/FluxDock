// What the volume card and the hub's sound page share.
import { Bell, Check, Volume2, VolumeX } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { useLevelSender } from "../../hooks/useLevelSender";
import { system } from "../../services/system";
import type { Mixer, MixerApp, Output } from "../../types/ipc";
import { AppImage } from "../common/AppImage";
import { IconButton } from "../common/IconButton";
import { Slider } from "../common/Slider";

/** Programs come and go without notice, so this looks now and then. */
const INTERVAL = 1500;
/** An answer this soon after a change may still be from before it. */
const SETTLE_MS = 600;

/** Where sound goes and the programs that make it, for as long as this is on screen. */
export function useMixer() {
  const [mixer, setMixer] = useState<Mixer | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const sendLevel = useLevelSender(system.setAppVolume);
  const touched = useRef(0);
  const mounted = useRef(true);

  const look = useCallback(async () => {
    const asked = performance.now();
    if (asked - touched.current < SETTLE_MS) return;
    try {
      const next = await system.mixer();
      if (mounted.current && touched.current < asked) setMixer(next);
    } catch (error) {
      console.warn("No answer from the mixer", error);
    }
  }, []);

  useEffect(() => {
    mounted.current = true;
    void look();
    const timer = setInterval(() => void look(), INTERVAL);
    return () => {
      mounted.current = false;
      clearInterval(timer);
    };
  }, [look]);

  /** Shown at once; the next look confirms or corrects it. */
  const change = (show: (mixer: Mixer) => Mixer, action: Promise<void>, failure: string) => {
    touched.current = performance.now();
    setMixer((mixer) => mixer && show(mixer));
    setProblem(null);
    action.catch((error: unknown) => {
      console.error(failure, error);
      touched.current = 0;
      if (!mounted.current) return;
      setProblem(failure);
      void look();
    });
  };
  const changeApp = (id: string, now: Partial<MixerApp>, action: Promise<void>) =>
    change(
      (mixer) => ({ ...mixer, apps: mixer.apps.map((app) => (app.id === id ? { ...app, ...now } : app)) }),
      action,
      "That volume could not be changed",
    );

  return {
    mixer,
    problem,
    setOutput: (id: string) =>
      change(
        (mixer) => ({ ...mixer, outputs: mixer.outputs.map((output) => ({ ...output, current: output.id === id })) }),
        system.setOutput(id),
        "Windows did not switch to that device",
      ),
    setLevel: ({ id, muted }: MixerApp, level: number) =>
      changeApp(id, { level, muted: muted && level === 0 }, sendLevel(id, level)),
    setMuted: ({ id }: MixerApp, muted: boolean) => changeApp(id, { muted }, system.setAppMuted(id, muted)),
  };
}

interface OutputsProps {
  outputs: Output[];
  /** Of each one. */
  className?: string;
  onChange: (id: string) => void;
}

/** One of these is always chosen. */
export function Outputs({ outputs, className = "", onChange }: OutputsProps) {
  return outputs.map(({ id, name, current }) => (
    <button
      key={id}
      type="button"
      role="radio"
      aria-checked={current}
      className={`flex items-center gap-2 rounded-lg px-2 text-left transition-colors duration-100 hover:bg-tint/8 ${
        current ? "" : "text-ink-muted hover:text-ink"
      } ${className}`}
      onClick={() => !current && onChange(id)}
    >
      <span className="grid size-4 shrink-0 place-items-center">
        {current && <Check size={15} className="text-accent" />}
      </span>
      <span className="truncate">{name}</span>
    </button>
  ));
}

interface AppVolumeProps {
  app: MixerApp;
  onLevel: (level: number) => void;
  onMuted: (muted: boolean) => void;
}

export function AppVolume({ app, onLevel, onMuted }: AppVolumeProps) {
  const { id, name, level, muted, active } = app;
  return (
    <div className={`flex h-11 items-center gap-2.5 ${active ? "" : "opacity-75"}`} title={name}>
      <span className="grid size-6 shrink-0 place-items-center">
        {id === "system" ? (
          <Bell size={17} strokeWidth={1.75} className="text-ink-muted" />
        ) : (
          <AppImage id={id} size={22} />
        )}
      </span>
      <div className="min-w-0 flex-1">
        <div className="-mb-1 flex justify-between gap-2 text-[11px] leading-4">
          <span className="truncate">{name}</span>
          <span className="text-ink-muted tabular-nums">{muted ? "Muted" : `${level}%`}</span>
        </div>
        <div className="flex h-6 items-center">
          <Slider label={`Volume of ${name}`} value={level} dimmed={muted} onChange={onLevel} />
        </div>
      </div>
      <IconButton
        icon={muted ? VolumeX : Volume2}
        label={muted ? `Unmute ${name}` : `Mute ${name}`}
        size={15}
        className="size-7"
        onClick={() => onMuted(!muted)}
      />
    </div>
  );
}
