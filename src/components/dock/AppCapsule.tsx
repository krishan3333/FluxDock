import { AnimatePresence, useMotionValue } from "motion/react";
import { useCallback, useEffect, useRef, useState } from "react";
import { on } from "../../services/dock";
import { useDockStore } from "../../stores/dockStore";
import type { DockApp } from "../../types/ipc";
import { CAPSULE_PADDING, iconSize, move } from "../../utils/layout";
import { Capsule } from "../common/Capsule";
import { DockIcon } from "./DockIcon";
import { Tooltip } from "./Tooltip";

const TOOLTIP_DELAY = 350;

interface AppCapsuleProps {
  label: string;
  apps: DockApp[];
  slot: number;
  reorderable?: boolean;
}

export function AppCapsule({ label, apps, slot, reorderable = false }: AppCapsuleProps) {
  const row = useRef<HTMLDivElement>(null);
  const pointer = useMotionValue<number | null>(null);
  const [hovered, setHovered] = useState<string | null>(null);
  const [drag, setDrag] = useState<{ id: string; to: number } | null>(null);
  const [tooltip, setTooltip] = useState<string | null>(null);
  const menuOpen = useDockStore((state) => state.menu !== null);
  const reorderPins = useDockStore((state) => state.reorderPins);

  const rest = useCallback(() => {
    pointer.set(null);
    setHovered(null);
  }, [pointer]);

  useEffect(() => {
    const stop = on("dock:pointer-left", rest);
    return () => void stop.then((unlisten) => unlisten());
  }, [rest]);

  useEffect(() => {
    if (!hovered || drag || menuOpen) {
      setTooltip(null);
      return;
    }
    // Once a label is showing, moving along the row switches it at once.
    const timer = setTimeout(() => setTooltip(hovered), tooltip ? 0 : TOOLTIP_DELAY);
    return () => clearTimeout(timer);
  }, [hovered, drag, menuOpen, tooltip]);

  const ids = apps.map((app) => app.id);
  const order = drag ? move(ids, ids.indexOf(drag.id), drag.to) : ids;
  const tooltipIndex = apps.findIndex((app) => app.id === tooltip);

  return (
    <Capsule label={label} width={apps.length * slot + CAPSULE_PADDING * 2}>
      <div
        ref={row}
        className="absolute inset-y-0"
        style={{ left: CAPSULE_PADDING, width: apps.length * slot }}
        onPointerMove={(event) => {
          if (drag || !row.current) return;
          pointer.set(event.clientX - row.current.getBoundingClientRect().left);
        }}
        onPointerLeave={rest}
      >
        <AnimatePresence initial={false}>
          {apps.map((app) => (
            <DockIcon
              key={app.id}
              app={app}
              index={order.indexOf(app.id)}
              count={apps.length}
              slot={slot}
              size={iconSize(slot)}
              pointer={pointer}
              onHover={setHovered}
              onDragTo={
                reorderable
                  ? (to) => {
                      pointer.set(null);
                      setDrag((current) =>
                        current?.id === app.id && current.to === to ? current : { id: app.id, to },
                      );
                    }
                  : undefined
              }
              onDrop={(to) => {
                setDrag(null);
                if (to !== null && to !== ids.indexOf(app.id)) {
                  reorderPins(move(ids, ids.indexOf(app.id), to));
                }
              }}
            />
          ))}
        </AnimatePresence>
        <AnimatePresence>
          {tooltipIndex >= 0 && (
            <Tooltip key="tooltip" text={apps[tooltipIndex]!.name} x={(tooltipIndex + 0.5) * slot} />
          )}
        </AnimatePresence>
      </div>
    </Capsule>
  );
}
