import { AnimatePresence, useMotionValue } from "motion/react";
import { useCallback, useEffect, useRef, useState } from "react";
import { on } from "../../services/dock";
import { dismissPreview, hoverApp, leavePreview, showPreview } from "../../stores/previewStore";
import { useDockStore } from "../../stores/dockStore";
import { useDropStore } from "../../stores/dropStore";
import type { DockApp } from "../../types/ipc";
import { useShape } from "../../hooks/useShape";
import { CAPSULE_PADDING, iconSize, move } from "../../utils/layout";
import { Capsule } from "../common/Capsule";
import { DockIcon } from "./DockIcon";
import { Tooltip } from "./Tooltip";

const TOOLTIP_DELAY = 350;

interface AppCapsuleProps {
  apps: DockApp[];
  slot: number;
}

export function AppCapsule({ apps, slot }: AppCapsuleProps) {
  const shape = useShape();
  const row = useRef<HTMLDivElement>(null);
  const pointer = useMotionValue<number | null>(null);
  const [hovered, setHovered] = useState<string | null>(null);
  const [held, setHeld] = useState<{ id: string; to: number } | null>(null);
  const [tooltip, setTooltip] = useState<string | null>(null);
  const menuOpen = useDockStore((state) => state.menu !== null);
  const reorderApps = useDockStore((state) => state.reorderApps);

  // An application can close while it is being dragged.
  const ids = apps.map((app) => app.id);
  const drag = held && ids.includes(held.id) ? held : null;
  const lost = held !== drag;
  useEffect(() => {
    if (lost) setHeld(null);
  }, [lost]);

  const rest = useCallback(() => {
    pointer.set(null);
    setHovered(null);
  }, [pointer]);

  const middleOf = (id: string) =>
    row.current!.getBoundingClientRect().left + (ids.indexOf(id) + 0.5) * slot;

  // Applications with windows show those; the others just say their name.
  const onHover = (id: string) => {
    setHovered(id);
    if (drag || menuOpen || !row.current) return;
    if (!apps.find((app) => app.id === id)?.windows.length) return leavePreview();
    hoverApp(id, middleOf(id));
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

  const order = drag ? move(ids, ids.indexOf(drag.id), drag.to) : ids;
  // Files that are held over an icon, or did not open, are more important than its name.
  const aimed = useDropStore(({ target }) => (target?.kind === "app" ? target.id : null));
  const problem = useDropStore((state) => state.problem);
  const failed = !aimed && problem?.on.kind === "app" ? problem.on.id : null;
  const labelled = aimed ?? failed ?? tooltip;
  const tooltipIndex = apps.findIndex((app) => app.id === labelled);
  const name = apps[tooltipIndex]?.name;

  return (
    <Capsule background="appBackground" label="Dock applications" width={apps.length * slot + CAPSULE_PADDING * 2}>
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
              slot={slot}
              size={iconSize(slot, shape)}
              pointer={pointer}
              onHover={onHover}
              onChoose={() => showPreview(app.id, middleOf(app.id))}
              onDragTo={(to) => {
                pointer.set(null);
                dismissPreview();
                setHeld((current) =>
                  current?.id === app.id && current.to === to ? current : { id: app.id, to },
                );
              }}
              onDrop={(to) => {
                setHeld(null);
                const from = ids.indexOf(app.id);
                if (to !== null && from >= 0 && to !== from) reorderApps(move(ids, from, to));
              }}
            />
          ))}
        </AnimatePresence>
        <AnimatePresence>
          {tooltipIndex >= 0 && (
            <Tooltip key="tooltip" text={aimed ? `Open with ${name}` : failed ? problem!.text : name!} x={(tooltipIndex + 0.5) * slot} />
          )}
        </AnimatePresence>
      </div>
    </Capsule>
  );
}
