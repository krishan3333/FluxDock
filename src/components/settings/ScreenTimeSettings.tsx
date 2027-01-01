import { usePreferences } from "../../stores/settingsStore";
import type { ScreenTimeKeep } from "../../types/ipc";
import { Card, Row, Segmented, SwitchRow } from "./controls";

const KEEP: { value: ScreenTimeKeep; name: string }[] = [
  { value: "twoWeeks", name: "2 weeks" },
  { value: "threeMonths", name: "3 months" },
  { value: "oneYear", name: "1 year" },
  { value: "twoYears", name: "2 years" },
];

export function ScreenTimeSettings() {
  const [preferences, change] = usePreferences();
  return (
    <Card title="Screen time">
      <SwitchRow
        title="Count how long you use each application"
        hint="Keeps their names and the time, never titles or websites, encrypted on this computer only"
        checked={preferences.screenTime}
        onChange={(screenTime) => change({ screenTime })}
      />
      <Row title="Keep it for" hint="Older days are deleted when the next day begins">
        <Segmented
          label="Keep it for"
          value={preferences.screenTimeKeep}
          options={KEEP}
          onChange={(screenTimeKeep) => change({ screenTimeKeep })}
        />
      </Row>
    </Card>
  );
}
