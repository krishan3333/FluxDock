import type { ClockFormat, DockPreferences, Forecast, ForecastDay, ForecastHour } from "../types/ipc";

const HOUR = 3600;
const DAY = 24 * HOUR;
const MINUTE_MS = 60_000;

/** The longest the native side ever waits before it asks again. */
const INTERVAL_MS = 30 * MINUTE_MS;
/** A little more than the time between two forecasts. */
const OLD_MS = 45 * MINUTE_MS;

/** Weather codes of the World Meteorological Organization, as Open-Meteo uses them. */
const CONDITIONS: Record<number, string> = {
  0: "Clear",
  1: "Mostly clear",
  2: "Partly cloudy",
  3: "Overcast",
  45: "Fog",
  48: "Freezing fog",
  51: "Light drizzle",
  53: "Drizzle",
  55: "Heavy drizzle",
  56: "Light freezing drizzle",
  57: "Freezing drizzle",
  61: "Light rain",
  63: "Rain",
  65: "Heavy rain",
  66: "Light freezing rain",
  67: "Freezing rain",
  71: "Light snow",
  73: "Snow",
  75: "Heavy snow",
  77: "Snow grains",
  80: "Light showers",
  81: "Showers",
  82: "Violent showers",
  85: "Snow showers",
  86: "Heavy snow showers",
  95: "Thunderstorm",
  96: "Thunderstorm with hail",
  97: "Heavy thunderstorm",
  99: "Thunderstorm with heavy hail",
};

export const conditionName = (code: number) => CONDITIONS[code] ?? "Unknown";

export type Sky =
  | "clear"
  | "partly"
  | "cloudy"
  | "fog"
  | "drizzle"
  | "rain"
  | "downpour"
  | "snow"
  | "thunder"
  | "unknown";

/** Which picture suits a code. */
export function skyOf(code: number): Sky {
  if (!(code in CONDITIONS)) return "unknown";
  if (code <= 1) return "clear";
  if (code === 2) return "partly";
  if (code === 3) return "cloudy";
  if (code <= 48) return "fog";
  if (code <= 57) return "drizzle";
  if (code === 65 || code === 67 || code === 82) return "downpour";
  if (code <= 67 || code === 80 || code === 81) return "rain";
  if (code <= 86) return "snow";
  return "thunder";
}

export function usesFahrenheit(
  unit: DockPreferences["temperatureUnit"] | undefined,
  region: ClockFormat | null,
): boolean {
  return unit === "fahrenheit" || (unit !== "celsius" && (region?.fahrenheit ?? false));
}

export function degrees(celsius: number, fahrenheit: boolean): string {
  const value = Math.round(fahrenheit ? celsius * 1.8 + 32 : celsius);
  return `${value < 0 ? "−" : ""}${Math.abs(value)}°`;
}

/** Miles go with Fahrenheit. */
export function windSpeed(kilometres: number, fahrenheit: boolean): string {
  return fahrenheit ? `${Math.round(kilometres / 1.609344)} mph` : `${Math.round(kilometres)} km/h`;
}

/** How long ago something happened, such as `2 hours ago`. */
export function ago(ms: number): string {
  const minutes = Math.floor(ms / MINUTE_MS);
  if (minutes < 1) return "just now";
  const [count, unit] =
    minutes < 60
      ? [minutes, "minute"]
      : minutes < 48 * 60
        ? [Math.floor(minutes / 60), "hour"]
        : [Math.floor(minutes / 1440), "day"];
  return `${count} ${unit}${count === 1 ? "" : "s"} ago`;
}

export const isOld = (updatedAt: number, now: number) => now - updatedAt > OLD_MS;

/** How long to wait before asking for a newer forecast. */
export function untilNext(nextAt: number, now: number): number {
  const wait = nextAt - now;
  // Further away than it can be means that the clock was put back.
  return wait > INTERVAL_MS ? 0 : Math.max(0, wait);
}

/** Leaves out what is over, which matters when the forecast is an old one. */
export const comingHours = (forecast: Forecast, now: number, count: number): ForecastHour[] =>
  forecast.hours.filter(({ at }) => at + HOUR > now / 1000).slice(0, count);

export const comingDays = (forecast: Forecast, now: number): ForecastDay[] =>
  forecast.days.filter(({ at }) => at + DAY > now / 1000);

export const isToday = ({ at }: ForecastDay, now: number) => at <= now / 1000 && at + DAY > now / 1000;

/** The clock at the place today, whatever the time is here. */
const there = (at: number, offset: number) => new Date((at + offset) * 1000);

export function hourName(
  at: number,
  { utcOffset, timeZone }: Pick<Forecast, "utcOffset" | "timeZone">,
  region: ClockFormat | null,
): string {
  const format: Intl.DateTimeFormatOptions = {
    hour: "numeric",
    ...(region?.hour24 ? { minute: "2-digit", hourCycle: "h23" } : { hour12: true }),
  };
  if (timeZone) {
    try {
      return new Date(at * 1000).toLocaleTimeString(region?.locale, { ...format, timeZone });
    } catch {
      // A zone newer than this browser; today's offset is nearly always right too.
    }
  }
  return there(at, utcOffset).toLocaleTimeString(region?.locale, { ...format, timeZone: "UTC" });
}

/** The service begins every day at midnight by today's clock, even after the clocks change. */
export const dayName = (at: number, offset: number, region: ClockFormat | null): string =>
  there(at, offset).toLocaleDateString(region?.locale, { timeZone: "UTC", weekday: "long" });
