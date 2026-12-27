import { Bell, Check, Mic, MicOff, Volume2, VolumeX } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { useLevelSender } from "../../hooks/useLevelSender";
import { system } from "../../services/system";
import { useIslandStore } from "../../stores/islandStore";
import type { Mixer, MixerApp } from "../../types/ipc";
import { AppImage } from "../common/AppImage";
import { IconButton } from "../common/IconButton";
import { Slider } from "../common/Slider";
import { volumeIcon } from "../dynamic-island/icons";
import { CardLinks } from "./Card";

/** Programs come and go without notice, so the open card looks now and then. */
const INTERVAL = 1500;
/** An answer this soon after a change may still be from before it. */
const SETTLE_MS = 600;

/** The programs with sound, for as long as the card is open. */
function useMixer() {
  const [mixer, setMixer] = useState<Mixer | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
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
  return { mixer, problem, change };
}

export function VolumeCard() {
  const volume = useIslandStore((state) => state.volume);
  const microphoneMuted = useIslandStore((state) => state.microphoneMuted);
  const setVolume = useIslandStore((state) => state.setVolume);
  const setMuted = useIslandStore((state) => state.setMuted);
  const Microphone = microphoneMuted ? MicOff : Mic;
  const { mixer, problem, change } = useMixer();
  const sendLevel = useLevelSender(system.setAppVolume);

  const changeApp = (id: string, now: Partial<MixerApp>, action: Promise<void>) =>
    change(
      (mixer) => ({ ...mixer, apps: mixer.apps.map((app) => (app.id === id ? { ...app, ...now } : app)) }),
      action,
      "That volume could not be changed",
    );

  return (
    <>
      {volume ? (
        <div className="flex items-center gap-2">
          <IconButton
            icon={volumeIcon(volume)}
            label={volume.muted ? "Unmute" : "Mute"}
            onClick={() => setMuted(!volume.muted)}
          />
          <Slider label="Volume" value={volume.level} dimmed={volume.muted} onChange={setVolume} />
          <span className="w-9 text-right font-semibold tabular-nums">{volume.level}%</span>
        </div>
      ) : (
        <div className="text-ink-muted">No sound device</div>
      )}
      {microphoneMuted !== null && (
        <div className="text-ink-muted mt-1 flex items-center gap-2">
          <span className="grid size-8 place-items-center">
            <Microphone size={16} strokeWidth={1.75} />
          </span>
          {microphoneMuted ? "Microphone is muted" : "Microphone is on"}
        </div>
      )}
      <div className="menu-scroll -mx-2 max-h-[min(340px,calc(100vh_-_var(--dock-top)_-_190px))] overflow-y-auto px-2">
        {mixer && mixer.outputs.length > 1 && (
          <div role="radiogroup" aria-label="Play sound on" className="mt-2">
            <Heading>Play sound on</Heading>
            {mixer.outputs.map(({ id, name, current }) => (
              <button
                key={id}
                type="button"
                role="radio"
                aria-checked={current}
                className={`-mx-2 flex h-8 w-[calc(100%+16px)] items-center gap-2 rounded-lg px-2 text-left transition-colors duration-100 hover:bg-tint/8 ${
                  current ? "" : "text-ink-muted hover:text-ink"
                }`}
                onClick={() => {
                  if (current) return;
                  change(
                    (mixer) => ({
                      ...mixer,
                      outputs: mixer.outputs.map((output) => ({ ...output, current: output.id === id })),
                    }),
                    system.setOutput(id),
                    "Windows did not switch to that device",
                  );
                }}
              >
                <span className="grid size-4 shrink-0 place-items-center">
                  {current && <Check size={15} className="text-accent" />}
                </span>
                <span className="truncate">{name}</span>
              </button>
            ))}
          </div>
        )}
        {mixer && mixer.apps.length > 0 && (
          <div role="group" aria-label="Volume of each app" className="mt-2">
            <Heading>Apps</Heading>
            {mixer.apps.map((app) => (
              <AppVolume
                key={app.id}
                app={app}
                onLevel={(level) =>
                  changeApp(app.id, { level, muted: app.muted && level === 0 }, sendLevel(app.id, level))
                }
                onMuted={(muted) => changeApp(app.id, { muted }, system.setAppMuted(app.id, muted))}
              />
            ))}
          </div>
        )}
      </div>
      {problem && (
        <p role="status" className="text-warning mt-2 text-[11px]">
          {problem}
        </p>
      )}
      <CardLinks
        links={[
          ["mixer", "Volume mixer"],
          ["sound", "Sound settings"],
        ]}
      />
    </>
  );
}

function Heading({ children }: { children: string }) {
  return <div className="text-ink-muted pb-1 text-[11px]">{children}</div>;
}

interface AppVolumeProps {
  app: MixerApp;
  onLevel: (level: number) => void;
  onMuted: (muted: boolean) => void;
}

function AppVolume({ app, onLevel, onMuted }: AppVolumeProps) {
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
