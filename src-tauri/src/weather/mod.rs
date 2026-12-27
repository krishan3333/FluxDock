//! The weather at a place the user chose. Off until they turn it on.
//!
//! Nothing is sent before that. Then only what they type to find a place, and
//! the coordinates of the one they pick, go to Open-Meteo. The last forecast is
//! kept in memory.

mod service;

use std::{
    sync::{Mutex, MutexGuard, PoisonError, TryLockError},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::{
    dock::DockState,
    events,
    platform::http,
    system::Widget,
    utils::{Error, Result},
};
use service::Forecast;

const MINUTE: u64 = 60_000;
/// Also after an answer that was no use, so that a service in trouble is left alone.
const INTERVAL: u64 = 30 * MINUTE;
/// After not getting through at all.
const RETRY: u64 = 5 * MINUTE;
/// Many times the size of any real answer.
const LONGEST_ANSWER: usize = 256 * 1024;
const LONGEST_TEXT: usize = 100;

/// Somewhere to show the weather for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherPlace {
    pub name: String,
    /// What tells it from others of that name, such as `England, United Kingdom`.
    pub area: String,
    pub latitude: f64,
    pub longitude: f64,
}

impl WeatherPlace {
    /// Rounds the coordinates to about a kilometre, which is as exact as the
    /// weather needs. `None` if this is nowhere on Earth.
    pub fn checked(self) -> Option<Self> {
        let round = |degrees: f64, limit: f64| {
            // Adding zero turns -0 into 0.
            (degrees.abs() <= limit).then(|| (degrees * 100.0).round() / 100.0 + 0.0)
        };
        let name = plain(&self.name);
        (!name.is_empty()).then_some(Self {
            latitude: round(self.latitude, 90.0)?,
            longitude: round(self.longitude, 180.0)?,
            area: plain(&self.area),
            name,
        })
    }
}

/// Without characters that are invisible or turn the text around.
fn plain(text: &str) -> String {
    let odd = |c: char| {
        c.is_control()
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
    };
    let text: String = text
        .chars()
        .filter(|c| !odd(*c))
        .take(LONGEST_TEXT)
        .collect();
    text.trim().to_owned()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TemperatureUnit {
    /// Whatever is usual in the region Windows is set to.
    Region,
    Celsius,
    Fahrenheit,
}

/// Times are in milliseconds since 1970.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherView {
    /// The last one that arrived, however old it is.
    forecast: Option<Forecast>,
    updated_at: u64,
    /// Why there is nothing newer, in words for the user.
    problem: Option<String>,
    /// When it is worth asking again.
    next_at: u64,
}

#[derive(Default)]
struct Live {
    /// What `view` is about.
    place: Option<WeatherPlace>,
    view: WeatherView,
    unreachable: bool,
}

impl Live {
    /// Forgets the forecast for the last place. Returns whether that is news.
    fn move_to(&mut self, place: Option<&WeatherPlace>) -> bool {
        let moved = self.place.as_ref() != place;
        if moved {
            *self = Self {
                place: place.cloned(),
                ..Default::default()
            };
        }
        moved
    }

    fn is_due(&self, now: u64) -> bool {
        // Further away than it can be means that the clock was put back.
        now >= self.view.next_at || self.view.next_at - now > INTERVAL
    }

    fn finish(&mut self, now: u64, answer: Result<Forecast>) {
        self.unreachable = matches!(answer, Err(Error::Unreachable));
        self.view.next_at = now + if self.unreachable { RETRY } else { INTERVAL };
        match answer {
            Ok(forecast) => {
                self.view.forecast = Some(forecast);
                self.view.updated_at = now;
                self.view.problem = None;
            }
            Err(error) => self.view.problem = Some(error.to_string()),
        }
    }

    /// The computer is online again. Returns whether that is of any use.
    fn reconnected(&mut self) -> bool {
        let waiting = self.unreachable;
        if waiting {
            self.unreachable = false;
            self.view.next_at = 0;
        }
        waiting
    }
}

#[derive(Default)]
pub struct Weather {
    live: Mutex<Live>,
    /// Held while asking, so that happens once at a time.
    asking: Mutex<()>,
}

