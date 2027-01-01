import { Copy, FolderOpen, GripVertical, Inbox, X } from "lucide-react";
import { useEffect, useLayoutEffect, useRef } from "react";
import { useDragOut } from "../../hooks/useDragOut";
import { useDockStore } from "../../stores/dockStore";
import { copyShelved, dragShelved, openShelved, removeShelved, useShelfStore, watchShelf } from "../../stores/shelfStore";
import type { ShelfItem } from "../../types/ipc";
import { describeItem } from "../../utils/shelf";
import { AppImage } from "../common/AppImage";
import { Segmented } from "../settings/controls";

/** Files that were put aside. The shelf only knows where they are. */
export function ShelfCard() {
  const items = useShelfStore((state) => state.items);
  const notice = useShelfStore((state) => state.notice);
  const way = useDockStore((state) => state.preferences.shelfDrag ?? "copy");
  const remembered = useDockStore((state) => state.preferences.rememberShelf);
  const setPreferences = useDockStore((state) => state.setPreferences);
  const dragAll = useDragOut(() => void dragShelved(null));
  const list = useRef<HTMLUListElement>(null);
  const card = useRef<HTMLDivElement>(null);
  /** The row that had the keyboard when it was removed. */
  const removed = useRef<number | null>(null);
  useEffect(watchShelf, []);

  // The next row takes the keyboard over, or it would leave the card.
  useLayoutEffect(() => {
    if (removed.current === null) return;
    const rows = list.current?.querySelectorAll<HTMLElement>("[data-open]");
    const next = rows?.[Math.min(removed.current, rows.length - 1)] ?? card.current;
    removed.current = null;
    next?.focus();
  }, [items]);

  const remove = (id: number | null, index: number) => {
    if (document.hasFocus() && card.current?.contains(document.activeElement)) removed.current = index;
    void removeShelved(id);
  };

  return (
    <div ref={card} tabIndex={-1} className="outline-none">
      <h2 className="mb-1.5 flex items-center justify-between text-[13px] font-semibold">
        File shelf
        {items.length > 1 ? (
          // For the mouse only. The keyboard has "Copy all".
          <span
            aria-hidden="true"
            title="Drag this to take everything along"
            className="bg-tint/8 hover:bg-tint/14 text-ink-muted hover:text-ink -my-1 flex h-7 cursor-grab items-center gap-1 rounded-lg pr-2.5 pl-1.5 text-[12px] font-normal transition-colors duration-100"
            {...dragAll}
          >
            <GripVertical size={13} strokeWidth={1.9} />
            All {items.length}
          </span>
        ) : (
          <span className="text-ink-muted font-normal">{items.length}</span>
        )}
      </h2>
      {items.length > 0 ? (
        <ul
          ref={list}
          aria-label="Files on the shelf"
          className="menu-scroll -mx-2 max-h-[min(320px,calc(100vh_-_var(--dock-top)_-_160px))] overflow-y-auto px-2"
        >
          {items.map((item, index) => (
            <Row key={item.id} item={item} onRemove={() => remove(item.id, index)} />
          ))}
        </ul>
      ) : (
        <div className="text-ink-muted flex flex-col items-center gap-2 px-4 pt-3 pb-4 text-center">
          <Inbox size={26} strokeWidth={1.25} />
          {`Drag files or folders onto the dock to keep them at hand${
            remembered ? "" : " until FluxDock closes"
          }, then drag or copy them to wherever you need them.`}
        </div>
      )}
      <p role="status" className={`mt-2 text-[11px] ${notice?.problem ? "text-warning" : "text-ink-muted"}`}>
        {notice?.text ??
          (way === "move" ? "A folder you drag a file into takes it over" : "The files themselves stay where they are")}
      </p>
      {items.length > 0 && (
        <div className="mt-2 flex items-center justify-between">
          Dragging out
          <Segmented
            label="Dragging a file out"
            value={way}
            options={[
              { value: "copy", name: "Copies" },
              { value: "move", name: "Moves" },
            ]}
            onChange={(shelfDrag) =>
              void setPreferences({ shelfDrag }).catch((error: unknown) => console.error("Could not save that", error))
            }
          />
        </div>
      )}
      {items.length > 0 && (
        <div className="border-line mt-2 -mb-1.5 flex justify-between border-t pt-1.5">
          <FooterButton onClick={() => void copyShelved(null)}>Copy all</FooterButton>
          <FooterButton onClick={() => remove(null, 0)}>Clear the shelf</FooterButton>
        </div>
      )}
    </div>
  );
}

function FooterButton({ children, onClick }: { children: string; onClick: () => void }) {
  return (
    <button
      type="button"
      className="text-ink-muted hover:text-ink -mx-2 h-8 rounded-lg px-2 transition-colors duration-100 hover:bg-tint/8"
      onClick={onClick}
    >
      {children}
    </button>
  );
}

function Row({ item, onRemove }: { item: ShelfItem; onRemove: () => void }) {
  const { id, name, folder, kind } = item;
  const missing = kind === "missing";
  const dragOut = useDragOut(missing ? null : () => void dragShelved(id));
  const actions = [
    { label: "Show in folder", icon: FolderOpen, disabled: missing, run: () => void openShelved(id, true) },
    { label: "Copy", icon: Copy, disabled: missing, run: () => void copyShelved(id) },
    { label: "Remove from the shelf", icon: X, disabled: false, run: onRemove },
  ];
  return (
    <li className="group/item relative -mx-2">
      <button
        type="button"
        data-open
        aria-label={describeItem(item)}
        aria-disabled={missing}
        title={folder ? `${folder.replace(/\\$/, "")}\\${name}` : name}
        className="flex h-11 w-full items-center gap-2.5 rounded-lg px-2 text-left transition-colors duration-100 group-hover/item:bg-tint/8 active:bg-tint/12 aria-disabled:active:bg-tint/8"
        onClick={() => !missing && void openShelved(id)}
        {...dragOut}
      >
        <span className={missing ? "opacity-45 grayscale" : ""}>
          <AppImage id={`shelf:${id}`} size={24} gone={missing} />
        </span>
        <span className="min-w-0 flex-1">
          <span className={`block truncate ${missing ? "text-ink-muted line-through" : ""}`}>{name}</span>
          <span className={`block truncate text-[11px] ${missing ? "text-warning" : "text-ink-muted"}`}>
            {missing ? "Missing" : folder}
          </span>
        </span>
      </button>
      <span className="pointer-events-none absolute inset-y-0 right-1.5 my-auto flex h-8 items-center rounded-lg bg-raised px-0.5 opacity-0 group-focus-within/item:pointer-events-auto group-focus-within/item:opacity-100 group-hover/item:pointer-events-auto group-hover/item:opacity-100">
        {actions.map(({ label, icon: Icon, disabled, run }) => (
          <button
            key={label}
            type="button"
            aria-label={`${label}: ${name}`}
            title={label}
            disabled={disabled}
            className="text-ink-muted enabled:hover:text-ink enabled:hover:bg-raised-strong grid size-7 place-items-center rounded-md transition duration-100 enabled:active:scale-90 disabled:hidden"
            onClick={run}
          >
            <Icon size={14} strokeWidth={1.75} />
          </button>
        ))}
      </span>
    </li>
  );
}
