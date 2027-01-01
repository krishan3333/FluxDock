import { Mic, MicOff } from "lucide-react";
import { useIslandStore } from "../../stores/islandStore";
import { IconButton } from "../common/IconButton";
import { Slider } from "../common/Slider";
import { volumeIcon } from "../dynamic-island/icons";
import { CardLinks } from "./Card";
import { AppVolume, Outputs, useMixer } from "./mixer";

export function VolumeCard() {
  const volume = useIslandStore((state) => state.volume);
  const microphoneMuted = useIslandStore((state) => state.microphoneMuted);
  const setVolume = useIslandStore((state) => state.setVolume);
  const setMuted = useIslandStore((state) => state.setMuted);
  const Microphone = microphoneMuted ? MicOff : Mic;
  const { mixer, problem, setOutput, setLevel, setMuted: setAppMuted } = useMixer();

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
            <Outputs outputs={mixer.outputs} className="-mx-2 h-8 w-[calc(100%+16px)]" onChange={setOutput} />
          </div>
        )}
        {mixer && mixer.apps.length > 0 && (
          <div role="group" aria-label="Volume of each app" className="mt-2">
            <Heading>Apps</Heading>
            {mixer.apps.map((app) => (
              <AppVolume
                key={app.id}
                app={app}
                onLevel={(level) => setLevel(app, level)}
                onMuted={(muted) => setAppMuted(app, muted)}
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
