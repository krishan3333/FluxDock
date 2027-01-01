import { Check, Plus, RotateCcw, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { type KeyboardEvent, type PointerEvent, useLayoutEffect, useRef, useState } from "react";
import { useAvailable, useShownPieces } from "../../hooks/useShownPieces";
import { useMotionTokens } from "../../hooks/useShape";
import { refreshRegions, trackRegion } from "../../services/regions";
import { useDockStore } from "../../stores/dockStore";
import type { DockPreferences, Piece } from "../../types/ipc";
import {
  canHide,
  DEFAULT_PLACES,
  isSpread,
  PIECES,
  placePiece,
  showPiece,
  stepPiece,
  type Zone,
  ZONES,
} from "../../utils/places";
import { AppImage } from "../common/AppImage";
import { Segmented } from "../settings/controls";

const ZONE_NAMES: Record<Zone, string> = { left: "Left edge", center: "Middle", right: "Right edge" };
/** A press that moves less than this is a click. */
const DEAD_ZONE = 4;

interface Drag {
  piece: Piece;
  /** Where the pointer is, and where the tile was taken hold of. */
  x: number;
  y: number;
  target: { zone: Zone; before: Piece | null } | null;
}

/** Where a tile let go at this height of the row would go. */
function targetAt(row: HTMLElement, piece: Piece, x: number): Drag["target"] {
  const zones = [...row.querySelectorAll<HTMLElement>("[data-zone]")];
  const element =
    zones.find((zone) => x <= zone.getBoundingClientRect().right + DEAD_ZONE) ?? zones[zones.length - 1];
  if (!element) return null;
  const next = [...element.querySelectorAll<HTMLElement>("[data-piece]")].find((tile) => {
    const box = tile.getBoundingClientRect();
    return tile.dataset.piece !== piece && x < box.left + box.width / 2;
  });
  return { zone: element.dataset.zone as Zone, before: (next?.dataset.piece as Piece | undefined) ?? null };
}

/** Takes the place of the dock while its parts are being moved. */
export function EditMode() {
  const preferences = useDockStore((state) => state.preferences);
  const setEditing = useDockStore((state) => state.setEditing);
  const setPreferences = useDockStore((state) => state.setPreferences);
  const { places, alignment } = preferences;
  const available = useAvailable();
  const shown = useShownPieces();
  const { fade } = useMotionTokens();
  const row = useRef<HTMLDivElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<Drag | null>(null);
  const [said, setSaid] = useState("");
  const [before] = useState<Partial<DockPreferences>>(() => {
    const { places, widgets, island, launcherButton, tray, bin, alignment } = preferences;
    return { places, widgets, island, launcherButton, tray, bin, alignment };
  });
  /** Moving to another zone makes a new tile, which must get the keyboard back. */
  const refocus = useRef<Piece | null>(null);

  const change = (change: Partial<DockPreferences>) =>
    setPreferences(change).catch((error: unknown) => {
      console.error("Could not change the arrangement", error);
      setSaid("That could not be saved");
    });

  useLayoutEffect(() => {
    const stop = [row, panel].map((element) =>
      trackRegion(element.current!, { radius: 18, blur: false, dockPart: true }),
    );
    // Only someone who uses the keyboard needs it here.
    if (document.hasFocus()) row.current!.querySelector<HTMLElement>("[data-piece]")?.focus();
    return () => stop.forEach((stop) => stop());
  }, []);

  useLayoutEffect(() => {
    if (!refocus.current) return;
    row.current!.querySelector<HTMLElement>(`[data-piece="${refocus.current}"]`)?.focus();
    refocus.current = null;
  }, [places]);

  const show = (piece: Piece, on: boolean) => {
    void change(showPiece(preferences, piece, on));
    setSaid(`${PIECES[piece].name} ${on ? "added" : "hidden"}`);
  };

  const onKeyDown = (event: KeyboardEvent, piece: Piece) => {
    const by = event.key === "ArrowLeft" ? -1 : event.key === "ArrowRight" ? 1 : 0;
    if (by) {
      event.preventDefault();
      const next = stepPiece(places, piece, by, shown);
      if (next === places) return;
      refocus.current = piece;
      void change({ places: next });
      const zone = ZONES.find((zone) => next[zone].includes(piece))!;
      const seen = next[zone].filter(shown);
      setSaid(`${PIECES[piece].name}: ${ZONE_NAMES[zone]}, ${seen.indexOf(piece) + 1} of ${seen.length}`);
    } else if (event.key === "Delete" && canHide(piece)) {
      event.preventDefault();
      show(piece, false);
    }
  };

  const start = useRef<{ piece: Piece; x: number } | null>(null);
  const dragHandlers = (piece: Piece) => ({
    onPointerDown: (event: PointerEvent<HTMLElement>) => {
      if (event.button !== 0) return;
      event.currentTarget.setPointerCapture(event.pointerId);
      start.current = { piece, x: event.clientX };
    },
    onPointerMove: (event: PointerEvent<HTMLElement>) => {
      if (!start.current || (!drag && Math.abs(event.clientX - start.current.x) < DEAD_ZONE)) return;
      const { clientX: x, clientY: y } = event;
      setDrag({ piece, x, y, target: targetAt(row.current!, piece, x) });
    },
    onPointerUp: () => {
      if (drag?.target) void change({ places: placePiece(places, piece, drag.target.zone, drag.target.before) });
      start.current = null;
      setDrag(null);
    },
    onLostPointerCapture: () => {
      start.current = null;
      setDrag(null);
    },
  });

  const hidden = (Object.keys(PIECES) as Piece[]).filter((piece) => available(piece) && !shown(piece));
  const marker = (zone: Zone, before: Piece | null) =>
    drag?.target?.zone === zone && drag.target.before === before && (
      <span data-marker className="bg-accent h-11 w-[3px] shrink-0 rounded-full" />
    );

  return (
    <>
      <div
        ref={row}
        role="group"
        aria-label="Parts of the dock"
        className="menu mx-3 grid w-full grid-cols-[minmax(84px,1fr)_minmax(0,auto)_minmax(84px,1fr)] gap-2 p-2"
      >
        {ZONES.map((zone) => {
          const pieces = places[zone].filter(shown);
          return (
            <section
              key={zone}
              data-zone={zone}
              aria-label={ZONE_NAMES[zone]}
              className={`flex h-16 min-w-0 items-center gap-1 rounded-xl border border-dashed px-1.5 transition-colors duration-100 ${
                drag?.target?.zone === zone ? "border-accent bg-accent/10" : "border-ink-muted/40"
              } ${zone === "center" ? "justify-center" : zone === "right" ? "justify-end" : ""}`}
            >
              {pieces.length === 0 && !drag?.target && (
                <span className="text-ink-muted w-full text-center text-[11px]">{ZONE_NAMES[zone]}</span>
              )}
              {pieces.map((piece) => (
                <div
                  key={piece}
                  className="relative flex w-[68px] min-w-9 shrink items-center"
                >
                  {marker(zone, piece)}
                  <button
                    type="button"
                    data-piece={piece}
                    aria-label={PIECES[piece].name}
                    aria-description={`Arrow keys move it${canHide(piece) ? ", Delete hides it" : ""}`}
                    className={`bg-tint/8 hover:bg-tint/14 h-14 min-w-0 flex-1 cursor-grab touch-none rounded-lg active:cursor-grabbing ${
                      drag?.piece === piece ? "opacity-35" : ""
                    }`}
                    onKeyDown={(event) => onKeyDown(event, piece)}
                    {...dragHandlers(piece)}
                  >
                    <Tile piece={piece} />
                  </button>
                  {canHide(piece) && !drag && (
                    <button
                      type="button"
                      tabIndex={-1}
                      aria-label={`Hide ${PIECES[piece].name}`}
                      className="bg-surface border-line text-ink-muted hover:text-ink absolute -top-1 -right-0.5 grid size-5 place-items-center rounded-full border"
                      onClick={() => show(piece, false)}
                    >
                      <X size={11} strokeWidth={2.5} />
                    </button>
                  )}
                </div>
              ))}
              {marker(zone, null)}
            </section>
          );
        })}
      </div>

      <motion.div
        ref={panel}
        role="dialog"
        aria-label="Edit dock"
        className="menu fixed left-1/2 z-20 flex w-max max-w-[calc(100vw_-_24px)] flex-col gap-3 p-4"
        style={{ bottom: "calc(var(--dock-margin) + 92px)", x: "-50%" }}
        initial={{ opacity: 0, y: 8 }}
        animate={{ opacity: 1, y: 0, transition: fade }}
        onAnimationComplete={refreshRegions}
      >
        <div className="flex items-center gap-6">
          <div className="mr-auto">
            <h2 className="text-[13px] font-semibold">Edit dock</h2>
            <p className="text-ink-muted">Drag parts to where you want them, also to the edges of the screen.</p>
          </div>
          <PanelButton onClick={() => (void change(before), setEditing(false))}>Cancel</PanelButton>
          <PanelButton primary onClick={() => setEditing(false)}>
            <Check size={14} strokeWidth={2.5} />
            Done
          </PanelButton>
        </div>
        {hidden.length > 0 && (
          <div className="flex flex-wrap items-center gap-1.5">
            <span className="text-ink-muted mr-1">Hidden</span>
            {hidden.map((piece) => (
              <PanelButton key={piece} label={`Add ${PIECES[piece].name}`} onClick={() => show(piece, true)}>
                <Plus size={13} strokeWidth={2.25} />
                {PIECES[piece].name}
              </PanelButton>
            ))}
          </div>
        )}
        <div className="flex items-center gap-3">
          <span className="text-ink-muted">{isSpread(places, shown) ? "Middle part" : "Whole dock"}</span>
          <Segmented
            label="Position"
            value={alignment}
            options={[
              { value: "left", name: "Left" },
              { value: "center", name: "Center" },
              { value: "right", name: "Right" },
            ]}
            onChange={(alignment) => void change({ alignment })}
          />
          <span className="flex-1" />
          <PanelButton onClick={() => void change({ places: DEFAULT_PLACES })}>
            <RotateCcw size={13} strokeWidth={2} />
            Usual order
          </PanelButton>
        </div>
        <div role="status" className="sr-only">
          {said}
        </div>
      </motion.div>

      <AnimatePresence>
        {drag && (
          <motion.div
            data-ghost
            className="menu pointer-events-none fixed z-30 h-14 w-[68px]"
            style={{ left: drag.x - 34, top: drag.y - 34 }}
            initial={{ opacity: 0, scale: 0.9 }}
            animate={{ opacity: 1, scale: 1.06 }}
            exit={{ opacity: 0, transition: fade }}
          >
            <Tile piece={drag.piece} />
          </motion.div>
        )}
      </AnimatePresence>
    </>
  );
}

function Tile({ piece }: { piece: Piece }) {
  const { icon: Icon, name } = PIECES[piece];
  return (
    <span className="flex h-full flex-col items-center justify-center gap-1.5 px-0.5">
      {piece === "apps" ? <SomeApps /> : <Icon size={19} strokeWidth={1.75} />}
      <span className="w-full truncate text-center text-[11px] leading-3">{name}</span>
    </span>
  );
}

function SomeApps() {
  const apps = useDockStore((state) => state.apps);
  const Icon = PIECES.apps.icon;
  if (apps.length === 0) return <Icon size={19} strokeWidth={1.75} />;
  return (
    <span className="flex h-[19px] max-w-full items-center justify-center gap-0.5 overflow-hidden">
      {apps.slice(0, 3).map((app) => (
        <AppImage key={app.id} id={app.id} size={16} />
      ))}
    </span>
  );
}

interface PanelButtonProps {
  children: React.ReactNode;
  label?: string;
  primary?: boolean;
  onClick: () => void;
}

function PanelButton({ children, label, primary, onClick }: PanelButtonProps) {
  return (
    <button
      type="button"
      aria-label={label}
      className={`flex h-8 items-center gap-1.5 rounded-lg px-3 transition duration-150 active:scale-[0.97] ${
        primary ? "bg-accent text-on-accent font-semibold" : "bg-tint/8 hover:bg-tint/14"
      }`}
      onClick={onClick}
    >
      {children}
    </button>
  );
}
