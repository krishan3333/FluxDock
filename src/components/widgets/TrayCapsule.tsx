import { ChevronUp } from "lucide-react";
import { AnimatePresence } from "motion/react";
import { useHoverLabel } from "../../hooks/useHoverLabel";
import { useOpenCard } from "../../hooks/useOpenCard";
import { useDockStore } from "../../stores/dockStore";
import { Capsule } from "../common/Capsule";
import { Tooltip } from "../dock/Tooltip";

const PADDING = 8;
const BUTTON = 32;

export const TRAY_WIDTH = PADDING * 2 + BUTTON;

/** The arrow that opens the icons, like the one in the Windows taskbar. */
export function TrayCapsule() {
  const { shown, hover, leave } = useHoverLabel();
  const menuOpen = useDockStore((state) => state.menu !== null);
  const openMenu = useDockStore((state) => state.openMenu);
  const card = useOpenCard("tray");
  return (
    <Capsule background="widgetBackground" label="App tray" width={TRAY_WIDTH}>
      <div
        className="absolute inset-y-0 flex"
        style={{ left: PADDING }}
        onPointerLeave={leave}
        onContextMenu={(event) => {
          const box = event.currentTarget.getBoundingClientRect();
          openMenu({ kind: "dock", anchor: box.left + box.width / 2 });
        }}
      >
        <button
          type="button"
          data-tray-button
          aria-label="App tray"
          aria-haspopup="dialog"
          aria-expanded={card.open}
          className="text-ink-muted hover:text-ink my-1.5 grid place-items-center rounded-[18px] transition duration-150 hover:bg-tint/6 active:scale-95"
          style={{ width: BUTTON }}
          onPointerEnter={() => hover("tray")}
          {...card.handlers}
        >
          <ChevronUp
            size={17}
            strokeWidth={2}
            className={`transition-transform duration-150 ${card.open ? "rotate-180" : ""}`}
          />
        </button>
        <AnimatePresence>
          {shown && !menuOpen && <Tooltip key="tooltip" text="Background apps" x={BUTTON / 2} />}
        </AnimatePresence>
      </div>
    </Capsule>
  );
}
