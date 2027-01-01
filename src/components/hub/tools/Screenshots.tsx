import { AppWindow, Camera, Copy, FolderOpen, Inbox, type LucideIcon, Monitor, SquareDashedMousePointer } from "lucide-react";
import { useRef } from "react";
import { useShownPicture } from "../../../hooks/useShownPicture";
import { useSystemStore } from "../../../stores/systemStore";
import { captureScreen, shotPictures, startScreenshot, useShot, useToolsStore } from "../../../stores/toolsStore";
import type { Shot, ShotAction } from "../../../types/ipc";
import { shotTime } from "../../../utils/tools";
import { HubButton, Section, Tile } from "../parts";
import { ON_PICTURE } from "../wallpapers/Picture";
import { Notice } from "./Notice";

/** New ones, and the latest in Windows' own folder. */
export function Screenshots() {
  const shots = useToolsStore((state) => state.shots);
  return (
    <Section title="Screenshots" aside={<Notice tool="screenshots" className="truncate text-[11px]" />}>
      <Tile className="p-3">
        <div className="flex gap-2">
          <HubButton icon={SquareDashedMousePointer} className="h-9! flex-1" onClick={() => startScreenshot("area")}>
            Area
          </HubButton>
          <HubButton icon={AppWindow} className="h-9! flex-1" onClick={() => startScreenshot("window")}>
            Window
          </HubButton>
          <HubButton icon={Monitor} className="h-9! flex-1" onClick={() => void captureScreen()}>
            Whole screen
          </HubButton>
        </div>
        {shots.length > 0 ? (
          <ul aria-label="Latest screenshots" className="menu-scroll -mx-3 mt-3 flex gap-2.5 overflow-x-auto px-3 pb-1">
            {shots.map((shot) => (
              <Card key={`${shot.name}:${shot.at}`} shot={shot} />
            ))}
          </ul>
        ) : (
          <p className="text-ink-muted mt-3 flex h-16 items-center justify-center gap-2.5">
            <Camera size={16} strokeWidth={1.75} />
            The latest ones will be here
          </p>
        )}
      </Tile>
    </Section>
  );
}

const ACTIONS: readonly { action: ShotAction; label: string; icon: LucideIcon }[] = [
  { action: "copy", label: "Copy", icon: Copy },
  { action: "putOnShelf", label: "Put on the shelf", icon: Inbox },
  { action: "showInFolder", label: "Show in folder", icon: FolderOpen },
];

function Card({ shot: { name, at } }: { shot: Shot }) {
  const box = useRef<HTMLLIElement>(null);
  const locale = useSystemStore((state) => state.region?.locale);
  const url = useShownPicture(shotPictures, name, name, box);
  const time = shotTime(at, Date.now(), locale);
  return (
    <li ref={box} className="group/shot relative h-[104px] w-[168px] shrink-0">
      <button
        type="button"
        aria-label={`Open the screenshot ${name}, ${time}`}
        title={name}
        className="bg-tint/8 ring-line absolute inset-0 overflow-hidden rounded-[12px] ring-1"
        onClick={() => void useShot(name, "open")}
      >
        {url && (
          <img
            src={url}
            alt=""
            draggable={false}
            className="picture-enter size-full object-cover object-top transition-transform duration-500 ease-out group-hover/shot:scale-[1.04]"
          />
        )}
      </button>
      <span
        className={`${ON_PICTURE} pointer-events-none absolute bottom-1.5 left-1.5 px-2 py-0.5 text-[11px] font-medium tabular-nums transition-opacity duration-150 group-focus-within/shot:opacity-0 group-hover/shot:opacity-0`}
      >
        {time}
      </span>
      <span className="bg-surface/85 absolute right-1.5 bottom-1.5 flex rounded-full p-0.5 opacity-0 backdrop-blur-md transition-opacity duration-150 group-focus-within/shot:opacity-100 group-hover/shot:opacity-100">
        {ACTIONS.map(({ action, label, icon: Icon }) => (
          <button
            key={action}
            type="button"
            aria-label={`${label}: ${name}`}
            title={label}
            className="text-ink-muted hover:text-ink grid size-7 place-items-center rounded-full transition duration-100 hover:bg-tint/10 active:scale-90"
            onClick={() => void useShot(name, action)}
          >
            <Icon size={14} strokeWidth={1.9} />
          </button>
        ))}
      </span>
    </li>
  );
}
