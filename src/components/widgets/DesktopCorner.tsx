import { AnimatePresence } from "motion/react";
import { useHoverLabel } from "../../hooks/useHoverLabel";
import { dock } from "../../services/dock";
import { useDockStore } from "../../stores/dockStore";
import { Capsule } from "../common/Capsule";
import { Tooltip } from "../dock/Tooltip";

export const CORNER_WIDTH = 16;

/** The thin button at the very end, like the one in the corner of the Windows taskbar. */
export function DesktopCorner() {
  const { shown, hover, leave } = useHoverLabel();
  const menuOpen = useDockStore((state) => state.menu !== null);
  return (
    <Capsule background="controlBackground" label="Show desktop" width={CORNER_WIDTH}>
      <div className="absolute inset-0" onPointerLeave={leave}>
        <button
          type="button"
          data-desktop-corner
          aria-label="Show desktop"
          className="group grid size-full place-items-center rounded-full"
          onPointerEnter={() => hover("desktop")}
          onClick={() =>
            void dock.showDesktop().catch((error: unknown) => console.error("Could not show the desktop", error))
          }
        >
          <span className="bg-ink-muted/60 group-hover:bg-accent h-5 w-[3px] rounded-full transition-all duration-150 group-hover:h-7 group-active:h-4" />
        </button>
        <AnimatePresence>
          {shown && !menuOpen && <Tooltip key="tooltip" text="Show desktop" x={CORNER_WIDTH / 2} />}
        </AnimatePresence>
      </div>
    </Capsule>
  );
}
