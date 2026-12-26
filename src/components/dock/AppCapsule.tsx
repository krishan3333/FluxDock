import { AnimatePresence, useMotionValue } from "motion/react";
import { useCallback, useEffect, useRef, useState } from "react";
import { on } from "../../services/dock";
import { dismissPreview, hoverApp, leavePreview } from "../../stores/previewStore";
import { useDockStore } from "../../stores/dockStore";
import type { DockApp } from "../../types/ipc";
import { useShape } from "../../hooks/useShape";
import { CAPSULE_PADDING, iconSize, move } from "../../utils/layout";
import { Capsule } from "../common/Capsule";
import { DockIcon } from "./DockIcon";
import { Tooltip } from "./Tooltip";

const TOOLTIP_DELAY = 350;

interface AppCapsuleProps {
  label: string;
  apps: DockApp[];
  slot: number;
  /** Only this leading part of the row accepts drops. */
  pinCount?: number;
}

export function AppCapsule({ label, apps, slot, pinCount = 0 }: AppCapsuleProps) {
  const shape = useShape();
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

  // Applications with windows show those; the others just say their name.
  const onHover = (id: string) => {
    setHovered(id);
    if (drag || menuOpen || !row.current) return;
    const index = apps.findIndex((app) => app.id === id);
    if (!apps[index]?.windows.length) return leavePreview();
    hoverApp(id, row.current.getBoundingClientRect().left + (index + 0.5) * slot);
  };

  useEffect(() => {
    const stop = on("dock:pointer-left", rest);
    return () => void stop.then((unlisten) => unlisten());
  }, [rest]);

  const hoveredIsOpen = apps.some((app) => app.id === hovered && app.windows.length > 0);
  useEffect(() => {
    if (!hovered || hoveredIsOpen || drag || menuOpen) {
      setTooltip(null);
      return;
    }
    // Once a label is showing, moving along the row switches it at once.
    const timer = setTimeout(() => setTooltip(hovered), tooltip ? 0 : TOOLTIP_DELAY);
    return () => clearTimeout(timer);
  }, [hovered, hoveredIsOpen, drag, menuOpen, tooltip]);

  const ids = apps.map((app) => app.id);
  const order = drag ? move(ids, ids.indexOf(drag.id), drag.to) : ids;
  const tooltipIndex = apps.findIndex((app) => app.id === tooltip);

  return (
    <Capsule background="appBackground" label={label} width={apps.length * slot + CAPSULE_PADDING * 2}>
      <div
        ref={row}
        className="absolute inset-y-0"
        style={{ left: CAPSULE_PADDING, width: apps.length * slot }}
        onPointerMove={(event) => {
          if (drag || !row.current) return;
          pointer.set(event.clientX - row.current.getBoundingClientRect().left);
        }}
        onPointerLeave={() => {
          rest();
          leavePreview();
        }}
      >
        <AnimatePresence initial={false}>
          {apps.map((app) => (
            <DockIcon
              key={app.id}
              app={app}
              index={order.indexOf(app.id)}
              count={apps.length}
              pinCount={pinCount}
              slot={slot}
              size={iconSize(slot, shape)}
              pointer={pointer}
              onHover={onHover}
              onDragTo={
                app.pinned
                  ? (to) => {
                      pointer.set(null);
                      dismissPreview();
                      setDrag((current) =>
                        current?.id === app.id && current.to === to ? current : { id: app.id, to },
                      );
                    }
                  : undefined
              }
              onDrop={(to) => {
                setDrag(null);
                if (to !== null && to !== ids.indexOf(app.id)) {
                  const pins = ids.slice(0, pinCount);
                  reorderPins(move(pins, pins.indexOf(app.id), to));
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
