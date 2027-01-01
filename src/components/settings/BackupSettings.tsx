import { useState } from "react";
import { backup } from "../../services/backup";
import { attempt } from "../../stores/settingsStore";
import type { ChosenBackup } from "../../types/ipc";
import { Button, Card, Row } from "./controls";

export function BackupSettings() {
  const [saved, setSaved] = useState<string | null>(null);
  const [chosen, setChosen] = useState<ChosenBackup | null>(null);
  /** One dialog of Windows at a time. */
  const [busy, setBusy] = useState(false);

  const run = (action: () => Promise<void>) => {
    if (busy) return;
    setBusy(true);
    void attempt(action()).finally(() => setBusy(false));
  };

  return (
    <Card title="Backup">
      <Row
        title="Export"
        hint={
          <span role="status">
            {saved
              ? `Saved as ${saved}`
              : "Your settings, pinned applications, to-dos and notes in one file. It is not encrypted, so anyone who has it can read it"}
          </span>
        }
      >
        <Button
          onClick={() =>
            run(async () => {
              setSaved(null);
              setSaved(await backup.export());
            })
          }
        >
          Export…
        </Button>
      </Row>
      {chosen ? (
        <Row
          title={`Restore ${chosen.file}?`}
          hint={
            <>
              Replaces: {chosen.parts.join(", ").toLowerCase()}. FluxDock restarts, and what you have now is kept in
              %LocalAppData%\app.fluxdock.desktop\before-restore.
            </>
          }
        >
          <div className="flex gap-2">
            <Button onClick={() => setChosen(null)}>Cancel</Button>
            <Button primary onClick={() => run(backup.restore)}>
              Restore
            </Button>
          </div>
        </Row>
      ) : (
        <Row title="Restore" hint="Only use a file you exported yourself. Clipboard history and screen time are never in it">
          <Button
            onClick={() =>
              run(async () => {
                setChosen(await backup.choose());
              })
            }
          >
            Restore…
          </Button>
        </Row>
      )}
    </Card>
  );
}
