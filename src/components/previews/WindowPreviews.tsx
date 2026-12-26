import { X } from "lucide-react";
import { motion, useIsPresent } from "motion/react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useMotionTokens } from "../../hooks/useShape";
import { dock } from "../../services/dock";
import { refreshRegions, trackRegion } from "../../services/regions";
import { useDockStore } from "../../stores/dockStore";
import { dismissPreview, keepPreview, leavePreview } from "../../stores/previewStore";
import type { DockApp, Size, WindowInfo } from "../../types/ipc";
import {
  layoutPreviews,
  panelLeft,
  PREVIEW_GAP,
  PREVIEW_PADDING,
  PREVIEW_TITLE,
  type PreviewCard,
} from "../../utils/previews";
import { AppImage } from "../common/AppImage";

const LIST_WIDTH = 300;
const RADIUS = 16;

function report(action: Promise<void>) {
  action.catch((error: unknown) => console.error("Preview action failed", error));
}

interface WindowPreviewsProps {
  appId: string;
  anchor: number;
  viewport: number;
}

/** The open windows of one application, live, above its icon. */
export function WindowPreviews({ appId, anchor, viewport }: WindowPreviewsProps) {
  const app = useDockStore((state) => state.apps.find(({ id }) => id === appId));
  const sizes = usePreviewSizes(app);
  const closed = !app || app.windows.length === 0;

  useEffect(() => {
    if (closed) dismissPreview();
  }, [closed]);

  // Sorted so that cards stay put while windows change places on the desktop.
  const windows = useMemo(
    () =>
      (app?.windows ?? [])
        .filter(({ handle }) => sizes.has(handle))
        .sort((a, b) => a.handle - b.handle),
    [app, sizes],
  );
  if (!app || windows.length === 0) return null;
  return <Panel app={app} windows={windows} sizes={sizes} anchor={anchor} viewport={viewport} />;
}

/** Asks again when a window opens, closes, or is minimised or restored. */
function usePreviewSizes(app: DockApp | undefined): Map<number, Size | null> {
  const [sizes, setSizes] = useState(new Map<number, Size | null>());
  const key = app?.windows
    .map(({ handle, minimized }) => `${handle}:${minimized}`)
    .sort()
    .join();
  useEffect(() => {
    if (!key) return;
    let current = true;
    const handles = key.split(",").map((part) => parseInt(part, 10));
    dock
      .previewSizes(handles)
      .catch((error: unknown) => {
        console.error("Could not measure the windows", error);
        return handles.map(() => null);
      })
      .then((found) => {
        if (current) setSizes(new Map(handles.map((handle, i) => [handle, found[i] ?? null])));
      });
    return () => {
      current = false;
    };
  }, [key]);
  return sizes;
}

interface PanelProps {
  app: DockApp;
  windows: WindowInfo[];
  sizes: Map<number, Size | null>;
  anchor: number;
  viewport: number;
}

