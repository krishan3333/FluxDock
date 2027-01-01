import { AudioWaveform, ArrowBigUp, Captions, Ear, type LucideIcon, MessageSquareText, Palette, ZoomIn } from "lucide-react";
import { useSwitches } from "../../../hooks/useSwitches";
import { controls } from "../../../services/controls";
import type { Aid, Aids } from "../../../types/ipc";
import { availableFirst } from "../../../utils/controls";
import { Problem, SwitchTile } from "../parts";
import { SubPage, type SubPageProps } from "./SubPage";

const AIDS: readonly { aid: Aid; name: string; detail: string; icon: LucideIcon }[] = [
  { aid: "magnifier", name: "Magnifier", detail: "Makes part of the screen larger", icon: ZoomIn },
  { aid: "colorFilters", name: "Colour filters", detail: "Makes colours easier to tell apart", icon: Palette },
  { aid: "narrator", name: "Narrator", detail: "Reads aloud what is on the screen", icon: MessageSquareText },
  { aid: "liveCaptions", name: "Live captions", detail: "Writes down what is said", icon: Captions },
  { aid: "voiceAccess", name: "Voice access", detail: "Use the computer by talking", icon: AudioWaveform },
  { aid: "monoAudio", name: "Mono audio", detail: "Plays the same sound in both ears", icon: Ear },
  { aid: "stickyKeys", name: "Sticky keys", detail: "Press key combinations one by one", icon: ArrowBigUp },
];

const memory: { last: Aids | null } = { last: null };

export function AccessibilityPage({ onBack }: SubPageProps) {
  const { values, problem, change } = useSwitches<Aid, Aids>({ read: controls.aids, write: controls.setAid, memory });
  const tiles = AIDS.map((aid) => ({ ...aid, available: !values || values[aid.aid] !== null }));
  return (
    <SubPage title="Accessibility" link={["accessibility", "Accessibility settings"]} onBack={onBack}>
      {problem && <Problem>{problem}</Problem>}
      <div className="grid grid-cols-2 gap-2.5">
        {availableFirst(tiles).map(({ aid, name, detail, icon, available }) => (
          <SwitchTile
            key={aid}
            icon={icon}
            name={name}
            detail={available ? detail : "Not available"}
            on={values?.[aid] ?? false}
            disabled={!available}
            onChange={(on) => void (values && change(aid, on))}
          />
        ))}
      </div>
    </SubPage>
  );
}
