import {
  animate,
  motion,
  type MotionValue,
  useMotionValue,
  usePresence,
  useReducedMotionConfig,
  useSpring,
  useTransform,
} from "motion/react";
import { memo, type PointerEvent, useEffect, useRef, useState } from "react";
import { magnify } from "../../animations/magnify";
import { instant } from "../../animations/springs";
import { useMotionTokens, useShape } from "../../hooks/useShape";
import { dock } from "../../services/dock";
import { useBadge } from "../../stores/badgeStore";
import { useDockStore } from "../../stores/dockStore";
import { useDropStore } from "../../stores/dropStore";
import type { DockApp } from "../../types/ipc";
import { AppImage } from "../common/AppImage";
import { Badge } from "./Badge";
import { slotAt } from "../../utils/layout";
import { indicatorWidth } from "../../utils/appearance";

const DRAG_THRESHOLD = 5;

interface DockIconProps {
  app: DockApp;
  index: number;
  count: number;
  slot: number;
  size: number;
  pointer: MotionValue<number | null>;
  onHover: (id: string) => void;
  /** Shows the windows to choose from. */
  onChoose: () => void;
  onDragTo: (slotIndex: number) => void;
  onDrop: (slotIndex: number | null) => void;
}

function describe(app: DockApp, unread: number): string {
  const { length } = app.windows;
  const news = unread > 0 ? `, ${unread} unread` : "";
  if (length === 0) return `Open ${app.name}${news}`;
  const state = (app.active ? ", active" : app.attention ? ", needs attention" : "") + news;
  return `${app.name}, ${length} ${length === 1 ? "window" : "windows"}${state}`;
}

export const DockIcon = memo(function DockIcon(props: DockIconProps) {
  const { app, index, count, slot, size, pointer, onHover, onChoose, onDragTo, onDrop } = props;
  const openMenu = useDockStore((state) => state.openMenu);
  const indicator = useDockStore((state) => state.preferences.indicatorStyle);
  const middleClick = useDockStore((state) => state.preferences.middleClick);
  const unread = useBadge(app.id);
  const aimed = useDropStore(({ target }) => target?.kind === "app" && target.id === app.id);
  const { height, maxScale: largest } = useShape();
  const { physics, spring } = useMotionTokens();
  const reducedMotion = useReducedMotionConfig() ?? false;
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
  }, [position, index, slot, dragging, reducedMotion, spring]);

  const maxScale = reducedMotion ? 1 : largest;
  const effect = (value: number | null) =>
    magnify({ pointer: value, index, count, slot, icon: size, maxScale });
  const scale = useSpring(
    useTransform(() => effect(pointer.get()).scale),
    physics,
  );
  const shift = useSpring(
    useTransform(() => effect(pointer.get()).shift),
    physics,
  );
  const x = useTransform(() => position.get() + shift.get());

  const shake = () => {
    if (button.current) {
      animate(button.current, { x: [0, -5, 5, -3, 3, 0] }, { duration: 0.35 });
    }
  };

  const onPointerMove = (event: PointerEvent<HTMLButtonElement>) => {
    const current = press.current;
    if (!current) return;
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
        aria-label={describe(app, unread)}
        data-app={app.id}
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
          // The keyboard cannot reach the previews, so it takes turns instead.
          const pointed = event.detail > 0;
          if (windows > 1 && pointed && !event.ctrlKey && !event.shiftKey) return onChoose();
          const action = event.shiftKey ? dock.launch(app.id, event.ctrlKey) : dock.activate(app.id);
          action.catch((error: unknown) => {
            console.error("Could not open", app.name, error);
            shake();
          });
        }}
        onAuxClick={(event) => {
          if (event.button !== 1) return;
          const closing = middleClick === "close" && windows > 0;
          (closing ? dock.closeAll(app.id) : dock.launch(app.id)).catch(shake);
        }}
        onContextMenu={() => {
          const box = button.current!.getBoundingClientRect();
          openMenu({ kind: "app", appId: app.id, anchor: box.left + box.width / 2 });
        }}
      >
        {aimed && <span className="bg-accent/20 ring-accent absolute inset-x-0.5 inset-y-1.5 rounded-xl ring-2" />}
        {app.attention && (
          <motion.span
            className="bg-warning/25 absolute inset-x-0.5 inset-y-1.5 rounded-xl"
            initial={{ opacity: 0 }}
            animate={{ opacity: reducedMotion ? 1 : [0, 1, 0.2, 1, 0.2, 1, 0.2, 1] }}
            transition={{ duration: reducedMotion ? 0 : 3.5, ease: "easeInOut" }}
          />
        )}
        <motion.span
          className="app-icon absolute left-1/2"
          style={{
            scale,
            width: size,
            height: size,
            marginLeft: -size / 2,
            top: (height - size) / 2 - 1,
            originY: 0.92,
          }}
        >
          <motion.span
            className="block size-full transition-transform duration-150 ease-out group-active:scale-90"
            initial={{ scale: 0.5 }}
            animate={{ scale: isPresent ? (dragging ? 1.14 : 1) : 0.5 }}
          >
            <AppImage id={app.id} size={size} />
            <Badge count={unread} />
          </motion.span>
        </motion.span>
        <motion.span
          className={`running-mark absolute left-1/2 -translate-x-1/2 rounded-full transition-colors ${
            indicator === "dots" ? "bottom-[3px] h-1" : "bottom-1.5 h-[3px]"
          } ${app.active ? "bg-accent" : app.attention ? "bg-warning" : "bg-ink-muted"}`}
          initial={false}
          animate={{
            width: indicatorWidth(indicator, app.active || app.attention, windows),
            opacity: windows > 0 && indicator !== "none" ? 1 : 0,
          }}
        />
      </button>
    </motion.div>
  );
});
