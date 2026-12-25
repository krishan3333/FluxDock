import { Music2 } from "lucide-react";
import { useIslandStore } from "../../stores/islandStore";

export function Artwork({ size, radius }: { size: number; radius: number }) {
  const artwork = useIslandStore((state) => state.artwork);
  return (
    <div
      className="text-ink-muted grid shrink-0 place-items-center overflow-hidden bg-white/8"
      style={{ width: size, height: size, borderRadius: radius }}
    >
      {artwork ? (
        <img src={artwork} alt="" draggable={false} className="size-full object-cover" />
      ) : (
        <Music2 size={size * 0.42} strokeWidth={1.75} />
      )}
    </div>
  );
}