function Panel({ app, windows, sizes, anchor, viewport }: PanelProps) {
  const element = useRef<HTMLDivElement>(null);
  const isPresent = useIsPresent();
  const { fade } = useMotionTokens();
  const [settled, setSettled] = useState(false);
  const layout = useMemo(
    () => layoutPreviews(windows.map(({ handle }) => sizes.get(handle) ?? null), viewport - 24),
    [windows, sizes, viewport],
  );
  const width = layout?.width ?? LIST_WIDTH;
  const left = panelLeft(anchor, width, viewport);

  useLayoutEffect(() => {
    if (!isPresent || !element.current) return;
    return trackRegion(element.current, { radius: RADIUS, blur: false });
  }, [isPresent]);

  // The pictures are drawn by Windows above this panel, so they appear once it
  // stands still and go before it moves away.
  const pictures = layout
    ? windows
        .map(({ handle }, i) => [handle, layout.cards[i]!.thumbnail.width, sizes.get(handle) ? 1 : 0])
        .join(";")
    : "";
  useLayoutEffect(() => {
    if (!isPresent || !settled || !pictures || !element.current) return;
    const scale = window.devicePixelRatio;
    const places = [...element.current.querySelectorAll<HTMLElement>("[data-picture]")].map((place) => {
      const box = place.getBoundingClientRect();
      return {
        handle: Number(place.dataset.picture),
        x: box.left * scale,
        y: box.top * scale,
        width: box.width * scale,
        height: box.height * scale,
      };
    });
    report(dock.showPreviews(places));
    refreshRegions();
  }, [isPresent, settled, pictures, left]);
  useEffect(() => {
    if (!isPresent) return;
    return () => report(dock.showPreviews([]));
  }, [isPresent]);

  return (
    <motion.div
      ref={element}
      role="group"
      aria-label={`${app.name} windows`}
      data-previews
      className="menu fixed z-10"
      style={{
        left,
        width,
        padding: PREVIEW_PADDING,
        borderRadius: RADIUS,
        bottom: "calc(var(--dock-top) + 12px)",
        originX: (anchor - left) / width,
        originY: 1,
      }}
      initial={{ opacity: 0, scale: 0.95, y: 10 }}
      animate={{ opacity: 1, scale: 1, y: 0 }}
      exit={{ opacity: 0, scale: 0.98, y: 4, transition: fade }}
      onAnimationComplete={() => {
        setSettled(true);
        refreshRegions();
      }}
      onPointerEnter={keepPreview}
      onPointerLeave={leavePreview}
    >
      {layout ? (
        <div className="flex" style={{ gap: PREVIEW_GAP }}>
          {windows.map((window, i) => (
            <Card
              key={window.handle}
              appId={app.id}
              window={window}
              card={layout.cards[i]!}
              height={layout.height}
              live={!!sizes.get(window.handle)}
            />
          ))}
        </div>
      ) : (
        <div className="menu-scroll max-h-96 overflow-y-auto">
          {windows.map((window) => (
            <Row key={window.handle} appId={app.id} window={window} />
          ))}
        </div>
      )}
    </motion.div>
  );
}

function activate(window: WindowInfo) {
  dismissPreview();
  report(dock.focusWindow(window.handle));
}

const close = (window: WindowInfo) => report(dock.closeWindow(window.handle));

interface CardProps {
  appId: string;
  window: WindowInfo;
  card: PreviewCard;
  height: number;
  live: boolean;
}

function Card({ appId, window, card, height, live }: CardProps) {
  return (
    <div
      className="group/card relative rounded-[10px] transition-colors duration-100 hover:bg-tint/8"
      style={{ width: card.width }}
      onAuxClick={(event) => event.button === 1 && close(window)}
    >
      <ActivateButton window={window} />
      <div className="pointer-events-none relative flex items-center gap-2 pl-2" style={{ height: PREVIEW_TITLE }}>
        <AppImage id={appId} size={14} />
        <span className="min-w-0 flex-1 truncate text-[11px]">{window.title}</span>
        <CloseButton window={window} />
      </div>
      <div className="pointer-events-none relative grid place-items-center pb-1.5" style={{ height: height + 6 }}>
        {live ? (
          <div
            data-picture={window.handle}
            className="rounded-[4px] bg-tint/5"
            style={{ width: card.thumbnail.width, height: card.thumbnail.height }}
          />
        ) : (
          <div className="flex flex-col items-center gap-2.5">
            <AppImage id={appId} size={40} />
            <span className="text-ink-muted text-[11px]">
              {window.minimized ? "Minimised" : "No preview"}
            </span>
          </div>
        )}
      </div>
    </div>
  );
}

function Row({ appId, window }: { appId: string; window: WindowInfo }) {
  return (
    <div className="group/card relative rounded-lg transition-colors duration-100 hover:bg-tint/8">
      <ActivateButton window={window} />
      <div className="pointer-events-none relative flex h-8 items-center gap-2.5 pr-1 pl-2">
        <AppImage id={appId} size={16} />
        <span className={`min-w-0 flex-1 truncate ${window.minimized ? "text-ink-muted" : ""}`}>
          {window.title}
        </span>
        <CloseButton window={window} />
      </div>
    </div>
  );
}

function ActivateButton({ window }: { window: WindowInfo }) {
  return (
    <button
      type="button"
      aria-label={window.title}
      data-window={window.handle}
      className="absolute inset-0 rounded-[10px]"
      onClick={() => activate(window)}
    />
  );
}

function CloseButton({ window }: { window: WindowInfo }) {
  return (
    <button
      type="button"
      aria-label={`Close ${window.title}`}
      className="text-ink-muted hover:text-ink pointer-events-auto mr-0.5 grid size-6 shrink-0 place-items-center rounded-md opacity-0 transition duration-100 group-hover/card:opacity-100 hover:bg-tint/12 focus-visible:opacity-100 active:scale-90"
      onClick={() => close(window)}
    >
      <X size={13} />
    </button>
  );
}
