import { Search } from "lucide-react";
import { motion, useIsPresent } from "motion/react";
import { type InputHTMLAttributes, type KeyboardEvent, type ReactNode, useEffect, useLayoutEffect, useRef, useState } from "react";
import { useMotionTokens } from "../../hooks/useShape";
import { refreshRegions, trackRegion } from "../../services/regions";
import { useDockStore } from "../../stores/dockStore";

const WIDTH = 640;
const HEIGHT = 528;
const RADIUS = 20;

/** Above the dock, wherever that is. */
const PLACES = {
  left: () => ({ left: 12 }),
  center: (width: number) => ({ left: `max(12px, calc(50% - ${width / 2}px))` }),
  right: () => ({ right: 12 }),
};

interface PanelProps {
  label: string;
  width?: number;
  height?: number;
  /** In the middle of the screen, wherever the dock is. */
  centered?: boolean;
  onKeyDown: (event: KeyboardEvent) => void;
  children: ReactNode;
}

/** The large window above the dock that takes the keyboard. */
export function Panel({ label, width = WIDTH, height = HEIGHT, centered, onKeyDown, children }: PanelProps) {
  const element = useRef<HTMLElement>(null);
  const isPresent = useIsPresent();
  const { fade } = useMotionTokens();
  // Above its button when that is at the edge of the screen.
  const alignment = useDockStore(({ preferences: { places, alignment } }) =>
    centered ? "center" : places.left.includes("launcher") ? "left" : places.right.includes("launcher") ? "right" : alignment,
  );

  // Windows' blur cannot fade, so the panel is solid while it comes and goes and
  // turns to glass in between.
  const [settled, setSettled] = useState(false);
  const canBlur = useDockStore((state) => state.nativeBackdrop);
  const glass = settled && isPresent && canBlur;

  // Stops accepting the mouse as soon as it begins to close.
  useLayoutEffect(() => {
    if (!isPresent || !element.current) return;
    return trackRegion(element.current, { radius: RADIUS, blur: glass });
  }, [isPresent, glass]);

  // A button that is gone after it was used leaves the keyboard with nobody.
  // Its keys are still meant for this panel.
  useEffect(() => {
    if (!isPresent) return;
    const passOn = (event: globalThis.KeyboardEvent) => {
      if (event.target !== document.body || event.defaultPrevented) return;
      if (!element.current?.dispatchEvent(new globalThis.KeyboardEvent("keydown", event))) event.preventDefault();
    };
    window.addEventListener("keydown", passOn);
    return () => window.removeEventListener("keydown", passOn);
  }, [isPresent]);

  return (
    <motion.section
      ref={element}
      role="dialog"
      aria-label={label}
      data-launcher
      data-glass={glass || undefined}
      className="menu panel fixed z-20 flex flex-col overflow-hidden"
      style={{
        ...PLACES[alignment](width),
        width,
        maxWidth: "calc(100% - 24px)",
        height,
        maxHeight: "calc(100% - var(--dock-top) - 24px)",
        bottom: "calc(var(--dock-top) + 12px)",
        borderRadius: RADIUS,
        originY: 1,
      }}
      initial={{ opacity: 0, scale: 0.96, y: 18 }}
      animate={{ opacity: 1, scale: 1, y: 0 }}
      exit={{ opacity: 0, scale: 0.98, y: 10, transition: fade }}
      onAnimationComplete={() => {
        refreshRegions();
        setSettled(true);
      }}
      onKeyDown={onKeyDown}
    >
      {children}
    </motion.section>
  );
}

interface SearchBoxProps extends InputHTMLAttributes<HTMLInputElement> {
  label: string;
  list: string;
  /** The id of the selected entry. */
  active: string | undefined;
  /** Beside the text. */
  children?: ReactNode;
}

export function SearchBox({ label, list, active, children, ...input }: SearchBoxProps) {
  return (
    <div className="border-line flex h-14 shrink-0 items-center gap-3 border-b pr-3 pl-5">
      <Search size={18} strokeWidth={1.75} className="text-ink-muted shrink-0" />
      <input
        autoFocus
        type="text"
        role="combobox"
        aria-label={label}
        aria-expanded
        aria-controls={list}
        aria-activedescendant={active}
        autoComplete="off"
        spellCheck={false}
        placeholder={label}
        className="placeholder:text-ink-muted h-full min-w-0 flex-1 bg-transparent text-[15px] outline-none"
        {...input}
      />
      {children}
    </div>
  );
}
