import type { LucideIcon } from "lucide-react";
import { motion } from "motion/react";
import { type ReactNode, useRef } from "react";
import { usePopup } from "../../hooks/usePopup";
import { useMotionTokens } from "../../hooks/useShape";
import { dock } from "../../services/dock";
import { refreshRegions } from "../../services/regions";
import { useDockStore } from "../../stores/dockStore";
import type { SystemPage } from "../../types/ipc";

const WIDTH = 320;
const EDGE = 12;

interface CardProps {
  label: string;
  /** Horizontal centre of whatever opened the card. */
  anchor: number;
  viewport: number;
  width?: number;
  children: ReactNode;
}

/** A small window above a widget. */
export function Card({ label, anchor, viewport, width = WIDTH, children }: CardProps) {
  const element = useRef<HTMLDivElement>(null);
  const { spring, fade } = useMotionTokens();
  const left = Math.max(EDGE, Math.min(viewport - width - EDGE, anchor - width / 2));
  usePopup(element);
  return (
    <motion.div
      ref={element}
      role="dialog"
      aria-label={label}
      data-card
      className="menu fixed z-20 p-4"
      style={{
        left,
        width,
        bottom: "calc(var(--dock-top) + 12px)",
        originX: (anchor - left) / width,
        originY: 1,
      }}
      initial={{ opacity: 0, scale: 0.94, y: 10 }}
      animate={{ opacity: 1, scale: 1, y: 0, transition: { ...spring, opacity: fade } }}
      exit={{ opacity: 0, scale: 0.97, y: 4, transition: fade }}
      onAnimationComplete={refreshRegions}
    >
      {children}
    </motion.div>
  );
}

export function openPage(page: SystemPage) {
  useDockStore.getState().closeMenu();
  dock.openPage(page).catch((error: unknown) => console.error("Could not open", page, error));
}

/** The way on to the whole page in Windows, for the few times it is needed. */
export function CardLinks({ links }: { links: [SystemPage, string][] }) {
  return (
    <div className="border-line mt-3 -mb-1.5 flex justify-between border-t pt-1.5">
      {links.map(([page, name]) => (
        <button
          key={page}
          type="button"
          className="text-ink-muted hover:text-ink -mx-2 h-8 rounded-lg px-2 transition-colors duration-100 hover:bg-tint/8"
          onClick={() => openPage(page)}
        >
          {name}
        </button>
      ))}
    </div>
  );
}

interface ToggleProps {
  icon: LucideIcon;
  name: string;
  on: boolean;
  busy?: boolean;
  onChange: (on: boolean) => void;
}

export function Toggle({ icon: Icon, name, on, busy, onChange }: ToggleProps) {
  return (
    <button
      type="button"
      role="switch"
      aria-label={name}
      aria-checked={on}
      disabled={busy}
      className={`flex h-10 flex-1 items-center gap-2.5 rounded-xl px-3 transition duration-150 enabled:active:scale-[0.98] disabled:opacity-60 ${
        on ? "bg-accent text-on-accent" : "bg-tint/8 enabled:hover:bg-tint/12"
      }`}
      onClick={() => onChange(!on)}
    >
      <Icon size={16} strokeWidth={1.9} />
      <span className="flex-1 text-left font-medium">{name}</span>
      <span className="text-[11px] opacity-80">{on ? "On" : "Off"}</span>
    </button>
  );
}

export function Bar({ value, warning = false }: { value: number; warning?: boolean }) {
  return (
    <div className="h-2 overflow-hidden rounded-full bg-tint/12">
      <div
        className={`h-full rounded-full ${warning ? "bg-warning" : "bg-accent"}`}
        style={{ width: `${value}%` }}
      />
    </div>
  );
}
