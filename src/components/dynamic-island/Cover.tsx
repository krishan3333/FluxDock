import type { CSSProperties, ReactNode } from "react";
import { useIslandStore } from "../../stores/islandStore";

/** What is in it takes its accent from the picture of what plays, if that has colours. */
export function Cover({ children }: { children: ReactNode }) {
  const colour = useIslandStore((state) => state.artworkColour);
  return (
    <div className={colour ? "cover contents" : "contents"} style={colour ? ({ "--seed": colour } as CSSProperties) : undefined}>
      {children}
    </div>
  );
}
