import {
  AppWindow,
  LayoutGrid,
  type LucideIcon,
  Palette,
  SlidersHorizontal,
  Sparkles,
  Wrench,
} from "lucide-react";
import { motion } from "motion/react";
import { type ComponentType, useEffect, useState } from "react";
import { settings } from "../../services/settings";
import { useSettingsStore } from "../../stores/settingsStore";
import { Advanced, Animations, Appearance, Applications, General, Widgets } from "./pages";

const PAGES: { name: string; icon: LucideIcon; Page: ComponentType }[] = [
  { name: "General", icon: SlidersHorizontal, Page: General },
  { name: "Appearance", icon: Palette, Page: Appearance },
  { name: "Animations", icon: Sparkles, Page: Animations },
  { name: "Widgets", icon: LayoutGrid, Page: Widgets },
  { name: "Applications", icon: AppWindow, Page: Applications },
  { name: "Advanced", icon: Wrench, Page: Advanced },
];

export function Settings() {
  const [selected, setSelected] = useState(0);
  const problem = useSettingsStore((state) => state.problem);
  const { name, Page } = PAGES[selected]!;

  // The window is hidden until now, so it never shows up empty.
  useEffect(() => {
    settings.ready().catch((error: unknown) => console.error("Could not show the settings", error));
  }, []);

  return (
    <div className="bg-page flex h-full text-[13px]">
      <nav
        role="tablist"
        aria-label="Settings"
        aria-orientation="vertical"
        className="flex w-52 shrink-0 flex-col gap-0.5 p-3"
        onKeyDown={(event) => {
          const by = { ArrowDown: 1, ArrowUp: -1 }[event.key];
          if (!by) return;
          event.preventDefault();
          const next = (selected + by + PAGES.length) % PAGES.length;
          setSelected(next);
          (event.currentTarget.children[next] as HTMLElement).focus();
        }}
      >
        {PAGES.map(({ name, icon: Icon }, index) => (
          <button
            key={name}
            type="button"
            role="tab"
            id={`tab-${index}`}
            aria-selected={index === selected}
            aria-controls="page"
            tabIndex={index === selected ? 0 : -1}
            className={`relative flex h-9 items-center gap-3 rounded-lg px-3 text-left transition-colors duration-150 ${
              index === selected ? "bg-tint/8" : "text-ink-muted hover:text-ink hover:bg-tint/4"
            }`}
            onClick={() => setSelected(index)}
          >
            {index === selected && (
              <motion.span layoutId="selected" className="bg-accent absolute left-0 h-4 w-[3px] rounded-full" />
            )}
            <Icon size={16} strokeWidth={1.75} />
            {name}
          </button>
        ))}
      </nav>
      <main
        id="page"
        role="tabpanel"
        aria-labelledby={`tab-${selected}`}
        // Starts at the top of every page.
        key={selected}
        className="menu-scroll min-w-0 flex-1 overflow-y-auto pr-6 pb-4 pl-3"
      >
        <h1 className="pt-3 pb-4 pl-1 text-[20px] font-semibold">{name}</h1>
        <Page />
      </main>
      {problem && (
        <p
          role="alert"
          className="menu text-warning fixed right-6 bottom-4 left-55 truncate px-4 py-2.5 text-center"
        >
          {problem}
        </p>
      )}
    </div>
  );
}
