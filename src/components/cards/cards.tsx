import { Mic, MicOff } from "lucide-react";
import { useEffect, useState } from "react";
import { system } from "../../services/system";
import type { CardKind, Menu } from "../../stores/dockStore";
import { useIslandStore } from "../../stores/islandStore";
import { useSystemStore } from "../../stores/systemStore";
import type { BatteryDetails } from "../../types/ipc";
import { formatDuration } from "../../utils/calendar";
import { IconButton } from "../common/IconButton";
import { Slider } from "../common/Slider";
import { batteryIcon, volumeIcon } from "../dynamic-island/icons";
import { gigabytes } from "../widgets/PerformanceCapsule";
import { Sparkline } from "../widgets/Sparkline";
import { Bar, Card, CardLinks } from "./Card";
import { ClockCard } from "./ClockCard";
import { NetworkCard } from "./NetworkCard";
import { TrayCard } from "./TrayCard";

const CARDS: Record<CardKind, { label: string; Content: () => React.ReactNode }> = {
  performance: { label: "Processor and memory", Content: PerformanceCard },
  network: { label: "Network", Content: NetworkCard },
  volume: { label: "Volume", Content: VolumeCard },
  battery: { label: "Battery", Content: BatteryCard },
  clock: { label: "Calendar", Content: ClockCard },
  tray: { label: "App tray", Content: TrayCard },
};

interface WidgetCardProps {
  menu: Extract<Menu, { kind: "card" }>;
  viewport: number;
}

export function WidgetCard({ menu, viewport }: WidgetCardProps) {
  const { label, Content } = CARDS[menu.card];
  return (
    <Card label={label} anchor={menu.anchor} viewport={viewport}>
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

function VolumeCard() {
  const volume = useIslandStore((state) => state.volume);
  const microphoneMuted = useIslandStore((state) => state.microphoneMuted);
  const setVolume = useIslandStore((state) => state.setVolume);
  const setMuted = useIslandStore((state) => state.setMuted);
  const Microphone = microphoneMuted ? MicOff : Mic;
  return (
    <>
      {volume ? (
        <div className="flex items-center gap-2">
          <IconButton
            icon={volumeIcon(volume)}
            label={volume.muted ? "Unmute" : "Mute"}
            onClick={() => setMuted(!volume.muted)}
          />
          <Slider label="Volume" value={volume.level} dimmed={volume.muted} onChange={setVolume} />
          <span className="w-9 text-right font-semibold tabular-nums">{volume.level}%</span>
        </div>
      ) : (
        <div className="text-ink-muted">No sound device</div>
      )}
      {microphoneMuted !== null && (
        <div className="text-ink-muted mt-2 flex items-center gap-2">
          <span className="grid size-8 place-items-center">
            <Microphone size={16} strokeWidth={1.75} />
          </span>
          {microphoneMuted ? "Microphone is muted" : "Microphone is on"}
        </div>
      )}
      <CardLinks
        links={[
          ["mixer", "Volume of each app"],
          ["sound", "Sound settings"],
        ]}
      />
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
      <CardLinks
        links={[
          ["quickSettings", "Quick settings"],
          ["battery", "Battery settings"],
        ]}
      />
    </>
  );
}
