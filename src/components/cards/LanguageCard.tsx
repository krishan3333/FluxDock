import { Check } from "lucide-react";
import { dock } from "../../services/dock";
import { useDockStore } from "../../stores/dockStore";
import { chooseLanguage, useGaugeStore } from "../../stores/gaugeStore";
import { currentLayout } from "../../utils/gauges";

/** Every layout the user installed, to type with from now on. */
export function LanguageCard() {
  const language = useGaugeStore((state) => state.language);
  const closeMenu = useDockStore((state) => state.closeMenu);
  const chosen = currentLayout(language);
  return (
    <>
      <h2 className="mb-1.5 text-[13px] font-semibold">Keyboard language</h2>
      <div
        role="radiogroup"
        aria-label="Keyboard language"
        className="menu-scroll -mx-2 max-h-[min(320px,calc(100vh_-_var(--dock-top)_-_140px))] overflow-y-auto px-2"
      >
        {language.layouts.map((layout) => (
          <button
            key={layout.id}
            type="button"
            role="radio"
            aria-checked={layout === chosen}
            className={`-mx-2 flex h-9 w-[calc(100%+16px)] items-center gap-2.5 rounded-lg px-2 text-left transition-colors duration-100 hover:bg-tint/8 ${
              layout === chosen ? "" : "text-ink-muted hover:text-ink"
            }`}
            onClick={() => {
              closeMenu();
              chooseLanguage(layout.id);
            }}
          >
            <span className="w-9 shrink-0 text-[12px] font-semibold tracking-wide">{layout.code}</span>
            <span className="min-w-0 flex-1 truncate">{layout.name}</span>
            {layout === chosen && <Check size={15} className="text-accent shrink-0" />}
          </button>
        ))}
      </div>
      <div className="border-line mt-2 -mb-1.5 border-t pt-1.5">
        <button
          type="button"
          className="text-ink-muted hover:text-ink -mx-2 h-8 rounded-lg px-2 transition-colors duration-100 hover:bg-tint/8"
          onClick={() => {
            closeMenu();
            dock.openPage("language").catch((error: unknown) => console.error("Could not open the settings", error));
          }}
        >
          Language settings
        </button>
      </div>
    </>
  );
}
