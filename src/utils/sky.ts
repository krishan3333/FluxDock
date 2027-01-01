export interface SkyLook {
  /** From the top down to the horizon. */
  colors: [string, string, string];
  /** Hills, the far one first. */
  hills: [string, string, string];
  /** Sun or moon. */
  orb: string;
  /** Where it stands, in percent of the picture. */
  x: number;
  y: number;
  night: boolean;
}

const SUNRISE = 6;
const SUNSET = 20;

const LOOKS: { until: number; look: Pick<SkyLook, "colors" | "hills" | "orb"> }[] = [
  { until: 5, look: { colors: ["#0b1030", "#1b2357", "#3a3a7c"], hills: ["#262a5c", "#191d45", "#0f1230"], orb: "#e6e9ff" } },
  { until: 9, look: { colors: ["#2b3a7e", "#a8597f", "#f3a67c"], hills: ["#7c4a78", "#4d3566", "#2b2249"], orb: "#ffe3b8" } },
  { until: 16, look: { colors: ["#1b5fa8", "#3c8fc9", "#9fd3e6"], hills: ["#3b86a8", "#27698f", "#174a6c"], orb: "#fff4cf" } },
  { until: 19, look: { colors: ["#27407f", "#a9608a", "#f6b07a"], hills: ["#80507f", "#54396d", "#2f254f"], orb: "#ffe0ad" } },
  { until: 21, look: { colors: ["#1d1c52", "#70407e", "#dd7f7c"], hills: ["#573869", "#392854", "#211a3b"], orb: "#ffd2ae" } },
  { until: 24, look: { colors: ["#0b1030", "#1e2460", "#45407f"], hills: ["#2b2c62", "#1b1e49", "#101333"], orb: "#e6e9ff" } },
];

/** What the sky looks like at this time of day. */
export function skyAt(date: Date): SkyLook {
  const hour = date.getHours() + date.getMinutes() / 60;
  const { look } = LOOKS.find(({ until }) => hour < until) ?? LOOKS[0]!;
  const night = hour < SUNRISE || hour >= SUNSET;
  // Both cross the sky from left to right, highest in the middle.
  const length = night ? 24 - SUNSET + SUNRISE : SUNSET - SUNRISE;
  const passed = (night ? (hour - SUNSET + 24) % 24 : hour - SUNRISE) / length;
  return { ...look, night, x: Math.round(34 + passed * 56), y: Math.round(66 - Math.sin(passed * Math.PI) * 42) };
}

export function greeting(date: Date): string {
  const hour = date.getHours();
  if (hour < 5) return "Good night";
  if (hour < 12) return "Good morning";
  return hour < 18 ? "Good afternoon" : "Good evening";
}
