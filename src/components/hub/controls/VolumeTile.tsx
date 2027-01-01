import { ChevronRight } from "lucide-react";
import { useState } from "react";
import { useMuffled } from "../../../hooks/useMuffled";
import { usePoll } from "../../../hooks/usePoll";
import { system } from "../../../services/system";
import { useIslandStore } from "../../../stores/islandStore";
import { IconButton } from "../../common/IconButton";
import { Slider } from "../../common/Slider";
import { volumeIcon } from "../../dynamic-island/icons";
import { Tile } from "../parts";

const OUTPUT_INTERVAL = 3_000;

/** How loud, and where the sound goes. */
export function VolumeTile({ onMore }: { onMore: () => void }) {
  const volume = useIslandStore((state) => state.volume);
  const setVolume = useIslandStore((state) => state.setVolume);
  const setMuted = useIslandStore((state) => state.setMuted);
  const [output, setOutput] = useState<string | null>(null);
  useMuffled("volume");
  usePoll(async () => {
    try {
      const { outputs } = await system.mixer();
      setOutput(outputs.find((output) => output.current)?.name ?? null);
    } catch (error) {
      console.warn("No answer about where sound goes", error);
    }
  }, OUTPUT_INTERVAL);

  return (
    <Tile className="flex flex-col px-3.5 pt-2.5 pb-3">
      <div className="mb-1 flex h-7 items-center gap-3">
        <h3 className="text-[13px] font-medium">Volume</h3>
        <button
          type="button"
          data-opens="sound"
          aria-label={output ? `Sound plays on ${output}. More about sound` : "More about sound"}
          className="text-ink-muted hover:text-ink -mr-1.5 ml-auto flex h-7 min-w-0 items-center gap-1 rounded-full pr-1 pl-2.5 text-[11px] transition-colors duration-150 hover:bg-tint/8"
          onClick={onMore}
        >
          <span className="truncate">{output ?? "Sound"}</span>
          <ChevronRight size={14} strokeWidth={1.9} className="shrink-0" />
        </button>
      </div>
      {volume ? (
        <div className="my-auto flex items-center gap-2.5">
          <IconButton
            icon={volumeIcon(volume)}
            label={volume.muted ? "Unmute" : "Mute"}
            className="-ml-1.5 size-8"
            onClick={() => setMuted(!volume.muted)}
          />
          <Slider thick label="Volume" value={volume.level} dimmed={volume.muted} onChange={setVolume} />
          <span className="w-8 text-right font-semibold tabular-nums">{volume.level}%</span>
        </div>
      ) : (
        <p className="text-ink-muted flex h-8 items-center">No sound device</p>
      )}
    </Tile>
  );
}
