import { Check, ImagePlus, Loader, Undo2 } from "lucide-react";
import type { ReactNode } from "react";
import { chooseOwnWallpaper, putBack, useWallpaperStore } from "../../../stores/wallpaperStore";
import type { Wallpaper } from "../../../types/ipc";
import { shownOn, wallpaperTitle } from "../../../utils/wallpapers";
import { Section } from "../parts";
import { ON_PICTURE, Picture } from "./Picture";

/** What the desktop shows now, and everything to go back to. Needs no internet. */
export function Desk({ onOpen }: { onOpen: (picture: Wallpaper, from: HTMLElement) => void }) {
  const view = useWallpaperStore((state) => state.view);
  const busy = useWallpaperStore((state) => state.busy);
  const displays = view?.displays ?? [];
  const isOwn = displays.every(({ picture }) => picture === null);
  const earlier = view?.recent.filter(({ id }) => shownOn(view, id) !== "all") ?? [];
  return (
    <Section title="On your desktop">
      <div className="menu-scroll -mx-5 -mt-1 flex gap-2.5 overflow-x-auto px-5 pt-1 pb-1.5">
        {displays.map(({ id, number, picture }) => (
          <div
            key={id}
            role="img"
            aria-label={displays.length > 1 ? `The wallpaper of display ${number}` : "Your wallpaper"}
            className="ring-accent relative mx-0.5 h-[92px] w-[164px] shrink-0 overflow-hidden rounded-[14px] ring-2"
          >
            <Picture source={{ kind: "desktop", display: id }} version={`${id}:${picture}:${view?.recent.length}`} />
            <span className={`${ON_PICTURE} absolute bottom-1.5 left-1.5 px-2 py-0.5 text-[11px] font-medium`}>
              {displays.length > 1 ? `Display ${number}` : "Now"}
            </span>
          </div>
        ))}
        <Small label="Choose a picture of your own" name="Choose your own" onClick={() => void chooseOwnWallpaper()}>
          <span className="tile absolute inset-0 grid place-items-center rounded-[14px] pb-5 transition-colors duration-150 group-hover/picture:bg-tint/8">
            <ImagePlus size={21} strokeWidth={1.6} className="text-accent" />
          </span>
        </Small>
        {view?.original && !isOwn && (
          <Small
            label="Go back to your own wallpaper"
            name="Your own"
            icon={busy === "original" ? <Loader size={11} className="animate-spin" /> : <Undo2 size={11} strokeWidth={2.2} />}
            disabled={busy !== null}
            onClick={() => void putBack()}
          >
            <Picture source={{ kind: "original" }} version="original" />
          </Small>
        )}
        {earlier.map((picture) => (
          <Small
            key={picture.id}
            label={`${wallpaperTitle(picture)}, used before`}
            icon={shownOn(view, picture.id) === "some" && <Check size={11} strokeWidth={2.4} />}
            onClick={(from) => onOpen(picture, from)}
            id={picture.id}
          >
            <Picture source={{ kind: "picture", id: picture.id, large: false }} version={picture.id} color={picture.color} />
          </Small>
        ))}
      </div>
      {view?.slideshow && (
        <p className="text-ink-muted mt-1.5 px-1">
          Windows is showing a slideshow. It ends when you put up a picture here, and{" "}
          “Your own” then brings back the picture it was at.
        </p>
      )}
    </Section>
  );
}

interface SmallProps {
  label: string;
  name?: string;
  icon?: ReactNode;
  id?: string;
  disabled?: boolean;
  onClick: (from: HTMLElement) => void;
  children: ReactNode;
}

function Small({ label, name, icon, id, disabled, onClick, children }: SmallProps) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      disabled={disabled}
      data-picture={id}
      className="group/picture relative h-[92px] w-[116px] shrink-0 overflow-hidden rounded-[14px] transition duration-150 enabled:active:scale-[0.97]"
      onClick={(event) => onClick(event.currentTarget)}
    >
      {children}
      {(name || icon) && (
        <span className={`${ON_PICTURE} absolute bottom-1.5 left-1.5 flex h-5 items-center gap-1 px-2 text-[11px] font-medium`}>
          {icon}
          {name}
        </span>
      )}
    </button>
  );
}
