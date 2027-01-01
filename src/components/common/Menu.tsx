import type { LucideIcon } from "lucide-react";
import { Check } from "lucide-react";
import { motion } from "motion/react";
import { type KeyboardEvent, type ReactNode, useRef } from "react";
import { usePopup } from "../../hooks/usePopup";
import { useMotionTokens } from "../../hooks/useShape";
import { refreshRegions } from "../../services/regions";

const WIDTH = 248;
const EDGE = 12;

const STEPS: Record<string, (index: number, count: number) => number> = {
  ArrowDown: (index, count) => (index + 1) % count,
  ArrowUp: (index, count) => (index <= 0 ? count : index) - 1,
  Home: () => 0,
  End: (_, count) => count - 1,
};

const items = (menu: HTMLElement | null) => [
  ...(menu?.querySelectorAll<HTMLElement>("[role^=menuitem]") ?? []),
];

interface MenuProps {
  label: string;
  /** Horizontal centre of whatever opened the menu. */
  anchor: number;
  viewport: number;
  children: ReactNode;
}

export function Menu({ label, anchor, viewport, children }: MenuProps) {
  const element = useRef<HTMLDivElement>(null);
  const { fade } = useMotionTokens();
  const left = Math.max(EDGE, Math.min(viewport - WIDTH - EDGE, anchor - WIDTH / 2));

  usePopup(element);

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const step = STEPS[event.key];
    if (!step) return;
    event.preventDefault();
    const all = items(event.currentTarget);
    all[step(all.indexOf(document.activeElement as HTMLElement), all.length)]?.focus();
  };

  return (
    <motion.div
      ref={element}
      onKeyDown={onKeyDown}
      role="menu"
      aria-label={label}
      className="menu fixed z-20 p-1.5"
      style={{ left, width: WIDTH, bottom: "calc(var(--dock-top) + 12px)", originX: (anchor - left) / WIDTH, originY: 1 }}
      initial={{ opacity: 0, scale: 0.94, y: 8 }}
      animate={{ opacity: 1, scale: 1, y: 0 }}
      exit={{ opacity: 0, scale: 0.97, y: 4, transition: fade }}
      onAnimationComplete={refreshRegions}
    >
      {children}
    </motion.div>
  );
}

export function MenuHeading({ children }: { children: ReactNode }) {
  return <div className="text-ink-muted truncate px-2.5 pt-1 pb-1.5 text-[11px]">{children}</div>;
}

export function MenuSeparator() {
  return <div role="separator" className="bg-line mx-2.5 my-1.5 h-px" />;
}

interface MenuItemProps {
  icon?: LucideIcon;
  onSelect: () => void;
  onKeyDown?: (event: KeyboardEvent) => void;
  /** Makes the item a toggle. */
  checked?: boolean;
  children: ReactNode;
}

export function MenuItem({ icon: Icon, onSelect, onKeyDown, checked, children }: MenuItemProps) {
  return (
    <button
      type="button"
      role={checked === undefined ? "menuitem" : "menuitemcheckbox"}
      aria-checked={checked}
      className="flex h-8 w-full min-w-0 items-center gap-2.5 rounded-lg px-2.5 text-left transition-colors duration-100 hover:bg-tint/8 active:bg-tint/12"
      onClick={onSelect}
      onKeyDown={onKeyDown}
    >
      {Icon && <Icon size={15} strokeWidth={1.75} className="text-ink-muted shrink-0" />}
      <span className="min-w-0 flex-1 truncate">{children}</span>
      {checked && <Check size={15} className="text-accent shrink-0" />}
    </button>
  );
}