pub fn start(app: &AppHandle) {
    let place = app.state::<DockState>().preferences().weather_place;
    let live = Live {
        place,
        ..Default::default()
    };
    app.manage(Weather {
        live: Mutex::new(live),
        ..Default::default()
    });
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |time| time.as_millis() as u64)
}

/// The place to show, if the user wants to see the weather at all.
fn wanted(app: &AppHandle) -> Option<WeatherPlace> {
    let preferences = app.state::<DockState>().preferences();
    let on = preferences.widgets.contains(&Widget::Weather);
    preferences.weather_place.filter(|_| on)
}

impl Weather {
    fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `None` while someone else is asking. Waiting for them could take half a
    /// minute, and would keep a thread from every other command.
    fn begin(&self) -> Option<MutexGuard<'_, ()>> {
        match self.asking.try_lock() {
            Ok(asking) => Some(asking),
            Err(TryLockError::Poisoned(asking)) => Some(asking.into_inner()),
            Err(TryLockError::WouldBlock) => None,
        }
    }

    pub fn view(&self) -> WeatherView {
        self.live().view.clone()
    }
}

/// The user chose another place, or none.
pub fn set_place(app: &AppHandle, place: Option<&WeatherPlace>) {
    let weather = app.state::<Weather>();
    let mut live = weather.live();
    if live.move_to(place) {
        events::weather(app, &live.view);
    }
}

/// The UI asks for this while the widget can be seen. Whether anything is sent
/// is decided here; returns whether it was. Not for the main thread.
pub fn refresh(app: &AppHandle) -> bool {
    let weather = app.state::<Weather>();
    let Some(_asking) = weather.begin() else {
        return false;
    };
    let Some(place) = wanted(app).filter(|_| app.state::<DockState>().is_visible()) else {
        return false;
    };
    {
        let mut live = weather.live();
        // Usually known already, but the UI may be quicker than `set_place`.
        if live.move_to(Some(&place)) {
            events::weather(app, &live.view);
        }
        if !live.is_due(now()) {
            return false;
        }
    }
    let path = service::forecast_path(&place);
    let answer = http::get(service::FORECAST_HOST, &path, LONGEST_ANSWER)
        .and_then(|body| service::read_forecast(&body));
    let mut live = weather.live();
    // Another place may have been chosen meanwhile.
    if live.place.as_ref() == Some(&place) {
        live.finish(now(), answer);
        events::weather(app, &live.view);
    }
    true
}

/// Lets the widget try again at once if the last attempt did not get through.
pub fn reconnected(app: &AppHandle) {
    let weather = app.state::<Weather>();
    let mut live = weather.live();
    if live.reconnected() {
        events::weather(app, &live.view);
    }
}

