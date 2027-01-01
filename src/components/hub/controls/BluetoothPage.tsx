import { Bluetooth, BluetoothOff, Headphones } from "lucide-react";
import { useCallback, useState } from "react";
import { usePoll } from "../../../hooks/usePoll";
import { controls } from "../../../services/controls";
import { system } from "../../../services/system";
import type { BluetoothDevice } from "../../../types/ipc";
import { describeDevice } from "../../../utils/controls";
import { openPage } from "../../cards/Card";
import { Switch } from "../../settings/controls";
import { Empty, HubButton, ListRow, Problem, Tile } from "../parts";
import { SubPage, type SubPageProps } from "./SubPage";

const INTERVAL = 3_000;

export function BluetoothPage({ onBack }: SubPageProps) {
  const [known, setKnown] = useState<boolean | null>(null);
  const [wanted, setWanted] = useState<boolean | null>(null);
  const [devices, setDevices] = useState<BluetoothDevice[] | null>(null);
  /** The address of the one that is asked to connect or leave. */
  const [busy, setBusy] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const on = wanted ?? known;

  const look = useCallback(async () => {
    const [radios, devices] = await Promise.allSettled([system.radios(), controls.bluetoothDevices()]);
    if (radios.status === "fulfilled") setKnown(radios.value.bluetooth);
    setDevices(devices.status === "fulfilled" ? devices.value : []);
  }, []);
  usePoll(look, INTERVAL);

  const attempt = async (action: Promise<void>) => {
    setProblem(null);
    try {
      await action;
    } catch (error) {
      setProblem(String(error));
    }
    await look();
  };
  const toggle = async (on: boolean) => {
    if (wanted !== null) return;
    setWanted(on);
    await attempt(controls.setSwitch("bluetooth", on));
    setWanted(null);
  };
  const connect = async ({ address, connected }: BluetoothDevice) => {
    setBusy(address);
    await attempt(controls.connectBluetooth(address, !connected));
    setBusy(null);
  };
  const add = (
    <HubButton primary onClick={() => openPage("bluetooth")}>
      Add a device
    </HubButton>
  );

  return (
    <SubPage
      title="Bluetooth"
      aside={on !== null && <Switch label="Bluetooth" checked={on} onChange={(on) => void toggle(on)} />}
      onBack={onBack}
    >
      {problem && <Problem>{problem}</Problem>}
      {on === false ? (
        <Empty icon={BluetoothOff} title="Bluetooth is off">
          Turn it on to use your headphones, mouse and other devices.
        </Empty>
      ) : devices?.length === 0 ? (
        <Empty icon={Bluetooth} title="No paired devices">
          <p className="mb-3">Pair one once in the Windows settings, and it is listed here from then on.</p>
          {add}
        </Empty>
      ) : (
        devices && (
          <>
            <Tile className="p-1.5">
              <ul aria-label="Paired devices">
                {devices.map((device) => {
                  const Icon = device.audio ? Headphones : Bluetooth;
                  const waiting = busy === device.address;
                  return (
                    <li key={device.address}>
                      <ListRow
                        image={
                          <span
                            className={`grid size-8 shrink-0 place-items-center rounded-full ${device.connected ? "bg-accent text-on-accent" : "bg-tint/8"}`}
                          >
                            <Icon size={16} strokeWidth={1.9} />
                          </span>
                        }
                        title={device.name}
                        detail={
                          waiting ? (device.connected ? "Disconnecting…" : "Connecting…") : describeDevice(device)
                        }
                        aside={
                          device.audio && (
                            <HubButton
                              aria-label={`${device.connected ? "Disconnect" : "Connect"} ${device.name}`}
                              disabled={busy !== null}
                              onClick={() => void connect(device)}
                            >
                              {device.connected ? "Disconnect" : "Connect"}
                            </HubButton>
                          )
                        }
                      />
                    </li>
                  );
                })}
              </ul>
            </Tile>
            <div className="mt-3 flex justify-end">{add}</div>
          </>
        )
      )}
    </SubPage>
  );
}
