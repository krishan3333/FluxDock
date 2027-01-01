import { useEffect, useState } from "react";
import { system } from "../../services/system";
import type { CardKind, Menu } from "../../stores/dockStore";
import { useSystemStore } from "../../stores/systemStore";
import type { BatteryDetails } from "../../types/ipc";
import { formatDuration } from "../../utils/calendar";
import { batteryIcon } from "../dynamic-island/icons";
import { gigabytes } from "../widgets/PerformanceCapsule";
import { Sparkline } from "../widgets/Sparkline";
import { BrightnessRow } from "./BrightnessRow";
import { Bar, Card, CardLinks } from "./Card";
import { ClockCard } from "./ClockCard";
import { NetworkCard } from "./NetworkCard";
import { ShelfCard } from "./ShelfCard";
import { TrayCard } from "./TrayCard";
import { VolumeCard } from "./VolumeCard";
import { LanguageCard } from "./LanguageCard";
import { WeatherCard } from "./WeatherCard";

const CARDS: Record<CardKind, { label: string; width?: number; Content: () => React.ReactNode }> = {
  performance: { label: "Processor and memory", Content: PerformanceCard },
  network: { label: "Network", Content: NetworkCard },
  volume: { label: "Volume", Content: VolumeCard },
  battery: { label: "Battery", Content: BatteryCard },
  clock: { label: "Calendar and to-dos", width: 604, Content: ClockCard },
  weather: { label: "Weather", Content: WeatherCard },
  tray: { label: "App tray", Content: TrayCard },
  shelf: { label: "File shelf", Content: ShelfCard },
  language: { label: "Keyboard language", Content: LanguageCard },
};

interface WidgetCardProps {
  menu: Extract<Menu, { kind: "card" }>;
  viewport: number;
}

export function WidgetCard({ menu, viewport }: WidgetCardProps) {
  const { label, width, Content } = CARDS[menu.card];
  return (
    <Card label={label} anchor={menu.anchor} viewport={viewport} width={width}>
      <Content />
    </Card>
  );
}

function PerformanceCard() {
  const metrics = useSystemStore((state) => state.metrics);
  const history = useSystemStore((state) => state.history);
  return (
    <>
      <div className="flex items-baseline justify-between">
        <span className="text-[13px] font-semibold">Processor</span>
        <span className="text-[20px] font-semibold tabular-nums">{metrics ? `${metrics.cpu}%` : "–"}</span>
      </div>
      <div className="mt-1">
        <Sparkline values={history} width={288} height={64} />
      </div>
      <div className="text-ink-muted mt-0.5 text-[11px]">Last minute</div>
      <div className="mt-3 mb-1.5 flex items-baseline justify-between">
        <span className="text-[13px] font-semibold">Memory</span>
        <span className="text-ink-muted tabular-nums">
          {metrics ? `${gigabytes(metrics.memoryUsed)} of ${gigabytes(metrics.memoryTotal)} GB` : "–"}
        </span>
      </div>
      <Bar value={metrics?.memory ?? 0} warning={(metrics?.memory ?? 0) >= 90} />
      <CardLinks links={[["taskManager", "Open Task Manager"]]} />
    </>
  );
}

const BATTERY_INTERVAL = 5_000;

function BatteryCard() {
  const battery = useSystemStore((state) => state.battery);
  const [details, setDetails] = useState<BatteryDetails | null>(null);
  useEffect(() => {
    let current = true;
    const look = () =>
      system.battery().then(
        (details) => current && setDetails(details),
        (error: unknown) => console.warn("No battery answer", error),
      );
    void look();
    const timer = setInterval(look, BATTERY_INTERVAL);
    return () => {
      current = false;
      clearInterval(timer);
    };
  }, [battery]);

  if (!battery) return <div className="text-ink-muted">This computer has no battery</div>;
  const Icon = batteryIcon(battery);
  const low = !battery.pluggedIn && battery.percent <= 20;
  const status = battery.pluggedIn
    ? details?.charging
      ? "Charging"
      : "Plugged in, not charging"
    : details?.secondsLeft != null
      ? `About ${formatDuration(details.secondsLeft)} left`
      : "On battery";
  return (
    <>
      <div className="mb-3 flex items-center gap-3">
        <Icon size={28} strokeWidth={1.5} className={low ? "text-warning" : "text-accent"} />
        <span className="text-[26px] leading-8 font-semibold tabular-nums">{battery.percent}%</span>
        <span className="text-ink-muted ml-auto text-right">{status}</span>
      </div>
      <Bar value={battery.percent} warning={low} />
      <div className="text-ink-muted mt-3 flex justify-between">
        <span>Energy saver</span>
        <span>{details ? (details.saver ? "On" : "Off") : "–"}</span>
      </div>
      <BrightnessRow />
      <CardLinks
        links={[
          ["quickSettings", "Quick settings"],
          ["battery", "Battery settings"],
        ]}
      />
    </>
  );
}
