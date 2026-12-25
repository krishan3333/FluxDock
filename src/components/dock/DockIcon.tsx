import {
  animate,
  motion,
  type MotionValue,
  useMotionValue,
  usePresence,
  useReducedMotion,
  useSpring,
  useTransform,
} from "motion/react";
import { AppWindow } from "lucide-react";
import { memo, type PointerEvent, useEffect, useRef, useState } from "react";
import { magnify } from "../../animations/magnify";
import { instant, SPRING, spring } from "../../animations/springs";
import { useAppIcon } from "../../hooks/useAppIcon";
import { dock } from "../../services/dock";
import { useDockStore } from "../../stores/dockStore";
import type { DockApp } from "../../types/ipc";
import { DOCK_HEIGHT, MAX_SCALE, slotAt } from "../../utils/layout";

const DRAG_THRESHOLD = 5;

interface DockIconProps {
  app: DockApp;
  index: number;
  count: number;
  slot: number;
  size: number;
  pointer: MotionValue<number | null>;
  onHover: (id: string | null) => void;
  /** Present only when the icon can be reordered. */
  onDragTo?: (slotIndex: number) => void;
  onDrop: (slotIndex: number | null) => void;
}

function describe(app: DockApp): string {
  const { length } = app.windows;
  if (length === 0) return `Open ${app.name}`;
  return `${app.name}, ${length} ${length === 1 ? "window" : "windows"}${app.active ? ", active" : ""}`;
}

export const DockIcon = memo(function DockIcon(props: DockIconProps) {
  const { app, index, count, slot, size, pointer, onHover, onDragTo, onDrop } = props;
  const icon = useAppIcon(app.id);
  const openMenu = useDockStore((state) => state.openMenu);
  const magnification = useDockStore((state) => state.preferences.magnification);
  const reducedMotion = useReducedMotion() ?? false;
  const [isPresent, safeToRemove] = usePresence();

  const button = useRef<HTMLButtonElement>(null);
  const press = useRef<{ startX: number; origin: number; to: number } | null>(null);
  const suppressClick = useRef(false);
  const [dragging, setDragging] = useState(false);

  // Every icon is positioned by its own spring, so adding, removing, dragging
  // and reordering all animate the same way.
  const position = useMotionValue(index * slot);
  useEffect(() => {
    if (dragging) return;
    const move = animate(position, index * slot, reducedMotion ? instant : spring);
    return () => move.stop();
  }, [position, index, slot, dragging, reducedMotion]);

  const maxScale = magnification && !reducedMotion ? MAX_SCALE : 1;
  const effect = (value: number | null) =>
    magnify({ pointer: value, index, count, slot, icon: size, maxScale });
  const scale = useSpring(
    useTransform(() => effect(pointer.get()).scale),
    SPRING,
  );
  const shift = useSpring(
    useTransform(() => effect(pointer.get()).shift),
    SPRING,
  );
  const x = useTransform(() => position.get() + shift.get());

  const shake = () => {
    if (button.current) {
      animate(button.current, { x: [0, -5, 5, -3, 3, 0] }, { duration: 0.35 });
    }
  };

  const onPointerMove = (event: PointerEvent<HTMLButtonElement>) => {
    const current = press.current;
    if (!current || !onDragTo) return;
    const offset = event.clientX - current.startX;
    if (!dragging) {
      if (Math.abs(offset) < DRAG_THRESHOLD) return;
      suppressClick.current = true;
      event.currentTarget.setPointerCapture(event.pointerId);
      setDragging(true);
    }
    const left = current.origin + offset;
    position.jump(left);
    current.to = slotAt(left, slot, count);
    onDragTo(current.to);
  };

  const release = (commit: boolean) => {
    const current = press.current;
    press.current = null;
    if (!dragging || !current) return;
    setDragging(false);
    onDrop(commit ? current.to : null);
  };

  const windows = app.windows.length;
  return (
    <motion.div
      className="absolute inset-y-0 left-0"
      style={{ x, width: slot, zIndex: dragging ? 10 : undefined }}
      initial={{ opacity: 0 }}
      animate={{ opacity: isPresent ? 1 : 0 }}
      onAnimationComplete={() => !isPresent && safeToRemove?.()}
    >
      <button
        ref={button}
        type="button"
        aria-label={describe(app)}
        className="group relative size-full rounded-2xl"
        onPointerEnter={() => onHover(app.id)}
        onPointerDown={(event) => {
          suppressClick.current = false;
          if (event.button !== 0) return;
          press.current = { startX: event.clientX, origin: index * slot, to: index };
        }}
        onPointerMove={onPointerMove}
        onPointerUp={() => release(true)}
        onPointerCancel={() => release(false)}
        onPointerLeave={() => {
          if (!dragging) press.current = null;
        }}
        onClick={(event) => {
          if (suppressClick.current) return;
          const action = event.shiftKey ? dock.launch(app.id) : dock.activate(app.id);
          action.catch((error: unknown) => {
            console.error("Could not open", app.name, error);
            shake();
          });
        }}
        onAuxClick={(event) => {
          if (event.button === 1) dock.launch(app.id).catch(shake);
        }}
        onContextMenu={() => {
          const box = button.current!.getBoundingClientRect();
          openMenu({ kind: "app", appId: app.id, anchor: box.left + box.width / 2 });
        }}
      >
        <motion.span
          className="absolute left-1/2"
          style={{
            scale,
            width: size,
            height: size,
            marginLeft: -size / 2,
            top: (DOCK_HEIGHT - size) / 2 - 1,
            originY: 0.92,
          }}
        >
          <motion.span
            className="block size-full transition-transform duration-150 ease-out group-active:scale-90"
            initial={{ scale: 0.5 }}
            animate={{ scale: isPresent ? (dragging ? 1.14 : 1) : 0.5 }}
          >
            {icon && <img src={icon} alt="" draggable={false} className="size-full object-contain" />}
            {icon === null && <AppWindow className="text-ink-muted size-full" strokeWidth={1.25} />}
          </motion.span>
        </motion.span>
        <motion.span
          className="absolute bottom-1.5 left-1/2 h-[3px] -translate-x-1/2 rounded-full"
          initial={false}
          animate={{
            width: app.active ? 16 : windows > 1 ? 9 : 4,
            opacity: windows > 0 ? 1 : 0,
            backgroundColor: app.active ? "#a78bfa" : "#a1a1aa",
          }}
        />
      </button>
    </motion.div>
  );
});
