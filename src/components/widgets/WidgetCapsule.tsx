import { AnimatePresence } from "motion/react";
import type { ReactNode } from "react";
import { useOpenCard } from "../../hooks/useOpenCard";
import { useHoverLabel } from "../../hooks/useHoverLabel";
import { type CardKind, useDockStore } from "../../stores/dockStore";
import { Capsule } from "../common/Capsule";
import { Tooltip } from "../dock/Tooltip";

const PADDING = 8;

export interface WidgetItem {
  key: string;
  width: number;
  /** Everything the item says, in words; also shown when hovering. */
  description: string;
  /** Opens when it is clicked. */
  card?: CardKind;
  /** What a click does instead. */
  onClick?: () => void;
  content: ReactNode;
}

export const capsuleWidth = (items: readonly { width: number }[]) =>
  items.reduce((total, item) => total + item.width, PADDING * 2);

/** A row of small readings, each with a card of its own. */
export function WidgetCapsule({ label, items }: { label: string; items: WidgetItem[] }) {
  const { shown, hover, leave } = useHoverLabel();
  const openMenu = useDockStore((state) => state.openMenu);
  const menuOpen = useDockStore((state) => state.menu !== null);
  const index = items.findIndex((item) => item.key === shown);

  return (
    <Capsule background="widgetBackground" label={label} width={capsuleWidth(items)}>
      <div
        data-widgets
        className="absolute inset-y-0 flex"
        style={{ left: PADDING }}
        onPointerLeave={leave}
        onContextMenu={(event) => {
          const box = event.currentTarget.getBoundingClientRect();
          openMenu({ kind: "widgets", anchor: box.left + box.width / 2 });
        }}
      >
        {items.map((item) => (
          <WidgetButton key={item.key} item={item} onHover={() => hover(item.key)} />
        ))}
        <AnimatePresence>
          {index >= 0 && !menuOpen && (
            <Tooltip
              key="tooltip"
              text={items[index]!.description}
              x={capsuleWidth(items.slice(0, index)) - PADDING * 2 + items[index]!.width / 2}
            />
          )}
        </AnimatePresence>
      </div>
    </Capsule>
  );
}

interface WidgetButtonProps {
  item: WidgetItem;
  onHover: () => void;
}

const LOOK =
  "my-1.5 flex items-center justify-center rounded-[18px] transition duration-150 hover:bg-tint/6 active:scale-95";

function WidgetButton({ item, onHover }: WidgetButtonProps) {
  if (item.card) return <CardButton item={item} card={item.card} onHover={onHover} />;
  return (
    <button
      type="button"
      data-widget={item.key}
      aria-label={item.description}
      className={LOOK}
      style={{ width: item.width }}
      onPointerEnter={onHover}
      onClick={item.onClick}
    >
      {item.content}
    </button>
  );
}

function CardButton({ item, card, onHover }: WidgetButtonProps & { card: CardKind }) {
  const { open, handlers } = useOpenCard(card);
  return (
    <button
      type="button"
      data-widget={item.key}
      aria-label={item.description}
      aria-haspopup="dialog"
      aria-expanded={open}
      className={`${LOOK} ${open ? "bg-tint/8" : ""}`}
      style={{ width: item.width }}
      onPointerEnter={onHover}
      {...handlers}
    >
      {item.content}
    </button>
  );
}
