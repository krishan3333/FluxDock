import { GripVertical } from "lucide-react";
import { Reorder, useDragControls } from "motion/react";
import { type ReactNode, useState } from "react";
import { move } from "../../utils/layout";

interface ReorderListProps<T extends string> {
  label: string;
  items: readonly T[];
  name: (item: T) => string;
  render: (item: T) => ReactNode;
  onReorder: (items: T[]) => void;
}

/** A list whose rows can be dragged, or moved with the arrow keys. */
export function ReorderList<T extends string>(props: ReorderListProps<T>) {
  const { label, items, name, render, onReorder } = props;
  // Only while dragging; the order is saved once the row is dropped.
  const [dragged, setDragged] = useState<T[] | null>(null);
  const order = dragged ?? [...items];

  return (
    <Reorder.Group
      as="ul"
      axis="y"
      aria-label={label}
      values={order}
      onReorder={setDragged}
      className="divide-line divide-y"
    >
      {order.map((item, index) => (
        <ReorderItem
          key={item}
          item={item}
          name={name(item)}
          onDrop={() => {
            if (dragged) onReorder(dragged);
            setDragged(null);
          }}
          onMove={(by) => {
            const to = index + by;
            if (to >= 0 && to < order.length) onReorder(move(order, index, to));
          }}
        >
          {render(item)}
        </ReorderItem>
      ))}
    </Reorder.Group>
  );
}

interface ReorderItemProps<T extends string> {
  item: T;
  name: string;
  children: ReactNode;
  onDrop: () => void;
  onMove: (by: number) => void;
}

function ReorderItem<T extends string>({ item, name, children, onDrop, onMove }: ReorderItemProps<T>) {
  const controls = useDragControls();
  return (
    <Reorder.Item
      as="li"
      value={item}
      dragListener={false}
      dragControls={controls}
      onDragEnd={onDrop}
      whileDrag={{ scale: 1.01 }}
      className="relative flex h-12 items-center gap-2 pr-4 pl-1.5"
    >
      <button
        type="button"
        aria-label={`Move ${name}. Use the up and down arrow keys`}
        className="text-ink-muted hover:text-ink grid h-8 w-6 shrink-0 cursor-grab touch-none place-items-center rounded-md active:cursor-grabbing"
        onPointerDown={(event) => controls.start(event)}
        onKeyDown={(event) => {
          if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
          event.preventDefault();
          onMove(event.key === "ArrowUp" ? -1 : 1);
        }}
      >
        <GripVertical size={15} strokeWidth={1.75} />
      </button>
      {children}
    </Reorder.Item>
  );
}
