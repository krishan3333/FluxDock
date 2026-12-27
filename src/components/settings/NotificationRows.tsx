import { useEffect, useState } from "react";
import { settings } from "../../services/settings";
import { attempt } from "../../stores/settingsStore";
import type { NotificationAccess, SystemPage } from "../../types/ipc";
import { Button, Row, SwitchRow } from "./controls";

interface Obstacle {
  title: string;
  hint: string;
  button: string;
  /** Without one, Windows asks the user itself. */
  page?: SystemPage;
}

/** What keeps notifications away, and where only the user can change that. */
const OBSTACLES: Record<Exclude<NotificationAccess, "allowed">, Obstacle> = {
  undecided: {
    title: "Windows needs your permission",
    hint: "It asks whether FluxDock may read your notifications",
    button: "Ask me",
  },
  denied: {
    title: "Windows does not allow it",
    hint: "Turn on notification access, also for desktop apps, in the Windows settings",
    button: "Open settings",
    page: "notificationAccess",
  },
  off: {
    title: "Notifications are turned off in Windows",
    hint: "Programs cannot send any until you turn them on in the Windows settings",
    button: "Open settings",
    page: "notificationSettings",
  },
};

interface NotificationRowsProps {
  checked: boolean;
  disabled: boolean;
  onChange: (checked: boolean) => void;
}

export function NotificationRows({ checked, disabled, onChange }: NotificationRowsProps) {
  const [access, setAccess] = useState<NotificationAccess>("allowed");
  const wanted = checked && !disabled;

  // The user may change it in Windows and come back.
  useEffect(() => {
    if (!wanted) return;
    const check = () => void attempt(settings.notificationAccess(false).then(setAccess));
    check();
    window.addEventListener("focus", check);
    return () => window.removeEventListener("focus", check);
  }, [wanted]);

  const obstacle = wanted && access !== "allowed" ? OBSTACLES[access] : null;
  return (
    <>
      <SwitchRow
        title="Windows notifications"
        hint="Reads who sent new ones and their first lines. Kept in memory only, and quiet during games, fullscreen apps and Do not disturb"
        checked={checked}
        disabled={disabled}
        onChange={onChange}
      />
      {obstacle && (
        <Row title={obstacle.title} hint={obstacle.hint}>
          <Button
            primary
            onClick={() =>
              void attempt(
                obstacle.page
                  ? settings.openPage(obstacle.page)
                  : settings.notificationAccess(true).then(setAccess),
              )
            }
          >
            {obstacle.button}
          </Button>
        </Row>
      )}
    </>
  );
}
