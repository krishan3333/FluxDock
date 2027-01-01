import { AnimatePresence, motion } from "motion/react";
import { type ComponentType, useEffect, useRef, useState } from "react";
import { useMotionTokens } from "../../hooks/useShape";
import { AccessibilityPage } from "./controls/AccessibilityPage";
import { BluetoothPage } from "./controls/BluetoothPage";
import { Overview } from "./controls/Overview";
import { ScreensPage } from "./controls/ScreensPage";
import { SoundPage } from "./controls/SoundPage";
import type { SubPageName, SubPageProps } from "./controls/SubPage";
import { WifiPage } from "./controls/WifiPage";

const PAGES: Record<SubPageName, ComponentType<SubPageProps>> = {
  wifi: WifiPage,
  bluetooth: BluetoothPage,
  sound: SoundPage,
  accessibility: AccessibilityPage,
  screens: ScreensPage,
};

export default function ControlsPage() {
  const [page, setPage] = useState<SubPageName | null>(null);
  const element = useRef<HTMLDivElement>(null);
  /** What opened the page, which gets the keyboard back. */
  const opener = useRef<SubPageName | null>(null);
  const { spring, fade } = useMotionTokens();
  const Page = page && PAGES[page];

  const open = (next: SubPageName | null) => {
    if (next) opener.current = next;
    setPage(next);
  };

  // A button that is disabled while it works, or gone after it, leaves the
  // keyboard with nobody, and keys would reach neither the page nor the hub.
  useEffect(() => {
    if (!page) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.target !== document.body) return;
      event.stopPropagation(); // It would close the hub.
      setPage(null);
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [page]);

  // The old page is still there for a moment, so the new one asks for it itself.
  const settle = (current: SubPageName | null) => {
    if (current || !opener.current) return;
    element.current?.querySelector<HTMLElement>(`[data-opens="${opener.current}"]`)?.focus({ preventScroll: true });
    opener.current = null;
  };

  return (
    <div ref={element}>
      <AnimatePresence mode="wait" initial={false}>
        <motion.div
          key={page ?? "overview"}
          initial={{ opacity: 0, x: page ? 18 : -18 }}
          animate={{ opacity: 1, x: 0, transition: { ...spring, opacity: fade } }}
          exit={{ opacity: 0, transition: { ...fade, duration: 0.08 } }}
          onKeyDown={(event) => {
            if (event.key !== "Escape" || !page) return;
            event.stopPropagation(); // It would close the hub.
            open(null);
          }}
        >
          <Arrived onArrive={() => settle(page)} />
          {Page ? <Page onBack={() => open(null)} /> : <Overview onOpen={open} />}
        </motion.div>
      </AnimatePresence>
    </div>
  );
}

/** Tells once its page is there. */
function Arrived({ onArrive }: { onArrive: () => void }) {
  const arrive = useRef(onArrive);
  useEffect(() => arrive.current(), []);
  return null;
}
