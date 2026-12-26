import { AnimatePresence, motion } from "motion/react";
import { Fragment, useEffect, useLayoutEffect, useMemo, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { useDockStore } from "../../stores/dockStore";
import { useDockKeys } from "../../hooks/useDockKeys";
import { useAutoHide, useOnScreen } from "../../hooks/useAutoHide";
import { useIslandLayout } from "../../hooks/useIslandLayout";
import { useShape } from "../../hooks/useShape";
import { useShownPieces } from "../../hooks/useShownPieces";
import { useIslandStore } from "../../stores/islandStore";
import { closeLauncher, useLauncherStore } from "../../stores/launcherStore";
import { usePreviewStore } from "../../stores/previewStore";
import { refreshRegions } from "../../services/regions";
import { system } from "../../services/system";
import { fitCapsules } from "../../utils/layout";
import { surface } from "../../utils/appearance";
import { type Block, blocksOf, type Zone, ZONES } from "../../utils/places";
import type { WidgetGroup } from "../../utils/widgets";
import { WidgetCard } from "../cards/cards";
import { DockSurface } from "../common/Capsule";
import { EditMode } from "../edit/EditMode";
import { DynamicIsland } from "../dynamic-island/DynamicIsland";
import { Launcher } from "../launcher/Launcher";
import { LauncherCapsule } from "../launcher/LauncherCapsule";
import { WindowPreviews } from "../previews/WindowPreviews";
import { PerformanceCapsule, performanceWidth } from "../widgets/PerformanceCapsule";
import { SystemCapsule, systemWidth } from "../widgets/SystemCapsule";
import { TRAY_WIDTH, TrayCapsule } from "../widgets/TrayCapsule";
import { DockMenu } from "./DockMenu";
import { AppCapsule } from "./AppCapsule";
import { ControlCapsule } from "./ControlCapsule";

/** How far capsule shadows reach. */
const SHADOW = 24;
const GAP = 8;

function useViewportWidth(): number {
  const [width, setWidth] = useState(window.innerWidth);
  useEffect(() => {
    const update = () => setWidth(window.innerWidth);
    window.addEventListener("resize", update);
    return () => window.removeEventListener("resize", update);
  }, []);
  return width;
}

const groupWidth = (group: WidgetGroup) =>
  group.kind === "performance" ? performanceWidth(group.widgets) : systemWidth(group.widgets);

const isGroup = (block: Block): block is WidgetGroup => "widgets" in block;

/** Measures processor and memory load only while someone can see it. */
function useMonitoring(shown: boolean) {
  const onScreen = useOnScreen();
  const on = shown && onScreen;
  useEffect(() => {
    if (!on) return;
    const set = (on: boolean) =>
      system.setMonitoring(on).catch((error: unknown) => {
        console.error("Could not change monitoring", error);
      });
    void set(true);
    return () => void set(false);
  }, [on]);
}

/** The middle keeps the place chosen for the whole dock as far as the edges allow. */
const COLUMNS = {
  left: "grid-cols-[auto_auto_1fr]",
  center: "grid-cols-[minmax(max-content,1fr)_auto_minmax(max-content,1fr)]",
  right: "grid-cols-[1fr_auto_auto]",
};

const JUSTIFY = { left: "justify-start", center: "justify-center", right: "justify-end" };

export function Dock() {
  const { apps, menu, closeMenu, editing } = useDockStore(
    useShallow(({ apps, menu, closeMenu, editing }) => ({
      apps,
      menu,
      closeMenu,
      editing,
    })),
  );
  const viewport = useViewportWidth();
  const pinned = useMemo(() => apps.filter((app) => app.pinned), [apps]);
  const running = useMemo(() => apps.filter((app) => !app.pinned), [apps]);
  const island = useIslandLayout();
  const setExpanded = useIslandStore((state) => state.setExpanded);
  useDockKeys();
  const preferences = useDockStore((state) => state.preferences);
  const { alignment, dockLayout, island: islandShows, launcherButton, places, tray } = preferences;
  const floating = surface(preferences, "appBackground") === "floating";
  const shape = useShape();
  const tucked = useAutoHide();
  const isShown = useShownPieces();
  const blocks = useMemo(() => {
    const of = (zone: Zone) => blocksOf(places[zone].filter(isShown));
    return { left: of("left"), center: of("center"), right: of("right") };
  }, [places, isShown]);
  const spread = blocks.left.length > 0 || blocks.right.length > 0;
  // Load readings are the first to make room for icons.
  const groups = ZONES.flatMap((zone) => blocks[zone]).filter(isGroup);
  const dispensable = [...groups].sort((a, b) => a.kind.localeCompare(b.kind));
  const taken =
    (islandShows.enabled ? island.width : 0) +
    (launcherButton ? shape.height : 0) +
    (tray ? TRAY_WIDTH + GAP : 0);
  const { shown, slot } = fitCapsules(
    apps.length,
    viewport - taken,
    dispensable.map(groupWidth),
    shape,
  );
  const fits = (block: Block) => !isGroup(block) || shown[dispensable.indexOf(block)];
  useMonitoring(groups.some((group) => group.kind === "performance" && fits(group)));
  const launcherOpen = useLauncherStore((state) => state.open);
  const preview = usePreviewStore((state) => state.preview);

  // Capsules that only move, without changing size, are not noticed otherwise.
  useLayoutEffect(refreshRegions);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      // With the keyboard in the dock, `useDockKeys` goes one step at a time.
      if (event.key !== "Escape" || useLauncherStore.getState().dockFocused) return;
      const { menu, setEditing } = useDockStore.getState();
      if (!menu) setEditing(false);
      closeMenu();
      setExpanded(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [closeMenu, setExpanded]);

  const draw = (block: Block, index: number) => {
    if (!fits(block)) return null;
    switch (block.kind) {
      case "performance":
        return <PerformanceCapsule key={`load-${index}`} widgets={block.widgets} />;
      case "system":
        return <SystemCapsule key={`system-${index}`} widgets={block.widgets} />;
      case "island":
        return <DynamicIsland key="island" {...island} />;
      case "launcher":
        return <LauncherCapsule key="launcher" />;
      case "tray":
        return <TrayCapsule key="tray" />;
      case "controls":
        return <ControlCapsule key="controls" />;
      case "apps":
        return (
          <Fragment key="apps">
            {floating && apps.length > 0 && (
              <AppCapsule label="Dock applications" apps={[...pinned, ...running]} slot={slot} pinCount={pinned.length} />
            )}
            {!floating && pinned.length > 0 && (
              <AppCapsule label="Pinned applications" apps={pinned} slot={slot} pinCount={pinned.length} />
            )}
            {!floating && running.length > 0 && (
              <AppCapsule label="Running applications" apps={running} slot={slot} />
            )}
          </Fragment>
        );
    }
  };

  return (
    <motion.main
      className={`flex h-full items-end pb-(--dock-margin) ${JUSTIFY[alignment]}`}
      initial={false}
      animate={{ y: tucked ? shape.height + shape.margin + SHADOW : 0 }}
      onUpdate={refreshRegions}
      onAnimationComplete={refreshRegions}
      onPointerDown={(event) => {
        const target = event.target as Element;
        if (menu && !target.closest("[role=menu], [data-card]")) closeMenu();
        if (!target.closest("[data-island]")) setExpanded(false);
        if (!target.closest("[data-launcher], [data-launcher-button]")) closeLauncher();
      }}
    >
      {editing ? (
        <EditMode />
      ) : (
        <div
          className={`dock-row relative items-end gap-2 px-3 ${
            spread ? `grid w-full ${COLUMNS[alignment]}` : `flex shrink-0 ${JUSTIFY[alignment]}`
          } ${dockLayout === "fullWidth" ? "w-full" : ""}`}
        >
          {dockLayout !== "capsules" && <DockSurface />}
          {ZONES.map(
            (zone) =>
              (spread || zone === "center") && (
                <div key={zone} data-side={zone} className={`flex items-end gap-2 ${JUSTIFY[zone]}`}>
                  {blocks[zone].map(draw)}
                </div>
              ),
          )}
        </div>
      )}
      <AnimatePresence>{launcherOpen && <Launcher key="launcher" />}</AnimatePresence>
      <AnimatePresence>
        {preview && !launcherOpen && !menu && (
          <WindowPreviews key={preview.appId} {...preview} viewport={viewport} />
        )}
      </AnimatePresence>
      <AnimatePresence>
        {menu?.kind === "card" && <WidgetCard key={menu.card} menu={menu} viewport={viewport} />}
        {menu && menu.kind !== "card" && (
          <DockMenu key={menu.kind === "app" ? menu.appId : menu.kind} menu={menu} viewport={viewport} />
        )}
      </AnimatePresence>
    </motion.main>
  );
}
