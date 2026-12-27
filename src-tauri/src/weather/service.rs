//! What to ask Open-Meteo, and how to read its answers. They come from outside,
//! so nothing in them is believed before it has been checked.

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use super::WeatherPlace;
use crate::utils::{address::encode, Error, Result};

pub const FORECAST_HOST: &str = "api.open-meteo.com";
pub const SEARCH_HOST: &str = "geocoding-api.open-meteo.com";

const HOURS: usize = 24;
const DAYS: usize = 5;
const PLACES: usize = 6;
/// The service finds nothing for a single letter.
const SHORTEST_NAME: usize = 2;
const LONGEST_NAME: usize = 80;

/// Everything is in Celsius, kilometres per hour, percent and seconds since 1970.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Forecast {
    /// Seconds to add to a time to get the clock at the place.
    pub utc_offset: i32,
    /// Such as `Europe/London`. The offset is only the one of today, and would
    /// be an hour out for the time after the clocks change.
    pub time_zone: Option<String>,
    pub temperature: f64,
    pub feels_like: Option<f64>,
    pub humidity: Option<f64>,
    pub wind: Option<f64>,
    /// A weather code of the World Meteorological Organization.
    pub code: u8,
    /// The sun is up.
    pub day: bool,
    pub hours: Vec<Hour>,
    pub days: Vec<Day>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hour {
    pub at: i64,
    pub temperature: f64,
    pub code: u8,
    pub day: bool,
    /// The chance of rain or snow.
    pub rain: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    /// When it begins at the place.
    pub at: i64,
    pub high: f64,
    pub low: f64,
    pub code: u8,
    pub rain: Option<f64>,
}

/// Only the coordinates tell one user from another.
pub fn forecast_path(place: &WeatherPlace) -> String {
    format!(
        "/v1/forecast?latitude={:.2}&longitude={:.2}\
         &current=temperature_2m,apparent_temperature,relative_humidity_2m,is_day,weather_code,wind_speed_10m\
         &hourly=temperature_2m,weather_code,precipitation_probability,is_day\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max\
         &timezone=auto&timeformat=unixtime&forecast_hours={HOURS}&forecast_days={DAYS}",
        place.latitude, place.longitude
    )
}

pub fn search_path(name: &str) -> Result<String> {
    let name = name.trim();
    let length = name.chars().count();
    if !(SHORTEST_NAME..=LONGEST_NAME).contains(&length) {
        return Err(Error::PlaceName);
    }
    Ok(format!(
        "/v1/search?name={}&count={PLACES}&format=json",
        encode(name)
    ))
}

#[derive(Deserialize)]
struct ForecastAnswer {
    utc_offset_seconds: i32,
    timezone: Option<String>,
    current: CurrentAnswer,
    hourly: HourlyAnswer,
    daily: DailyAnswer,
}

#[derive(Deserialize)]
struct CurrentAnswer {
    temperature_2m: Option<f64>,
    apparent_temperature: Option<f64>,
    relative_humidity_2m: Option<f64>,
    is_day: Option<f64>,
    weather_code: Option<f64>,
    wind_speed_10m: Option<f64>,
}

/// One value for each hour, or `null` where there is none.
#[derive(Deserialize)]
struct HourlyAnswer {
    time: Vec<i64>,
    temperature_2m: Vec<Option<f64>>,
    weather_code: Vec<Option<f64>>,
    precipitation_probability: Vec<Option<f64>>,
    is_day: Vec<Option<f64>>,
}

#[derive(Deserialize)]
struct DailyAnswer {
    time: Vec<i64>,
    weather_code: Vec<Option<f64>>,
    temperature_2m_max: Vec<Option<f64>>,
    temperature_2m_min: Vec<Option<f64>>,
    precipitation_probability_max: Vec<Option<f64>>,
}

/// A little beyond the records on Earth.
const TEMPERATURES: RangeInclusive<f64> = -100.0..=70.0;
const WINDS: RangeInclusive<f64> = 0.0..=500.0;
const PERCENT: RangeInclusive<f64> = 0.0..=100.0;
/// The clocks of the world are at most this far from UTC.
const FARTHEST_CLOCK: u32 = 14 * 3600;

fn within(value: Option<f64>, range: &RangeInclusive<f64>) -> Option<f64> {
    value.filter(|value| range.contains(value))
}

fn code(value: Option<f64>) -> Option<u8> {
    within(value, &(0.0..=99.0)).map(|value| value as u8)
}

fn at(values: &[Option<f64>], index: usize) -> Option<f64> {
    values.get(index).copied().flatten()
}

