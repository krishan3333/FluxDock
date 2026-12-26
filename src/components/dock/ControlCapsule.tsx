import { SlidersHorizontal } from "lucide-react";
import { useRef } from "react";
import { useDockStore } from "../../stores/dockStore";
import { useShape } from "../../hooks/useShape";
import { Capsule } from "../common/Capsule";

export function ControlCapsule() {
  const { height } = useShape();
  const capsule = useRef<HTMLElement>(null);
  const open = useDockStore((state) => state.menu?.kind === "dock");
  const openMenu = useDockStore((state) => state.openMenu);
  const closeMenu = useDockStore((state) => state.closeMenu);

  // Pressing anywhere closes an open menu, so by the time the click arrives it
  // is already shut and must not be opened again.
  const wasOpen = useRef(false);

  const show = () => {
    const closing = wasOpen.current;
    wasOpen.current = false;
    if (closing) return;
    // Screen readers click without pressing.
    if (open) return closeMenu();
    const box = capsule.current!.getBoundingClientRect();
    openMenu({ kind: "dock", anchor: box.left + box.width / 2 });
  };

  return (
    <Capsule background="controlBackground" ref={capsule} label="FluxDock" width={height}>
      <button
        type="button"
        aria-label="FluxDock options"
        data-dock-options
        aria-haspopup="menu"
        aria-expanded={open}
        className="text-ink-muted hover:text-ink grid size-full place-items-center rounded-(--capsule-radius) transition duration-150 hover:bg-tint/5 active:scale-90"
        onPointerDown={() => (wasOpen.current = open)}
        onClick={show}
        onContextMenu={show}
      >
        <SlidersHorizontal size={18} strokeWidth={1.75} />
      </button>
    </Capsule>
  );
}
