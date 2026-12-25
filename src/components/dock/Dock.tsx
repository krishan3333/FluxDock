import { AnimatePresence } from "motion/react";
import { useEffect, useMemo, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { useDockStore } from "../../stores/dockStore";
import { useIslandLayout } from "../../hooks/useIslandLayout";
import { useIslandStore } from "../../stores/islandStore";
import { DynamicIsland } from "../dynamic-island/DynamicIsland";
import { slotWidth } from "../../utils/layout";
import { DockMenu } from "./DockMenu";
import { AppCapsule } from "./AppCapsule";
import { ControlCapsule } from "./ControlCapsule";

function useViewportWidth(): number {
  const [width, setWidth] = useState(window.innerWidth);
  useEffect(() => {
    const update = () => setWidth(window.innerWidth);
    window.addEventListener("resize", update);
    return () => window.removeEventListener("resize", update);
  }, []);
  return width;
}

export function Dock() {
  const { apps, nativeBackdrop, menu, closeMenu } = useDockStore(
    useShallow(({ apps, nativeBackdrop, menu, closeMenu }) => ({
      apps,
      nativeBackdrop,
      menu,
      closeMenu,
    })),
  );
  const viewport = useViewportWidth();
  const pinned = useMemo(() => apps.filter((app) => app.pinned), [apps]);
  const running = useMemo(() => apps.filter((app) => !app.pinned), [apps]);
  const island = useIslandLayout();
  const setExpanded = useIslandStore((state) => state.setExpanded);
  const slot = slotWidth(apps.length, viewport - island.width);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      closeMenu();
      setExpanded(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [closeMenu, setExpanded]);

  return (
    <main
      className={`flex h-full items-end justify-center gap-2 pb-3 ${nativeBackdrop ? "native-backdrop" : ""}`}
      onPointerDown={(event) => {
        const target = event.target as Element;
        if (menu && !target.closest("[role=menu]")) closeMenu();
        if (!target.closest("[data-island]")) setExpanded(false);
      }}
    >
      <DynamicIsland {...island} />
      {pinned.length > 0 && (
        <AppCapsule label="Pinned applications" apps={pinned} slot={slot} reorderable />
      )}
      {running.length > 0 && <AppCapsule label="Running applications" apps={running} slot={slot} />}
      <ControlCapsule />
      <AnimatePresence>
        {menu && (
          <DockMenu key={menu.kind === "app" ? menu.appId : "dock"} menu={menu} viewport={viewport} />
        )}
      </AnimatePresence>
    </main>
  );
}
