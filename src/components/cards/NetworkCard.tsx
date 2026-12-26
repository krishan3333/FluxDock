import { Bluetooth, Lock, Wifi } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { system } from "../../services/system";
import { useSystemStore } from "../../stores/systemStore";
import type { Radios, WifiNetwork } from "../../types/ipc";
import { networkIcon, wifiIcon } from "../widgets/icons";
import { CardLinks, openPage, Toggle } from "./Card";

const INTERVAL = 3_000;
/** Looking for new networks takes the radio some effort. */
const SCAN_EVERY = 5;
const CONNECT_PATIENCE = 15_000;

/** What Windows reports about nearby networks and the radios while the card is open. */
function useNearby() {
  const [radios, setRadios] = useState<Radios | null>(null);
  /** `undefined` until known, `null` when Windows keeps them to itself. */
  const [networks, setNetworks] = useState<WifiNetwork[] | null>();

  const look = useCallback(async (scan: boolean) => {
    const [radios, networks] = await Promise.allSettled([system.radios(), system.wifiNetworks(scan)]);
    if (radios.status === "fulfilled") setRadios(radios.value);
    // Without a Wi-Fi service there is nothing to list.
    setNetworks(networks.status === "fulfilled" ? networks.value : []);
  }, []);

  useEffect(() => {
    let timer: ReturnType<typeof setTimeout>;
    let stopped = false;
    const next = async (count: number) => {
      await look(count % SCAN_EVERY === 0);
      if (!stopped) timer = setTimeout(next, INTERVAL, count + 1);
    };
    void next(0);
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [look]);

  return { radios, networks, look };
}

export function NetworkCard() {
  const current = useSystemStore((state) => state.network);
  const { radios, networks, look } = useNearby();
  const [switching, setSwitching] = useState<keyof Radios | null>(null);
  const [joining, setJoining] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const joined = networks?.some(({ name, connected }) => connected && name === joining) ?? false;

  useEffect(() => {
    if (!joining) return;
    if (joined) return setJoining(null);
    const timer = setTimeout(() => {
      setJoining(null);
      setProblem(`Could not connect to ${joining}`);
    }, CONNECT_PATIENCE);
    return () => clearTimeout(timer);
  }, [joining, joined]);

  const toggle = async (name: keyof Radios, on: boolean) => {
    setSwitching(name);
    setProblem(null);
    try {
      await system.switchRadio(name, on);
      await look(on);
    } catch (error) {
      setProblem(String(error));
    }
    setSwitching(null);
  };

  const join = (network: WifiNetwork) => {
    if (network.connected) return;
    // Windows asks for passwords itself.
    if (!network.known) return openPage("wifi");
    setProblem(null);
    setJoining(network.name);
    system.connectWifi(network.name).catch((error: unknown) => {
      setJoining(null);
      setProblem(String(error));
    });
  };

  const Icon = networkIcon(current ?? null);
  return (
    <>
      <div className="flex items-center gap-3">
        <span className="grid size-10 shrink-0 place-items-center rounded-full bg-tint/8">
          <Icon size={20} strokeWidth={1.75} />
        </span>
        <div className="min-w-0">
          <div className="truncate text-[14px] font-semibold">{current?.name || "Not connected"}</div>
          <div className="text-ink-muted">
            {current ? (current.internet ? "Connected to the internet" : "No internet") : "No network"}
          </div>
        </div>
      </div>

      {(radios?.wifi != null || radios?.bluetooth != null) && (
        <div className="mt-3 flex gap-2">
          {radios.wifi !== null && (
            <Toggle
              icon={Wifi}
              name="Wi-Fi"
              on={radios.wifi}
              busy={switching !== null}
              onChange={(on) => void toggle("wifi", on)}
            />
          )}
          {radios.bluetooth !== null && (
            <Toggle
              icon={Bluetooth}
              name="Bluetooth"
              on={radios.bluetooth}
              busy={switching !== null}
              onChange={(on) => void toggle("bluetooth", on)}
            />
          )}
        </div>
      )}

      {problem && (
        <div role="alert" className="text-warning mt-2">
          {problem}
        </div>
      )}

      {networks === null && (
        <button
          type="button"
          className="text-ink-muted hover:text-ink mt-3 w-full rounded-lg bg-tint/6 p-3 text-left leading-4"
          onClick={() => openPage("location")}
        >
          Windows hides nearby networks until desktop apps may use your location. Click to change that.
        </button>
      )}
      {networks != null && networks.length > 0 && radios?.wifi !== false && (
        <ul aria-label="Wi-Fi networks" className="menu-scroll -mx-2 mt-3 max-h-52 overflow-y-auto">
          {networks.map((network) => {
            const Bars = wifiIcon(network.bars);
            return (
              <li key={network.name}>
                <button
                  type="button"
                  disabled={joining !== null}
                  className="flex h-10 w-full items-center gap-3 rounded-lg px-2 text-left transition-colors duration-100 enabled:hover:bg-tint/8"
                  onClick={() => join(network)}
                >
                  <Bars size={16} strokeWidth={1.75} className="shrink-0" />
                  <span className="min-w-0 flex-1 truncate">{network.name}</span>
                  {network.secure && <Lock size={12} aria-label="Secured" className="text-ink-muted shrink-0" />}
                  <span className={`shrink-0 text-[11px] ${network.connected ? "text-accent" : "text-ink-muted"}`}>
                    {network.connected
                      ? "Connected"
                      : joining === network.name
                        ? "Connecting…"
                        : network.known
                          ? "Saved"
                          : ""}
                  </span>
                </button>
              </li>
            );
          })}
        </ul>
      )}
      <CardLinks
        links={[
          ["quickSettings", "Quick settings"],
          ["network", "Network settings"],
        ]}
      />
    </>
  );
}
