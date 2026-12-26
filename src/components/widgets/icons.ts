import {
  EthernetPort,
  Globe,
  GlobeOff,
  type LucideIcon,
  Signal,
  Wifi,
  WifiHigh,
  WifiLow,
  WifiZero,
} from "lucide-react";
import type { Network } from "../../types/ipc";

export function wifiIcon(bars: number): LucideIcon {
  return bars >= 4 ? Wifi : bars === 3 ? WifiHigh : bars >= 1 ? WifiLow : WifiZero;
}

export function networkIcon(network: Network | null): LucideIcon {
  if (!network?.internet) return GlobeOff;
  if (network.kind === "ethernet") return EthernetPort;
  if (network.kind === "cellular") return Signal;
  if (network.kind === "other") return Globe;
  return wifiIcon(network.signal ?? 5);
}