/// Looks up what the user typed. Refused while the weather is off.
pub fn find_places(app: &AppHandle, name: &str) -> Result<Vec<WeatherPlace>> {
    let preferences = app.state::<DockState>().preferences();
    if !preferences.widgets.contains(&Widget::Weather) {
        return Err(Error::WeatherOff);
    }
    let path = service::search_path(name)?;
    let body = http::get(service::SEARCH_HOST, &path, LONGEST_ANSWER)?;
    service::read_places(&body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(name: &str, latitude: f64, longitude: f64) -> WeatherPlace {
        WeatherPlace {
            name: name.into(),
            area: String::new(),
            latitude,
            longitude,
        }
    }

    fn forecast() -> Forecast {
        Forecast {
            utc_offset: 0,
            time_zone: None,
            temperature: 8.0,
            feels_like: None,
            humidity: None,
            wind: None,
            code: 3,
            day: true,
            hours: Vec::new(),
            days: Vec::new(),
        }
    }

    const START: u64 = 1_800_000_000_000;

    #[test]
    fn places_are_rounded_and_on_earth() {
        let london = place(" London\n", 51.508_53, -0.125_74).checked().unwrap();
        assert_eq!(london, place("London", 51.51, -0.13));
        assert_eq!(london.clone().checked(), Some(london));
        assert!(place("Pole", -90.0, 180.0).checked().is_some());
        for wrong in [
            place("Too far", 90.1, 0.0),
            place("Too far", 0.0, -181.0),
            place("Not a number", f64::NAN, 0.0),
            place("\u{202e} ", 0.0, 0.0),
        ] {
            assert_eq!(wrong.checked(), None);
        }
        let zero = place("Zero", -0.001, 0.0).checked().unwrap();
        assert!(zero.latitude.is_sign_positive());
    }

    #[test]
    fn asks_again_after_half_an_hour_and_not_before() {
        let mut live = Live::default();
        assert!(live.is_due(START));
        live.finish(START, Ok(forecast()));
        assert!(!live.is_due(START + INTERVAL - 1));
        assert!(live.is_due(START + INTERVAL));
        // Asleep for a night, or the clock was put back.
        assert!(live.is_due(START + 16 * INTERVAL));
        assert!(live.is_due(START - 1));
        assert!(!live.reconnected());
        assert!(!live.is_due(START + 1));
    }

    #[test]
    fn keeps_the_last_forecast_through_failures() {
        let mut live = Live::default();
        live.finish(START, Ok(forecast()));
        let later = START + INTERVAL;
        live.finish(later, Err(Error::Unreachable));
        assert_eq!(live.view.forecast, Some(forecast()));
        assert_eq!(live.view.updated_at, START);
        assert!(live.view.problem.is_some());
        assert!(!live.is_due(later + 1) && live.is_due(later + RETRY));
        assert!(live.reconnected() && live.is_due(later + 1));

        // A service that answers with errors is not asked more often.
        live.finish(later, Err(Error::BadAnswer));
        assert!(!live.reconnected());
        assert!(!live.is_due(later + INTERVAL - 1));
        live.finish(later, Ok(forecast()));
        assert_eq!(live.view.problem, None);
    }

    #[test]
    fn another_place_starts_afresh() {
        let mut live = Live::default();
        let (london, oslo) = (place("London", 51.51, -0.13), place("Oslo", 59.91, 10.75));
        assert!(live.move_to(Some(&london)));
        live.finish(START, Ok(forecast()));
        assert!(!live.move_to(Some(&london)));
        assert!(live.view.forecast.is_some());
        assert!(live.move_to(Some(&oslo)));
        assert_eq!(live.view, WeatherView::default());
        assert!(live.is_due(START + 1));
        assert!(live.move_to(None) && !live.move_to(None));
    }

    #[test]
    fn nobody_waits_for_a_request_that_is_on_its_way() {
        let weather = Weather::default();
        let first = weather.begin();
        assert!(first.is_some());
        assert!(weather.begin().is_none());
        drop(first);
        assert!(weather.begin().is_some());
    }

    #[test]
    #[ignore = "asks the weather service about London"]
    fn finds_london_and_its_weather() {
        let path = service::search_path("London").unwrap();
        let body = http::get(service::SEARCH_HOST, &path, LONGEST_ANSWER).unwrap();
        let places = service::read_places(&body).unwrap();
        let london = places
            .iter()
            .find(|place| place.area.contains("United Kingdom"))
            .expect("London was not found");
        assert_eq!((london.latitude, london.longitude), (51.51, -0.13));

        let path = service::forecast_path(london);
        let body = http::get(service::FORECAST_HOST, &path, LONGEST_ANSWER).unwrap();
        let forecast = service::read_forecast(&body).unwrap();
        assert_eq!((forecast.hours.len(), forecast.days.len()), (24, 5));
        assert!(forecast.humidity.is_some() && forecast.wind.is_some());
        assert_eq!(forecast.time_zone.as_deref(), Some("Europe/London"));
        // The first hour is the one we are in, and the days begin at midnight there.
        let now = (now() / 1000) as i64;
        assert!((now - forecast.hours[0].at).abs() <= 2 * 3600);
        assert_eq!(
            (forecast.days[0].at + i64::from(forecast.utc_offset)) % 86_400,
            0
        );

        let nothing = service::search_path("Qqzzxxw").unwrap();
        let body = http::get(service::SEARCH_HOST, &nothing, LONGEST_ANSWER).unwrap();
        assert!(service::read_places(&body).unwrap().is_empty());
    }
}
