import { Globe } from "lucide-react";
import { useEffect } from "react";
import { useOnScreen } from "../../hooks/useAutoHide";
import { useClock } from "../../hooks/useClock";
import { system } from "../../services/system";
import { useIslandStore } from "../../stores/islandStore";
import { useSystemStore } from "../../stores/systemStore";
import { formatTime } from "../../utils/clock";
import type { SystemWidget } from "../../utils/widgets";
import { batteryIcon, volumeIcon } from "../dynamic-island/icons";
import { networkIcon } from "./icons";
import {
  LANGUAGE_WIDTH,
  MICROPHONE_WIDTH,
  SPEED_WIDTH,
  useLanguageItem,
  useMicrophoneItem,
  useSpeedItem,
} from "./useGaugeItems";
import { useWeatherItem, WEATHER_WIDTH } from "./useWeatherItem";
import { WidgetCapsule, type WidgetItem } from "./WidgetCapsule";

const SIGNAL_INTERVAL = 30_000;

const WIDTHS = {
  network: 36,
  speed: SPEED_WIDTH,
  volume: 54,
  microphone: MICROPHONE_WIDTH,
  battery: 62,
  language: LANGUAGE_WIDTH,
  clock: 84,
  weather: WEATHER_WIDTH,
} satisfies Record<SystemWidget, number>;

export function systemWidth(widgets: readonly SystemWidget[]): number {
  return widgets.length === 0 ? 0 : widgets.reduce((total, widget) => total + WIDTHS[widget], 16);
}

export function SystemCapsule({ widgets }: { widgets: SystemWidget[] }) {
  return (
    <WidgetCapsule
      label="System"
      items={[
        ...useNetworkItem(widgets.includes("network")),
        ...useSpeedItem(),
        ...useVolumeItem(),
        ...useMicrophoneItem(),
        ...useBatteryItem(),
        ...useLanguageItem(),
        ...useClockItem(),
        ...useWeatherItem(widgets.includes("weather")),
      ]
        .filter((item) => widgets.includes(item.key as SystemWidget))
        .sort((a, b) => widgets.indexOf(a.key as SystemWidget) - widgets.indexOf(b.key as SystemWidget))}
    />
  );
}

function useNetworkItem(shown: boolean): WidgetItem[] {
  const network = useSystemStore((state) => state.network);
  const visible = useOnScreen();
  const radio = network != null && network.signal !== null;

  // Windows does not say when the signal gets stronger or weaker.
  useEffect(() => {
    if (!shown || !radio || !visible) return;
    const timer = setInterval(() => {
      system.refreshNetwork().catch((error: unknown) => console.warn("No network answer", error));
    }, SIGNAL_INTERVAL);
    return () => clearInterval(timer);
  }, [shown, radio, visible]);

  const Icon = network === undefined ? Globe : networkIcon(network);
  const name = network?.name || "network";
  return [
    {
      key: "network",
      width: WIDTHS.network,
      card: "network",
      description: network
        ? `${network.internet ? "Connected to" : "No internet on"} ${name}`
        : network === null
          ? "Not connected"
          : "Network",
      content: (
        <Icon
          size={17}
          strokeWidth={1.75}
          className={network?.internet || network === undefined ? "" : "text-warning"}
        />
      ),
    },
  ];
}

function useVolumeItem(): WidgetItem[] {
  const volume = useIslandStore((state) => state.volume);
  if (!volume) return [];
  const Icon = volumeIcon(volume);
  return [
    {
      key: "volume",
      width: WIDTHS.volume,
      card: "volume",
      description: volume.muted ? "Sound is muted" : `Volume ${volume.level}%`,
      content: (
        <span className="flex items-center gap-1.5">
          <Icon size={16} strokeWidth={1.75} className="text-ink-muted" />
          <span className="tabular-nums">{volume.level}</span>
        </span>
      ),
    },
  ];
}

function useBatteryItem(): WidgetItem[] {
  const battery = useSystemStore((state) => state.battery);
  if (!battery) return [];
  const Icon = batteryIcon(battery);
  const low = !battery.pluggedIn && battery.percent <= 20;
  return [
    {
      key: "battery",
      width: WIDTHS.battery,
      card: "battery",
      description: `Battery ${battery.percent}%, ${battery.pluggedIn ? "plugged in" : "not plugged in"}`,
      content: (
        <span className="flex items-center gap-1.5">
          <Icon size={18} strokeWidth={1.75} className={low ? "text-warning" : "text-ink-muted"} />
          <span className="tabular-nums">{battery.percent}%</span>
        </span>
      ),
    },
  ];
}

function useClockItem(): WidgetItem[] {
  const now = useClock();
  const region = useSystemStore((state) => state.region);
  const format = (options: Intl.DateTimeFormatOptions) => now.toLocaleString(region?.locale, options);
  return [
    {
      key: "clock",
      width: WIDTHS.clock,
      card: "clock",
      description: format({ dateStyle: "full" }),
      content: (
        <span className="flex w-full flex-col items-center leading-[15px]">
          <span className="font-semibold tabular-nums">
            {formatTime(now, region)}
          </span>
          <span className="text-ink-muted w-full truncate text-center text-[11px]">
            {format({ weekday: "short", day: "numeric", month: "short" })}
          </span>
        </span>
      ),
    },
  ];
}
