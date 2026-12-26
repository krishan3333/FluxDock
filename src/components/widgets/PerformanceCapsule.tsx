import { useSystemStore } from "../../stores/systemStore";
import type { PerformanceWidget } from "../../utils/widgets";
import { Sparkline } from "./Sparkline";
import { WidgetCapsule } from "./WidgetCapsule";

const GRAPH = 54;
const READING = 66;

export function performanceWidth(widgets: readonly PerformanceWidget[]): number {
  return widgets.length === 0 ? 0 : READING + 12 + (widgets.includes("cpu") ? GRAPH : 0);
}

export const gigabytes = (bytes: number) => (bytes / 1024 ** 3).toFixed(1);

export function PerformanceCapsule({ widgets }: { widgets: PerformanceWidget[] }) {
  const metrics = useSystemStore((state) => state.metrics);
  const history = useSystemStore((state) => state.history);

  const readings = widgets.map((widget) =>
    widget === "cpu"
      ? {
          widget,
          label: "CPU",
          value: metrics?.cpu,
          text: metrics ? `CPU ${metrics.cpu}%` : "CPU",
        }
      : {
          widget,
          label: "RAM",
          value: metrics?.memory,
          text: metrics
            ? `Memory ${gigabytes(metrics.memoryUsed)} of ${gigabytes(metrics.memoryTotal)} GB`
            : "Memory",
        },
  );

  return (
    <WidgetCapsule
      label="Performance"
      items={[
        {
          key: "performance",
          width: performanceWidth(widgets) - 16,
          description: readings.map(({ text }) => text).join("  ·  "),
          card: "performance",
          content: (
            <span className="flex items-center gap-2.5">
              {widgets.includes("cpu") && <Sparkline values={history} />}
              <span className="flex w-14 flex-col gap-px text-[11px] leading-[15px]">
                {readings.map(({ widget, label, value }) => (
                  <span key={widget} className="flex justify-between tabular-nums">
                    <span className="text-ink-muted">{label}</span>
                    <span>{value === undefined ? "–" : `${value}%`}</span>
                  </span>
                ))}
              </span>
            </span>
          ),
        },
      ]}
    />
  );
}
