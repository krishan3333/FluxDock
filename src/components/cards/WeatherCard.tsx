import { Droplets, MapPin, Settings2, Wind } from "lucide-react";
import { useClock } from "../../hooks/useClock";
import { dock } from "../../services/dock";
import { useDockStore } from "../../stores/dockStore";
import { useSystemStore } from "../../stores/systemStore";
import { useWeatherStore } from "../../stores/weatherStore";
import type { Forecast, WeatherPlace } from "../../types/ipc";
import {
  ago,
  comingDays,
  comingHours,
  conditionName,
  dayName,
  degrees,
  hourName,
  isOld,
  isToday,
  usesFahrenheit,
  windSpeed,
} from "../../utils/weather";
import { IconButton } from "../common/IconButton";
import { weatherIcon } from "../widgets/icons";

/** As many as there is room for where the time is long, as in Korean. */
const HOURS = 6;

function openSettings() {
  useDockStore.getState().closeMenu();
  dock.openSettings().catch((error: unknown) => console.error("Could not open the settings", error));
}

export function WeatherCard() {
  const place = useDockStore((state) => state.preferences.weatherPlace);
  if (!place) return <NoPlace />;
  return <PlaceWeather place={place} />;
}

function NoPlace() {
  return (
    <>
      <div className="flex items-center gap-3">
        <span className="grid size-10 shrink-0 place-items-center rounded-full bg-tint/8">
          <MapPin size={20} strokeWidth={1.75} />
        </span>
        <div>
          <div className="text-[14px] font-semibold">Weather</div>
          <div className="text-ink-muted leading-4">Choose a place in the settings, under Widgets.</div>
        </div>
      </div>
      <button
        type="button"
        className="bg-accent text-on-accent mt-3 h-9 w-full rounded-lg font-semibold transition duration-150 hover:brightness-110 active:scale-[0.98]"
        onClick={openSettings}
      >
        Open settings
      </button>
    </>
  );
}

function PlaceWeather({ place }: { place: WeatherPlace }) {
  const view = useWeatherStore((state) => state.view);
  const offline = useSystemStore((state) => state.network === null);
  // Renewed every minute, so that the hours and the age stay right.
  const now = useClock().getTime();
  const forecast = view?.forecast ?? null;
  const problem = offline ? "Not connected to the internet" : view?.problem;
  const age = forecast ? ago(now - view!.updatedAt) : null;
  const worrying = problem != null || (forecast !== null && isOld(view!.updatedAt, now));
  return (
    <>
      <div className="flex items-start">
        <div className="min-w-0 flex-1">
          <div className="truncate text-[14px] font-semibold">{place.name}</div>
          {place.area && <div className="text-ink-muted truncate">{place.area}</div>}
        </div>
        <IconButton icon={Settings2} label="Weather settings" className="-mt-1.5 -mr-1.5 size-8" onClick={openSettings} />
      </div>
      {forecast && <ForecastDetails forecast={forecast} now={now} />}
      <div role="status" className={`mt-3 text-[11px] leading-4 ${worrying ? "text-warning" : "text-ink-muted"}`}>
        {problem
          ? `${problem}. ${age ? `This is from ${age}.` : "The weather appears here as soon as it can."}`
          : age
            ? `Updated ${age}`
            : "Asking for the weather…"}
      </div>
      <Credit />
    </>
  );
}

