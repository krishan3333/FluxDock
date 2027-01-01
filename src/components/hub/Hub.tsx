import { CircleAlert, Settings2 } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { type KeyboardEvent, Suspense, useRef } from "react";
import { useMotionTokens } from "../../hooks/useShape";
import { dock } from "../../services/dock";
import { useDockStore } from "../../stores/dockStore";
import { closeLauncher, useLauncherStore } from "../../stores/launcherStore";
import type { HubTab } from "../../types/ipc";
import { Guard } from "../common/Guard";
import { Panel } from "../launcher/Panel";
import { Empty, HubButton } from "./parts";
import { HUB_PAGES } from "./tabs";

const WIDTH = 860;
const HEIGHT = 592;

/** The large panel with everything that is not on the dock itself. */
export function Hub() {
  const hidden = useDockStore((state) => state.preferences.hiddenTabs);
  const chosen = useLauncherStore((state) => state.tab);
  const { fade } = useMotionTokens();
  const list = useRef<HTMLDivElement>(null);
  const shown = HUB_PAGES.filter(({ tab }) => !hidden.includes(tab));
  // One that is hidden can still be asked for by name.
  const page = HUB_PAGES.find(({ tab }) => tab === chosen) ?? shown[0] ?? HUB_PAGES[0]!;
  // The keyboard has to be able to get to the tabs from there, too.
  const reachable = shown.includes(page) ? page : shown[0];
  const open = (tab: HubTab) => useLauncherStore.setState({ tab });

  const step = (by: number) => {
    const index = shown.findIndex(({ tab }) => tab === page.tab);
    const next = shown[(index + by + shown.length) % shown.length];
    if (!next || !list.current) return;
    open(next.tab);
    // A page must not take the keyboard from someone passing by.
    list.current.dataset.stepping = "";
    list.current.querySelector<HTMLElement>(`[data-tab="${next.tab}"]`)?.focus();
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape") {
      event.stopPropagation();
      closeLauncher();
    } else if (event.key === "Tab" && event.ctrlKey) {
      event.preventDefault();
      step(event.shiftKey ? -1 : 1);
    }
  };

  const { Page } = page;
  return (
    <Panel label="Hub" width={WIDTH} height={HEIGHT} onKeyDown={onKeyDown}>
      <div className="flex min-h-0 flex-1">
        <nav className="border-line flex w-44 shrink-0 flex-col border-r p-3">
          <div
            ref={list}
            role="tablist"
            aria-label="Hub"
            aria-orientation="vertical"
            className="flex flex-1 flex-col gap-1"
            onPointerDown={(event) => void delete event.currentTarget.dataset.stepping}
            onKeyDown={(event) => {
              const by = { ArrowDown: 1, ArrowUp: -1 }[event.key];
              if (!by) return;
              event.preventDefault();
              step(by);
            }}
          >
            {shown.map(({ tab, name, icon: Icon }) => {
              const selected = tab === page.tab;
              return (
                <button
                  key={tab}
                  type="button"
                  role="tab"
                  data-tab={tab}
                  // The panel has just taken the keyboard, which has to be somewhere.
                  autoFocus={tab === reachable?.tab}
                  aria-selected={selected}
                  aria-controls="hub-page"
                  tabIndex={tab === reachable?.tab ? 0 : -1}
                  className={`relative flex h-10 items-center gap-3 rounded-xl px-3 text-left text-[13px] transition-colors duration-150 ${
                    selected ? "text-on-accent font-semibold" : "text-ink-muted hover:text-ink hover:bg-tint/6"
                  }`}
                  onClick={() => open(tab)}
                >
                  {selected && (
                    <motion.span
                      layoutId="hub-tab"
                      className="from-accent to-accent-2 absolute inset-0 rounded-xl bg-linear-to-br"
                    />
                  )}
                  <Icon size={17} strokeWidth={1.9} className="relative shrink-0" />
                  <span className="relative truncate">{name}</span>
                </button>
              );
            })}
          </div>
          <button
            type="button"
            className="text-ink-muted hover:text-ink flex h-10 items-center gap-3 rounded-xl px-3 text-left text-[13px] transition-colors duration-150 hover:bg-tint/6"
            onClick={() => {
              closeLauncher(false);
              dock.openSettings().catch((error: unknown) => console.error("Could not open the settings", error));
            }}
          >
            <Settings2 size={17} strokeWidth={1.9} className="shrink-0" />
            Settings
          </button>
        </nav>
        <AnimatePresence mode="wait" initial={false}>
          <motion.div
            key={page.tab}
            id="hub-page"
            role="tabpanel"
            aria-label={page.name}
            className="flex min-w-0 flex-1 flex-col"
            initial={{ opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, transition: { ...fade, duration: 0.08 } }}
          >
            <header className="shrink-0 px-5 pt-4 pb-3">
              <h2 className="text-[20px] leading-7 font-semibold">{page.name}</h2>
              <p className="text-ink-muted">{page.about}</p>
            </header>
            <div className="menu-scroll min-h-0 flex-1 overflow-y-auto px-5 pb-5">
              <Guard
                fallback={(retry) => (
                  <Empty icon={CircleAlert} title="This page could not be shown">
                    <p>Everything else goes on as before.</p>
                    <HubButton className="text-ink mt-4" onClick={retry}>
                      Try again
                    </HubButton>
                  </Empty>
                )}
              >
                <Suspense>
                  <Page />
                </Suspense>
              </Guard>
            </div>
          </motion.div>
        </AnimatePresence>
      </div>
    </Panel>
  );
}
