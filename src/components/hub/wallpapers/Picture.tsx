import { ImageOff } from "lucide-react";
import { useRef } from "react";
import { useShownPicture } from "../../../hooks/useShownPicture";
import { smallPictures } from "../../../stores/wallpaperStore";
import type { WallpaperSource } from "../../../types/ipc";

interface PictureProps {
  source: WallpaperSource;
  /** Changes when the source, or what it shows, does. */
  version: string;
  /** Until it is there. */
  color?: string | null;
}

/** Fills the box around it, which cuts it to shape. */
export function Picture({ source, version, color }: PictureProps) {
  const box = useRef<HTMLSpanElement>(null);
  const url = useShownPicture(smallPictures, source, version, box);
  return (
    <span
      ref={box}
      aria-hidden
      className={`absolute inset-0 overflow-hidden bg-tint/8 ${url === undefined ? "animate-pulse" : ""}`}
      style={color ? { background: color } : undefined}
    >
      {url && (
        <img
          src={url}
          alt=""
          draggable={false}
          className="picture-enter size-full object-cover transition-transform duration-500 ease-out group-hover/picture:scale-[1.05]"
        />
      )}
      {url === null && <ImageOff size={18} strokeWidth={1.75} className="text-ink-muted absolute inset-0 m-auto" />}
    </span>
  );
}

/** Words on a picture, readable on any of them. */
export const ON_PICTURE = "bg-surface/80 text-ink rounded-full backdrop-blur-md";