function ForecastDetails({ forecast, now }: { forecast: Forecast; now: number }) {
  const region = useSystemStore((state) => state.region);
  const unit = useDockStore((state) => state.preferences.temperatureUnit);
  const fahrenheit = usesFahrenheit(unit, region);
  const show = (celsius: number) => degrees(celsius, fahrenheit);
  const { utcOffset, feelsLike, humidity, wind } = forecast;
  const Icon = weatherIcon(forecast.code, forecast.day);
  const hours = comingHours(forecast, now, HOURS);
  const days = comingDays(forecast, now);
  return (
    <>
      <div className="mt-2 flex items-center gap-3">
        <Icon size={36} strokeWidth={1.5} className="text-accent shrink-0" />
        <span className="text-[30px] leading-9 font-semibold tabular-nums">{show(forecast.temperature)}</span>
        <div className="min-w-0 flex-1 text-right">
          <div className="truncate font-medium">{conditionName(forecast.code)}</div>
          {feelsLike !== null && <div className="text-ink-muted">Feels like {show(feelsLike)}</div>}
        </div>
      </div>
      <div className="text-ink-muted mt-2 flex gap-4">
        {humidity !== null && (
          <span className="flex items-center gap-1.5">
            <Droplets size={13} strokeWidth={1.75} />
            Humidity {Math.round(humidity)}%
          </span>
        )}
        {wind !== null && (
          <span className="flex items-center gap-1.5">
            <Wind size={13} strokeWidth={1.75} />
            Wind {windSpeed(wind, fahrenheit)}
          </span>
        )}
      </div>

      {hours.length > 0 && (
        <ul aria-label="Next hours" className="border-line mt-3 grid grid-cols-6 border-t pt-3 text-center">
          {hours.map((hour, index) => {
            const Icon = weatherIcon(hour.code, hour.day);
            return (
              <li key={hour.at} className="flex flex-col items-center gap-1.5">
                <span className="text-ink-muted text-[11px] whitespace-nowrap">
                  {index === 0 && hour.at * 1000 <= now ? "Now" : hourName(hour.at, forecast, region)}
                </span>
                <Icon size={17} strokeWidth={1.75} />
                <span className="sr-only">{conditionName(hour.code)}</span>
                <span className="tabular-nums">{show(hour.temperature)}</span>
                <Rain chance={hour.rain} />
              </li>
            );
          })}
        </ul>
      )}

      {days.length > 0 && (
        <ul aria-label="Coming days" className="border-line mt-3 border-t pt-2">
          {days.map((day) => {
            const Icon = weatherIcon(day.code, true);
            return (
              <li key={day.at} className="flex h-7 items-center gap-2">
                <span className="min-w-0 flex-1 truncate">
                  {isToday(day, now) ? "Today" : dayName(day.at, utcOffset, region)}
                </span>
                <Rain chance={day.rain} />
                <Icon size={16} strokeWidth={1.75} className="mx-2 shrink-0" />
                <span className="sr-only">{conditionName(day.code)}</span>
                <span className="w-9 text-right font-medium tabular-nums">
                  <span className="sr-only">High </span>
                  {show(day.high)}
                </span>
                <span className="text-ink-muted w-9 text-right tabular-nums">
                  <span className="sr-only">Low </span>
                  {show(day.low)}
                </span>
              </li>
            );
          })}
        </ul>
      )}
    </>
  );
}

/** Nothing for chances too small to matter, which keeps the lists calm. */
function Rain({ chance }: { chance: number | null }) {
  return (
    <span className="text-accent h-4 text-[11px] leading-4 tabular-nums">
      {chance !== null && chance >= 10 && (
        <>
          <span className="sr-only">Chance of rain or snow </span>
          {Math.round(chance)}%
        </>
      )}
    </span>
  );
}

/** The licence of the data asks for both of these next to it. */
function Credit() {
  const links = [
    ["Weather data by Open-Meteo.com", "open-meteo.com"],
    ["CC BY 4.0", "creativecommons.org/licenses/by/4.0/"],
  ] as const;
  return (
    <div className="border-line mt-3 -mb-1.5 flex justify-between border-t pt-1.5">
      {links.map(([name, address]) => (
        <button
          key={address}
          type="button"
          role="link"
          className="text-ink-muted hover:text-ink -mx-2 h-8 rounded-lg px-2 transition-colors duration-100 hover:bg-tint/8"
          onClick={() => {
            useDockStore.getState().closeMenu();
            dock.openPlace("site", address).catch((error: unknown) => console.error("Could not open", address, error));
          }}
        >
          {name}
        </button>
      ))}
    </div>
  );
}
