import { SlidersHorizontal } from "lucide-react";
import { useRef } from "react";
import { useDockStore } from "../../stores/dockStore";
import { DOCK_HEIGHT } from "../../utils/layout";
import { Capsule } from "../common/Capsule";

export function ControlCapsule() {
  const capsule = useRef<HTMLElement>(null);
  const open = useDockStore((state) => state.menu?.kind === "dock");
  const openMenu = useDockStore((state) => state.openMenu);

  // Pressing anywhere closes an open menu, so by the time the click arrives it
  // is already shut and must not be opened again.
  const wasOpen = useRef(false);

  const show = () => {
    const closing = wasOpen.current;
    wasOpen.current = false;
    if (closing) return;
    const box = capsule.current!.getBoundingClientRect();
    openMenu({ kind: "dock", anchor: box.left + box.width / 2 });
  };

  return (
    <Capsule ref={capsule} label="FluxDock" width={DOCK_HEIGHT}>
      <button
        type="button"
        aria-label="FluxDock options"
        aria-haspopup="menu"
        aria-expanded={open}
        className="text-ink-muted hover:text-ink grid size-full place-items-center rounded-[26px] transition duration-150 hover:bg-white/5 active:scale-90"
        onPointerDown={() => (wasOpen.current = open)}
        onClick={show}
        onContextMenu={show}
      >
        <SlidersHorizontal size={18} strokeWidth={1.75} />
      </button>
    </Capsule>
  );
}
