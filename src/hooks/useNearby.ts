import { useCallback, useEffect, useRef, useState } from "react";
import { openPage } from "../components/cards/Card";
import { system } from "../services/system";
import type { Radios, WifiNetwork } from "../types/ipc";
import { usePoll } from "./usePoll";

const INTERVAL = 3_000;
/** Looking for new networks takes the radio some effort. */
const SCAN_EVERY = 5;
const CONNECT_PATIENCE = 15_000;

/** What Windows reports about nearby networks and the radios while this is on screen. */
export function useNearby() {
  const [radios, setRadios] = useState<Radios | null>(null);
  /** `undefined` until known, `null` when Windows keeps them to itself. */
  const [networks, setNetworks] = useState<WifiNetwork[] | null>();
  const count = useRef(0);

  const look = useCallback(async (scan: boolean) => {
    const [radios, networks] = await Promise.allSettled([system.radios(), system.wifiNetworks(scan)]);
    if (radios.status === "fulfilled") setRadios(radios.value);
    // Without a Wi-Fi service there is nothing to list.
    setNetworks(networks.status === "fulfilled" ? networks.value : []);
  }, []);
  usePoll(() => look(count.current++ % SCAN_EVERY === 0), INTERVAL);

  return { radios, networks, look };
}

/** Joins a network, and notices when that does not work out. */
export function useJoin(networks: WifiNetwork[] | null | undefined, setProblem: (problem: string | null) => void) {
  const [joining, setJoining] = useState<string | null>(null);
  const joined = networks?.some(({ name, connected }) => connected && name === joining) ?? false;

  useEffect(() => {
    if (!joining) return;
    if (joined) return setJoining(null);
    const timer = setTimeout(() => {
      setJoining(null);
      setProblem(`Could not connect to ${joining}`);
    }, CONNECT_PATIENCE);
    return () => clearTimeout(timer);
  }, [joining, joined, setProblem]);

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
  return { joining, join };
}
