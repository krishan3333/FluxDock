import { Inbox } from "lucide-react";
import { AnimatePresence } from "motion/react";
import { useHoverLabel } from "../../hooks/useHoverLabel";
import { useOpenCard } from "../../hooks/useOpenCard";
import { useDockStore } from "../../stores/dockStore";
import { useDropStore } from "../../stores/dropStore";
import { useShelfStore } from "../../stores/shelfStore";
import { Capsule } from "../common/Capsule";
import { Tooltip } from "../dock/Tooltip";

const PADDING = 8;
const BUTTON = 36;

export const SHELF_WIDTH = PADDING * 2 + BUTTON;

/** Opens the files that were put aside, and shows where new ones go. */
export function ShelfCapsule() {
  const count = useShelfStore((state) => state.items.length);
  const receiving = useShelfStore((state) => state.receiving);
  /** Nothing else under the pointer wants them. */
  const aimed = useDropStore((state) => state.target?.kind === "shelf");
  const { shown, hover, leave } = useHoverLabel();
  const menuOpen = useDockStore((state) => state.menu !== null);
  const openMenu = useDockStore((state) => state.openMenu);
  const card = useOpenCard("shelf");
  const label = aimed ? "Drop to keep it here" : shown && !menuOpen ? "File shelf" : null;
  return (
    <Capsule background="widgetBackground" label="File shelf" width={SHELF_WIDTH}>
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
          data-shelf-button
          aria-label={`File shelf, ${count === 1 ? "1 item" : `${count} items`}`}
          aria-haspopup="dialog"
          aria-expanded={card.open}
          className={`my-1.5 grid place-items-center rounded-[18px] transition duration-150 active:scale-95 ${
            aimed
              ? "bg-accent text-on-accent"
              : receiving
                ? "bg-accent/20"
                : "text-ink-muted hover:text-ink hover:bg-tint/6"
          }`}
          style={{ width: BUTTON }}
          onPointerEnter={() => hover("shelf")}
          {...card.handlers}
        >
          <span className="relative">
            <Inbox size={18} strokeWidth={1.75} />
            {count > 0 && !aimed && (
              <span
                aria-hidden="true"
                className="bg-accent text-on-accent absolute -top-2 -right-2.5 h-4 min-w-4 rounded-full px-1 text-center text-[10px] leading-4 font-semibold tabular-nums"
              >
                {count}
              </span>
            )}
          </span>
        </button>
        <AnimatePresence>{label && <Tooltip key="tooltip" text={label} x={BUTTON / 2} />}</AnimatePresence>
      </div>
    </Capsule>
  );
}
