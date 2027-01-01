import { Lock, MapPin, WifiOff } from "lucide-react";
import { useState } from "react";
import { useJoin, useNearby } from "../../../hooks/useNearby";
import { controls } from "../../../services/controls";
import type { WifiNetwork } from "../../../types/ipc";
import { openPage } from "../../cards/Card";
import { Switch } from "../../settings/controls";
import { wifiIcon } from "../../widgets/icons";
import { Empty, HubButton, ListRow, Problem, Tile } from "../parts";
import { SubPage, type SubPageProps } from "./SubPage";

function describe({ connected, known, secure }: WifiNetwork, joining: boolean): string {
  if (connected) return "Connected";
  if (joining) return "Connecting…";
  if (known) return "Saved";
  return secure ? "Needs a password" : "Open to everyone";
}

export function WifiPage({ onBack }: SubPageProps) {
  const { radios, networks, look } = useNearby();
  const [problem, setProblem] = useState<string | null>(null);
  const [wanted, setWanted] = useState<boolean | null>(null);
  const [leaving, setLeaving] = useState(false);
  const { joining, join } = useJoin(networks, setProblem);
  const on = wanted ?? radios?.wifi ?? null;

  const attempt = async (action: Promise<void>, scan: boolean) => {
    setProblem(null);
    try {
      await action;
    } catch (error) {
      setProblem(String(error));
    }
    await look(scan);
  };
  const toggle = async (on: boolean) => {
    if (wanted !== null) return;
    setWanted(on);
    await attempt(controls.setSwitch("wifi", on), on);
    setWanted(null);
  };
  const leave = async () => {
    setLeaving(true);
    await attempt(controls.leaveWifi(), false);
    setLeaving(false);
  };

  return (
    <SubPage
      title="Wi-Fi"
      aside={on !== null && <Switch label="Wi-Fi" checked={on} onChange={(on) => void toggle(on)} />}
      link={["network", "Network settings"]}
      onBack={onBack}
    >
      {problem && <Problem>{problem}</Problem>}
      {on === false ? (
        <Empty icon={WifiOff} title="Wi-Fi is off">
          Turn it on to see the networks around you.
        </Empty>
      ) : networks === null ? (
        <Empty icon={MapPin} title="Windows hides nearby networks">
          <p className="mb-3">They show where you are, so desktop apps need to be allowed to use your location first.</p>
          <HubButton primary onClick={() => openPage("location")}>
            Open location settings
          </HubButton>
        </Empty>
      ) : networks?.length ? (
        <Tile className="p-1.5">
          <ul aria-label="Wi-Fi networks">
            {networks.map((network) => {
              const Bars = wifiIcon(network.bars);
              return (
                <li key={network.name}>
                  <ListRow
                    image={
                      <span
                        className={`grid size-8 shrink-0 place-items-center rounded-full ${network.connected ? "bg-accent text-on-accent" : "bg-tint/8"}`}
                      >
                        <Bars size={16} strokeWidth={1.9} />
                      </span>
                    }
                    title={network.name}
                    detail={describe(network, joining === network.name)}
                    onClick={network.connected || joining !== null ? undefined : () => join(network)}
                    aside={
                      network.connected ? (
                        <HubButton disabled={leaving} onClick={() => void leave()}>
                          Disconnect
                        </HubButton>
                      ) : (
                        network.secure && (
                          <Lock size={13} aria-label="Secured" className="text-ink-muted mr-2 shrink-0" />
                        )
                      )
                    }
                  />
                </li>
              );
            })}
          </ul>
        </Tile>
      ) : (
        networks && (
          <Empty icon={WifiOff} title="No networks nearby">
            New ones appear here by themselves.
          </Empty>
        )
      )}
    </SubPage>
  );
}
