import { Bluetooth, Lock, Wifi } from "lucide-react";
import { useState } from "react";
import { useJoin, useNearby } from "../../hooks/useNearby";
import { system } from "../../services/system";
import { useSystemStore } from "../../stores/systemStore";
import type { Radios } from "../../types/ipc";
import { networkIcon, wifiIcon } from "../widgets/icons";
import { CardLinks, openPage, Toggle } from "./Card";

export function NetworkCard() {
  const current = useSystemStore((state) => state.network);
  const { radios, networks, look } = useNearby();
  const [switching, setSwitching] = useState<keyof Radios | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const { joining, join } = useJoin(networks, setProblem);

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
