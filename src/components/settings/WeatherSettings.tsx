import { MapPin, Search } from "lucide-react";
import { type FormEvent, useEffect, useRef, useState } from "react";
import { dock } from "../../services/dock";
import { weather } from "../../services/weather";
import { attempt, usePreferences } from "../../stores/settingsStore";
import type { WeatherPlace } from "../../types/ipc";
import { showPiece } from "../../utils/places";
import { Button, Card, Row, Segmented, SwitchRow } from "./controls";

const describe = ({ name, area }: WeatherPlace) => (area ? `${name}, ${area}` : name);

export function WeatherSettings() {
  const [preferences, change] = usePreferences();
  const { weatherPlace, temperatureUnit } = preferences;
  const on = preferences.widgets.includes("weather");
  return (
    <Card title="Weather">
      <SwitchRow
        title="Show the weather"
        hint="Uses the internet, and only after you have looked for a place"
        checked={on}
        onChange={(on) => change(showPiece(preferences, "weather", on))}
      />
      {on && (
        <>
          <PlacePicker place={weatherPlace} onPick={(weatherPlace) => change({ weatherPlace })} />
          <Row title="Temperature">
            <Segmented
              label="Temperature"
              value={temperatureUnit}
              options={[
                { value: "region", name: "Like Windows" },
                { value: "celsius", name: "°C" },
                { value: "fahrenheit", name: "°F" },
              ]}
              onChange={(temperatureUnit) => change({ temperatureUnit })}
            />
          </Row>
        </>
      )}
      <div className="text-ink-muted px-4 py-3 text-[12px] leading-[18px]">
        The weather comes from <SiteLink address="open-meteo.com">Open-Meteo.com</SiteLink>, which finds places with{" "}
        <SiteLink address="www.geonames.org">GeoNames</SiteLink>. It is sent the name you search for, and then only the
        coordinates of the place you pick, rounded to about a kilometre, at most every 30 minutes while the widget is
        on screen. Like every website it sees your IP address, and it{" "}
        <SiteLink address="open-meteo.com/en/terms">keeps its logs for 90 days</SiteLink>. FluxDock never looks up where
        you are.
      </div>
    </Card>
  );
}

function SiteLink({ address, children }: { address: string; children: string }) {
  return (
    <button
      type="button"
      role="link"
      className="hover:text-ink underline underline-offset-2"
      onClick={() => void attempt(dock.openPlace("site", address))}
    >
      {children}
    </button>
  );
}

interface PlacePickerProps {
  place: WeatherPlace | null;
  onPick: (place: WeatherPlace | null) => void;
}

/** Looks a place up only when asked to, not with every letter. */
function PlacePicker({ place, onPick }: PlacePickerProps) {
  const [open, setOpen] = useState(place === null);
  const [name, setName] = useState("");
  const [searching, setSearching] = useState(false);
  /** `null` until something was looked for. */
  const [found, setFound] = useState<WeatherPlace[] | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);
  /** The search whose answer is still wanted. */
  const latest = useRef(0);

  useEffect(() => () => void latest.current++, []);

  const close = () => {
    latest.current++;
    setOpen(false);
    setName("");
    setSearching(false);
    setFound(null);
    setProblem(null);
  };

  const search = async (event: FormEvent) => {
    event.preventDefault();
    if (searching) return;
    const current = ++latest.current;
    setSearching(true);
    setProblem(null);
    setFound(null);
    try {
      const places = await weather.findPlaces(name);
      if (current === latest.current) setFound(places);
    } catch (error) {
      if (current === latest.current) setProblem(String(error));
    }
    if (current === latest.current) setSearching(false);
  };

  return (
    <div>
      <Row title="Place" hint={place ? describe(place) : "None yet, so nothing is asked for"}>
        <div className="flex gap-2">
          {place && (
            <Button
              onClick={() => {
                onPick(null);
                close();
              }}
            >
              Remove
            </Button>
          )}
          {!open && (
            <Button
              onClick={() => {
                setOpen(true);
                requestAnimationFrame(() => input.current?.focus());
              }}
            >
              {place ? "Change" : "Choose"}
            </Button>
          )}
        </div>
      </Row>
      {open && (
        <div
          className="px-2 pb-2"
          onKeyDown={(event) => {
            if (event.key === "Escape") close();
          }}
        >
          <form className="bg-tint/6 flex h-9 items-center gap-2.5 rounded-lg pr-1 pl-3" onSubmit={(event) => void search(event)}>
            <Search size={15} strokeWidth={1.75} className="text-ink-muted" />
            <input
              ref={input}
              type="text"
              aria-label="City"
              placeholder="Type a city, then press Enter"
              spellCheck={false}
              autoComplete="off"
              maxLength={80}
              value={name}
              className="placeholder:text-ink-muted min-w-0 flex-1 bg-transparent outline-none"
              onChange={(event) => setName(event.target.value)}
            />
            <button
              type="submit"
              disabled={searching || name.trim().length < 2}
              className="bg-tint/8 enabled:hover:bg-tint/14 h-7 rounded-md px-3 text-[12px] disabled:opacity-50"
            >
              {searching ? "Searching…" : "Search"}
            </button>
          </form>
          <div role="status">
            {problem && <div className="text-warning px-3 pt-2">{problem}</div>}
            {found && found.length > 0 && (
              <span className="sr-only">
                {found.length === 1 ? "1 place found" : `${found.length} places found`}
              </span>
            )}
            {found?.length === 0 && <div className="text-ink-muted px-3 pt-2">No place of that name was found</div>}
          </div>
          {found && found.length > 0 && (
            <ul aria-label="Places found" className="mt-1">
              {found.map((place) => (
                <li key={`${describe(place)},${place.latitude},${place.longitude}`}>
                  <button
                    type="button"
                    className="hover:bg-tint/8 flex h-9 w-full items-center gap-2.5 rounded-lg px-3 text-left"
                    onClick={() => {
                      onPick(place);
                      close();
                    }}
                  >
                    <MapPin size={15} strokeWidth={1.75} className="text-ink-muted shrink-0" />
                    <span className="truncate">
                      {place.name}
                      {place.area && <span className="text-ink-muted">, {place.area}</span>}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </div>
  );
}
