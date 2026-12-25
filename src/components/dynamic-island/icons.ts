import {
  BatteryCharging,
  BatteryFull,
  BatteryLow,
  BatteryMedium,
  type LucideIcon,
  Volume,
  Volume1,
  Volume2,
  VolumeX,
} from "lucide-react";
import type { Battery, Volume as VolumeState } from "../../types/ipc";

export function volumeIcon({ level, muted }: VolumeState): LucideIcon {
  if (muted) return VolumeX;
  if (level === 0) return Volume;
  return level < 50 ? Volume1 : Volume2;
}

export function batteryIcon({ percent, pluggedIn }: Battery): LucideIcon {
  if (pluggedIn) return BatteryCharging;
  if (percent <= 20) return BatteryLow;
  return percent < 80 ? BatteryMedium : BatteryFull;
}
