import { AppVolume, Outputs, useMixer } from "../../cards/mixer";
import { Problem, Section, Tile } from "../parts";
import { SubPage, type SubPageProps } from "./SubPage";

/** Where sound goes, and how loud each program is. */
export function SoundPage({ onBack }: SubPageProps) {
  const { mixer, problem, setOutput, setLevel, setMuted } = useMixer();
  return (
    <SubPage title="Sound" link={["sound", "Sound settings"]} onBack={onBack}>
      {problem && <Problem>{problem}</Problem>}
      {mixer && (
        <div className="grid grid-cols-2 items-start gap-2.5">
          <Section title="Play sound on">
            <Tile className="p-1.5">
              <div role="radiogroup" aria-label="Play sound on">
                <Outputs outputs={mixer.outputs} className="h-10 w-full" onChange={setOutput} />
                {mixer.outputs.length === 0 && <p className="text-ink-muted px-2.5 py-3">No sound device</p>}
              </div>
            </Tile>
          </Section>
          <Section title="Volume of each app">
            <Tile className="px-3 py-1.5">
              {mixer.apps.map((app) => (
                <AppVolume
                  key={app.id}
                  app={app}
                  onLevel={(level) => setLevel(app, level)}
                  onMuted={(muted) => setMuted(app, muted)}
                />
              ))}
              {mixer.apps.length === 0 && <p className="text-ink-muted py-3">Apps appear here while they play sound</p>}
            </Tile>
          </Section>
        </div>
      )}
    </SubPage>
  );
}
