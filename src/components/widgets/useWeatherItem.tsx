import { MapPin } from "lucide-react";
import { useEffect } from "react";
import { useOnScreen } from "../../hooks/useAutoHide";
import { weather } from "../../services/weather";
import { useDockStore } from "../../stores/dockStore";
import { useSystemStore } from "../../stores/systemStore";
import { useWeatherStore } from "../../stores/weatherStore";
import { ago, conditionName, degrees, isOld, untilNext, usesFahrenheit } from "../../utils/weather";
import { weatherIcon } from "./icons";
import type { WidgetItem } from "./WidgetCapsule";

export const WEATHER_WIDTH = 62;
/** Timers may be a moment early. */
const MARGIN = 100;
/** When the native side disagrees, as it does until the dock is first shown. */
const PATIENCE = 5_000;

/** Asks for the next forecast when it is due, while someone can see the widget. */
function useForecasts(shown: boolean) {
  const place = useDockStore((state) => state.preferences.weatherPlace);
  const view = useWeatherStore((state) => state.view);
  const offline = useSystemStore((state) => state.network === null);
  // A new object after sleeping, and when the clock was changed.
  const region = useSystemStore((state) => state.region);
  const visible = useOnScreen();

  useEffect(() => {
    if (!shown || !visible || offline || !place || !view) return;
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    const ask = async () => {
      try {
        const asked = await weather.refresh();
        if (!asked && !stopped) timer = setTimeout(ask, PATIENCE);
      } catch (error) {
        console.error("Could not ask for the weather", error);
      }
    };
    timer = setTimeout(ask, untilNext(view.nextAt, Date.now()) + MARGIN);
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [shown, visible, offline, place, view, region]);
}

export function useWeatherItem(shown: boolean): WidgetItem[] {
  useForecasts(shown);
  const place = useDockStore((state) => state.preferences.weatherPlace);
  const unit = useDockStore((state) => state.preferences.temperatureUnit);
  const region = useSystemStore((state) => state.region);
  const view = useWeatherStore((state) => state.view);
  const forecast = place ? view?.forecast : null;
  const now = Date.now();
  const old = forecast != null && isOld(view!.updatedAt, now);
  const temperature = forecast ? degrees(forecast.temperature, usesFahrenheit(unit, region)) : "–";
  const Icon = place ? weatherIcon(forecast?.code ?? null, forecast?.day ?? true) : MapPin;
  const description = !place
    ? "Weather: choose a place"
    : !forecast
      ? `${place.name}: no forecast yet`
      : `${place.name}: ${temperature}, ${conditionName(forecast.code).toLowerCase()}${
          old ? `, ${ago(now - view!.updatedAt)}` : ""
        }`;
  return [
    {
      key: "weather",
      width: WEATHER_WIDTH,
      card: "weather",
      description,
      content: (
        <span className={`flex items-center gap-1.5 ${old ? "opacity-55" : ""}`}>
          <Icon size={17} strokeWidth={1.75} className="text-ink-muted" />
          <span className="tabular-nums">{temperature}</span>
        </span>
      ),
    },
  ];
}