pub fn read_forecast(body: &[u8]) -> Result<Forecast> {
    let answer: ForecastAnswer = parse(body)?;
    let ForecastAnswer {
        current,
        hourly,
        daily,
        timezone,
        utc_offset_seconds: utc_offset,
    } = answer;
    if utc_offset.unsigned_abs() > FARTHEST_CLOCK {
        return Err(Error::BadAnswer);
    }
    let is_day = |value: Option<f64>| value != Some(0.0);
    let hour = |(index, time): (usize, &i64)| {
        Some(Hour {
            at: moment(*time)?,
            temperature: within(at(&hourly.temperature_2m, index), &TEMPERATURES)?,
            code: code(at(&hourly.weather_code, index))?,
            day: is_day(at(&hourly.is_day, index)),
            rain: within(at(&hourly.precipitation_probability, index), &PERCENT),
        })
    };
    let day = |(index, time): (usize, &i64)| {
        Some(Day {
            at: moment(*time)?,
            high: within(at(&daily.temperature_2m_max, index), &TEMPERATURES)?,
            low: within(at(&daily.temperature_2m_min, index), &TEMPERATURES)?,
            code: code(at(&daily.weather_code, index))?,
            rain: within(at(&daily.precipitation_probability_max, index), &PERCENT),
        })
    };
    Ok(Forecast {
        utc_offset,
        time_zone: timezone.filter(|name| is_time_zone(name)),
        temperature: within(current.temperature_2m, &TEMPERATURES).ok_or(Error::BadAnswer)?,
        feels_like: within(current.apparent_temperature, &TEMPERATURES),
        humidity: within(current.relative_humidity_2m, &PERCENT),
        wind: within(current.wind_speed_10m, &WINDS),
        code: code(current.weather_code).ok_or(Error::BadAnswer)?,
        day: is_day(current.is_day),
        hours: hourly
            .time
            .iter()
            .enumerate()
            .take(HOURS)
            .filter_map(hour)
            .collect(),
        days: daily
            .time
            .iter()
            .enumerate()
            .take(DAYS)
            .filter_map(day)
            .collect(),
    })
}

/// Whether it looks like a name from the time zone database.
fn is_time_zone(name: &str) -> bool {
    let known = |byte: u8| byte.is_ascii_alphanumeric() || b"/_+-".contains(&byte);
    (1..=64).contains(&name.len()) && name.bytes().all(known)
}

/// Seconds since 1970, in this century, so that the UI can always write it.
fn moment(time: i64) -> Option<i64> {
    (946_684_800..4_102_444_800).contains(&time).then_some(time)
}

#[derive(Deserialize)]
struct SearchAnswer {
    /// Left out when nothing was found.
    #[serde(default)]
    results: Vec<FoundPlace>,
}

#[derive(Deserialize)]
struct FoundPlace {
    name: String,
    latitude: f64,
    longitude: f64,
    admin1: Option<String>,
    country: Option<String>,
}

pub fn read_places(body: &[u8]) -> Result<Vec<WeatherPlace>> {
    let answer: SearchAnswer = parse(body)?;
    let place = |found: FoundPlace| {
        // Some cities are a region of their own.
        let mut parts: Vec<String> = [found.admin1, found.country]
            .into_iter()
            .flatten()
            .filter(|part| !part.trim().is_empty() && *part != found.name)
            .collect();
        parts.dedup();
        WeatherPlace {
            name: found.name,
            area: parts.join(", "),
            latitude: found.latitude,
            longitude: found.longitude,
        }
        .checked()
    };
    let mut places = Vec::new();
    for place in answer.results.into_iter().filter_map(place).take(PLACES) {
        if !places.contains(&place) {
            places.push(place);
        }
    }
    Ok(places)
}

