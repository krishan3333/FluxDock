import { Cast } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { controls } from "../../../services/controls";
import { on } from "../../../services/dock";
import type { Projecting, Projection } from "../../../types/ipc";
import { openPage } from "../../cards/Card";
import { HubButton, Problem, Section, Tile } from "../parts";
import { SubPage, type SubPageProps } from "./SubPage";

/** What the two screens show: nothing, the same, or something else. */
const WAYS: readonly { way: Projection; name: string; detail: string; shows: [number, number] }[] = [
  { way: "first", name: "First only", detail: "The second stays dark", shows: [1, 0] },
  { way: "duplicate", name: "Duplicate", detail: "The same on both", shows: [1, 1] },
  { way: "extend", name: "Extend", detail: "More room for windows", shows: [1, 2] },
  { way: "second", name: "Second only", detail: "The first stays dark", shows: [0, 1] },
];

/** How the screens are used, and showing this one somewhere else. */
export function ScreensPage({ onBack }: SubPageProps) {
  const [state, setState] = useState<Projecting | null>(null);
  const [wanted, setWanted] = useState<Projection | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const alone = state !== null && state.screens < 2;

  const look = useCallback(async () => {
    try {
      setState(await controls.projecting());
    } catch (error) {
      console.warn("No answer about the screens", error);
    }
  }, []);
  useEffect(() => {
    void look();
    const listening = on("dock:displays", () => void look());
    return () => void listening.then((stop) => stop());
  }, [look]);

  const use = async (way: Projection) => {
    if (wanted || way === state?.current) return;
    setWanted(way);
    setProblem(null);
    try {
      await controls.setProjection(way);
    } catch (error) {
      setProblem(String(error));
    }
    await look();
    setWanted(null);
  };

  return (
    <SubPage title="Project" link={["display", "Display settings"]} onBack={onBack}>
      {problem && <Problem>{problem}</Problem>}
      <Section title={alone ? "Connect a second screen to use these" : "Use two screens"}>
        <div role="radiogroup" aria-label="How the screens are used" className="grid grid-cols-4 gap-2.5">
          {WAYS.map(({ way, name, detail, shows }) => {
            const chosen = !alone && way === (wanted ?? state?.current);
            return (
              <div key={way} className={`tile ${alone ? "opacity-45" : ""}`}>
                <button
                  type="button"
                  role="radio"
                  aria-checked={chosen}
                  disabled={state === null || alone}
                  className={`flex size-full flex-col items-center rounded-[16px] px-2 pt-5 pb-3.5 text-center transition duration-150 enabled:hover:bg-tint/5 enabled:active:scale-[0.98] ${
                    chosen ? "ring-accent bg-accent/12 ring-2 ring-inset" : ""
                  }`}
                  onClick={() => void use(way)}
                >
                  <span aria-hidden className="mb-4 flex items-end gap-1.5">
                    <Picture shows={shows[0]} className="h-8 w-12" />
                    <Picture shows={shows[1]} className="h-8 w-12" />
                  </span>
                  <span className="text-[13px] font-medium">{name}</span>
                  <span className="text-ink-muted text-[11px]">{detail}</span>
                </button>
              </div>
            );
          })}
        </div>
      </Section>
      <Section title="Wireless screens">
        <Tile className="flex items-center gap-3 p-3">
          <span className="grid size-10 shrink-0 place-items-center rounded-full bg-tint/10">
            <Cast size={18} strokeWidth={1.9} />
          </span>
          <div className="min-w-0 flex-1">
            <div className="text-[13px] font-medium">Cast this screen</div>
            <div className="text-ink-muted text-[11px]">Windows lists the televisions and screens nearby</div>
          </div>
          <HubButton primary onClick={() => openPage("cast")}>
            Choose a screen
          </HubButton>
        </Tile>
      </Section>
    </SubPage>
  );
}

function Picture({ shows, className }: { shows: number; className: string }) {
  const filled = ["border border-tint/25", "from-accent to-accent-2 bg-linear-to-br", "bg-accent/45"][shows];
  return <span className={`rounded-[5px] ${filled} ${className}`} />;
}
