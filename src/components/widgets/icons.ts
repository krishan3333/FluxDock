import {
  Cloud,
  CloudDrizzle,
  CloudFog,
  CloudLightning,
  CloudMoon,
  CloudRain,
  CloudRainWind,
  CloudSnow,
  CloudSun,
  EthernetPort,
  Globe,
  GlobeOff,
  type LucideIcon,
  Moon,
  Signal,
  Sun,
  Thermometer,
  Wifi,
  WifiHigh,
  WifiLow,
  WifiZero,
} from "lucide-react";
import type { Network } from "../../types/ipc";
import { type Sky, skyOf } from "../../utils/weather";

const SKIES: Record<Sky, LucideIcon> = {
  clear: Sun,
  partly: CloudSun,
  cloudy: Cloud,
  fog: CloudFog,
  drizzle: CloudDrizzle,
  rain: CloudRain,
  downpour: CloudRainWind,
  snow: CloudSnow,
  thunder: CloudLightning,
  unknown: Thermometer,
};

/** `null` stands for not knowing yet. */
export function weatherIcon(code: number | null, day: boolean): LucideIcon {
  const sky = code === null ? "unknown" : skyOf(code);
  if (!day && sky === "clear") return Moon;
  if (!day && sky === "partly") return CloudMoon;
  return SKIES[sky];
}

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