fn parse<'a, T: Deserialize<'a>>(body: &'a [u8]) -> Result<T> {
    serde_json::from_slice(body).map_err(|error| {
        // Only where and what kind: the text could name the place.
        log::warn!(
            "The weather service's answer could not be read: {:?} error in column {}",
            error.classify(),
            error.column()
        );
        Error::BadAnswer
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    use super::*;

    fn answer() -> Value {
        json!({
            "latitude": 51.5, "utc_offset_seconds": 3600, "timezone": "Europe/London",
            "current": { "time": 1798397100, "interval": 900, "temperature_2m": -0.4,
                "apparent_temperature": -4.2, "relative_humidity_2m": 85, "is_day": 0,
                "weather_code": 3, "wind_speed_10m": 17.3 },
            "hourly": { "time": [1798394400, 1798398000], "temperature_2m": [10.2, 11],
                "weather_code": [3, 61], "precipitation_probability": [0, null], "is_day": [0, 1] },
            "daily": { "time": [1798383600], "weather_code": [51], "temperature_2m_max": [11.5],
                "temperature_2m_min": [9.4], "precipitation_probability_max": [34] }
        })
    }

    fn read(answer: &Value) -> Result<Forecast> {
        read_forecast(answer.to_string().as_bytes())
    }

    #[test]
    fn reads_a_forecast() {
        let forecast = read(&answer()).unwrap();
        assert_eq!((forecast.temperature, forecast.code), (-0.4, 3));
        assert_eq!((forecast.utc_offset, forecast.day), (3600, false));
        assert_eq!(forecast.time_zone.as_deref(), Some("Europe/London"));
        assert_eq!(forecast.humidity, Some(85.0));
        assert_eq!(forecast.hours.len(), 2);
        assert_eq!(
            (forecast.hours[1].rain, forecast.hours[1].day),
            (None, true)
        );
        assert_eq!(
            forecast.days,
            [Day {
                at: 1_798_383_600,
                high: 11.5,
                low: 9.4,
                code: 51,
                rain: Some(34.0)
            }]
        );
    }

    #[test]
    fn leaves_out_what_cannot_be_true() {
        let mut odd = answer();
        odd["current"]["relative_humidity_2m"] = json!(900);
        odd["current"]["wind_speed_10m"] = json!(-3);
        odd["hourly"]["temperature_2m"] = json!([5000, 11]);
        odd["daily"]["time"] = json!([-5]);
        odd["timezone"] = json!("<b>");
        let forecast = read(&odd).unwrap();
        assert_eq!(forecast.time_zone, None);
        assert_eq!((forecast.humidity, forecast.wind), (None, None));
        assert_eq!(forecast.hours.len(), 1);
        assert_eq!(forecast.hours[0].code, 61);
        assert!(forecast.days.is_empty());

        // Lists of different lengths, and more hours than asked for.
        odd["hourly"]["time"] = json!(vec![1_798_394_400; 500]);
        odd["hourly"]["temperature_2m"] = json!(vec![1; 500]);
        assert_eq!(read(&odd).unwrap().hours.len(), 2);
        odd["hourly"]["weather_code"] = json!(vec![1; 500]);
        assert_eq!(read(&odd).unwrap().hours.len(), HOURS);
    }

    #[test]
    fn refuses_an_answer_without_the_weather() {
        for (pointer, value) in [
            ("/current/temperature_2m", json!(null)),
            ("/current/temperature_2m", json!(1e300)),
            ("/current/temperature_2m", json!("warm")),
            ("/current/weather_code", json!(100)),
            ("/utc_offset_seconds", json!(999_999)),
            ("/utc_offset_seconds", json!(i32::MIN)),
        ] {
            let mut wrong = answer();
            *wrong.pointer_mut(pointer).unwrap() = value;
            assert!(matches!(read(&wrong), Err(Error::BadAnswer)), "{pointer}");
        }
        for body in ["", "<html>", "{}", "[]", r#"{"error":true,"reason":"x"}"#] {
            assert!(matches!(
                read_forecast(body.as_bytes()),
                Err(Error::BadAnswer)
            ));
        }
    }

    #[test]
    fn reads_places() {
        let found = json!({ "results": [
            { "name": "London", "latitude": 51.50853, "longitude": -0.12574,
              "admin1": "England", "country": "United Kingdom", "postcodes": ["1"] },
            { "name": "Lon\u{7}don\u{202e}", "latitude": 10, "longitude": 20 },
            { "name": "Nowhere", "latitude": 91, "longitude": 0 },
            { "name": "  ", "latitude": 1, "longitude": 0 },
            { "name": "Berlin", "latitude": 52.52, "longitude": 13.41,
              "admin1": "Berlin", "country": "Germany" },
        ] });
        let places = read_places(found.to_string().as_bytes()).unwrap();
        let names: Vec<_> = places
            .iter()
            .map(|place| (place.name.as_str(), place.area.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                ("London", "England, United Kingdom"),
                ("London", ""),
                ("Berlin", "Germany")
            ]
        );
        assert_eq!((places[0].latitude, places[0].longitude), (51.51, -0.13));
        assert!(read_places(br#"{"generationtime_ms":0.1}"#)
            .unwrap()
            .is_empty());
        assert!(read_places(br#"{"results":[{"name":"x"}]}"#).is_err());
    }

    #[test]
    fn asks_only_with_coordinates_or_the_typed_name() {
        let path = forecast_path(&WeatherPlace {
            name: "Home".into(),
            area: "Somewhere".into(),
            latitude: 51.508_53,
            longitude: -0.125_74,
        });
        assert!(path.starts_with("/v1/forecast?latitude=51.51&longitude=-0.13&"));
        assert!(!path.contains("Home") && !path.contains("Somewhere") && !path.contains(' '));
        assert_eq!(
            search_path(" S\u{e3}o Paulo&count=100 ").unwrap(),
            "/v1/search?name=S%C3%A3o%20Paulo%26count%3D100&count=6&format=json"
        );
        assert!(matches!(search_path(" a "), Err(Error::PlaceName)));
        assert!(matches!(
            search_path(&"a".repeat(81)),
            Err(Error::PlaceName)
        ));
    }
}
