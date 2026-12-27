import { Activity, BatteryMedium, Clock, CloudSun, type LucideIcon, MemoryStick, Volume1, Wifi } from "lucide-react";
import type { Widget } from "../types/ipc";

/** Every widget, in its usual order. */
export const WIDGETS: { widget: Widget; name: string; icon: LucideIcon }[] = [
  { widget: "cpu", name: "Processor", icon: Activity },
  { widget: "memory", name: "Memory", icon: MemoryStick },
  { widget: "network", name: "Network", icon: Wifi },
  { widget: "volume", name: "Volume", icon: Volume1 },
  { widget: "battery", name: "Battery", icon: BatteryMedium },
  { widget: "clock", name: "Date and time", icon: Clock },
  { widget: "weather", name: "Weather", icon: CloudSun },
];

export type PerformanceWidget = Extract<Widget, "cpu" | "memory">;
export type SystemWidget = Exclude<Widget, PerformanceWidget>;

export type WidgetGroup =
  | { kind: "performance"; widgets: PerformanceWidget[] }
  | { kind: "system"; widgets: SystemWidget[] };

const isPerformance = (widget: Widget): widget is PerformanceWidget =>
  widget === "cpu" || widget === "memory";

/** Neighbours of the same kind share a capsule, so any order can be shown. */
export function groupWidgets(widgets: readonly Widget[]): WidgetGroup[] {
  const groups: WidgetGroup[] = [];
  for (const widget of widgets) {
    const last = groups.at(-1);
    if (isPerformance(widget)) {
      if (last?.kind === "performance") last.widgets.push(widget);
      else groups.push({ kind: "performance", widgets: [widget] });
    } else if (last?.kind === "system") {
      last.widgets.push(widget);
    } else {
      groups.push({ kind: "system", widgets: [widget] });
    }
  }
  return groups;
}
